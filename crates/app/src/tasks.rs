//! Background async work that feeds the UI.
//!
//! These run on the tokio runtime and return their result as an [`AppEvent`].
//! Async stays confined here; the egui code is synchronous.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use api::{AccessToken, AuthContext, AuthenticationResult, BaseItemDto, Client, UserDto};

use crate::media::HomeData;
use crate::secrets;
use crate::session::{AppEvent, Sink};
use crate::setup::{self, Found, Password};

/// How often a Quick Connect request is asked whether it has been approved.
const QUICK_CONNECT_POLL: Duration = Duration::from_secs(3);
/// How many failed polls in a row (a network blip) are let pass before
/// giving up.
const QUICK_CONNECT_MISSES: u8 = 5;

/// Look the server at `address` up: is it there, is it Jellyfin, what is it
/// called, does it allow Quick Connect. The setup's first step.
pub(crate) async fn find_server(attempt: u32, address: String, auth: AuthContext) -> AppEvent {
    let event = match api::connect(&address, auth).await {
        Ok((client, info)) => {
            // Best-effort: a server that won't say simply isn't offered it.
            let quick_connect = client.quick_connect_enabled().await.unwrap_or(false);
            let name = info
                .server_name
                .filter(|name| !name.trim().is_empty())
                .unwrap_or_else(|| host_of(client.base_url()));
            setup::Event::ServerFound {
                attempt,
                found: Box::new(Found {
                    client,
                    name,
                    version: info.version,
                    quick_connect,
                }),
            }
        }
        Err(error) => setup::Event::ServerFailed {
            attempt,
            message: server_message(&error),
        },
    };
    AppEvent::Setup(event)
}

/// Sign in to the server the setup found, with a password.
pub(crate) async fn sign_in(
    attempt: u32,
    found: Box<Found>,
    username: String,
    password: Password,
) -> AppEvent {
    match found
        .client
        .authenticate_by_name(&username, &password.0)
        .await
    {
        Ok(result) => signed_in(&found, result).unwrap_or_else(|message| {
            AppEvent::Setup(setup::Event::SignInFailed { attempt, message })
        }),
        Err(error) => AppEvent::Setup(setup::Event::SignInFailed {
            attempt,
            message: user_message(&error),
        }),
    }
}

/// Quick Connect, start to finish: get a code, show it, ask every few
/// seconds whether it has been approved, then sign in with it. Runs until
/// it has an answer, or until the app aborts it (the user left the step).
pub(crate) async fn quick_connect(attempt: u32, found: Box<Found>, sink: Sink) {
    let say = |event| sink.send(AppEvent::Setup(event));
    let failed = |message: String| setup::Event::QuickFailed { attempt, message };
    let client = &found.client;

    let request = match client.quick_connect_initiate().await {
        Ok(request) => request,
        Err(api::Error::Unauthorized) => {
            say(failed(
                "Quick Connect is switched off on this server.".to_owned(),
            ));
            return;
        }
        Err(error) => {
            say(failed(user_message(&error)));
            return;
        }
    };
    say(setup::Event::QuickCode {
        attempt,
        code: request.code.clone(),
    });

    let mut misses = 0;
    loop {
        tokio::time::sleep(QUICK_CONNECT_POLL).await;
        match client.quick_connect_state(&request.secret).await {
            Ok(state) if state.authenticated => break,
            Ok(_) => misses = 0,
            Err(api::Error::Http { status: 404 }) => {
                say(setup::Event::QuickExpired { attempt });
                return;
            }
            Err(api::Error::Unauthorized) => {
                say(failed(
                    "Quick Connect was switched off on this server.".to_owned(),
                ));
                return;
            }
            Err(error) => {
                misses += 1;
                tracing::warn!(%error, misses, "Quick Connect poll failed");
                if misses >= QUICK_CONNECT_MISSES {
                    say(failed(user_message(&error)));
                    return;
                }
            }
        }
    }

    let event = match client
        .authenticate_with_quick_connect(&request.secret)
        .await
    {
        Ok(result) => {
            signed_in(&found, result).unwrap_or_else(|message| AppEvent::Setup(failed(message)))
        }
        Err(error) => AppEvent::Setup(failed(user_message(&error))),
    };
    sink.send(event);
}

/// The event for a successful sign-in, or why it wasn't one.
fn signed_in(found: &Found, result: AuthenticationResult) -> Result<AppEvent, String> {
    let token = result
        .access_token
        .ok_or_else(|| "The server didn't return a sign-in token.".to_owned())?;
    Ok(connected_event(
        found.client.base_url().to_owned(),
        Some(found.name.clone()),
        result.user,
        token,
    ))
}

/// The part of a base URL people recognise: `host:port/path`.
pub(crate) fn host_of(base_url: &str) -> String {
    let rest = base_url
        .split_once("://")
        .map_or(base_url, |(_, rest)| rest);
    rest.trim_end_matches('/').to_owned()
}

/// Like [`user_message`], for looking a server up — where a 401 can't mean
/// a wrong password.
fn server_message(error: &api::Error) -> String {
    match error {
        api::Error::Unauthorized | api::Error::Http { .. } | api::Error::Decode(_) => {
            "Something answered at that address, but it doesn't look like a Jellyfin server."
                .to_owned()
        }
        _ => user_message(error),
    }
}

/// The saved accounts, read again from the file all windows share
/// Nothing if it can't be read: the list in memory stays.
pub(crate) async fn reload_accounts(path: std::path::PathBuf) -> Option<AppEvent> {
    let accounts = tokio::task::spawn_blocking(move || crate::accounts::load(&path))
        .await
        .ok()?;
    match accounts {
        Ok(accounts) => Some(AppEvent::Accounts(accounts)),
        Err(error) => {
            tracing::warn!(%error, "couldn't read the saved accounts again");
            None
        }
    }
}

/// Ends the session of a saved account on its server, with its saved token
/// — signing an account out from the accounts dialog, without switching
/// to it. Best-effort; the token is forgotten anyway.
pub(crate) async fn end_session(server: String, account_id: String, auth_base: AuthContext) {
    let Some(token) = tokio::task::spawn_blocking(move || secrets::load_token(&account_id))
        .await
        .ok()
        .flatten()
    else {
        return;
    };
    let Ok(client) = Client::new(&server, auth_base.with_token(token)) else {
        return;
    };
    if let Err(error) = client.logout().await {
        tracing::warn!(%error, "couldn't end the signed-out account's session on the server");
    }
}

/// How long to wait before asking an unreachable server again, by how many
/// tries have failed (the last step repeating): soon at first, for a blip
/// or a server still starting, then no more than twice a minute.
const RESTORE_BACKOFF: [Duration; 5] = [
    Duration::from_secs(2),
    Duration::from_secs(5),
    Duration::from_secs(10),
    Duration::from_secs(20),
    Duration::from_secs(30),
];

/// Restores account `account_id`'s session on `server` with its saved token,
/// without a fresh sign-in. Only the server refusing the token (401) signs
/// out: it is deleted, so it isn't tried again. Any other failure — the
/// server down, the network gone, a server error — says so once
/// ([`AppEvent::Offline`], the user stays signed in) and tries again with
/// [`RESTORE_BACKOFF`] until it gets an answer, or the app aborts it.
pub(crate) async fn restore(
    server: String,
    account_id: String,
    auth_base: AuthContext,
    sink: Sink,
) {
    // The credential store is a blocking OS call: not for an async worker.
    let lookup_id = account_id.clone();
    let Some(token) = tokio::task::spawn_blocking(move || secrets::load_token(&lookup_id))
        .await
        .ok()
        .flatten()
    else {
        sink.send(AppEvent::RestoreFailed);
        return;
    };
    let Ok(client) = Client::new(&server, auth_base.with_token(token.clone())) else {
        sink.send(AppEvent::RestoreFailed);
        return;
    };
    let mut failures = 0usize;
    loop {
        let answer = client.current_user().await;
        match answer {
            Ok(user) => {
                if failures > 0 {
                    tracing::info!(failures, "restore: the server is back");
                }
                sink.send(connected_event(server, None, Some(user), token));
                return;
            }
            Err(api::Error::Unauthorized) => {
                tracing::info!("restore: the server refused the saved token; signing out");
                // Dev builds share their sign-ins: another may have saved a
                // fresh one since, which must not go with this stale one.
                let _ = tokio::task::spawn_blocking(move || {
                    secrets::delete_token_if(&account_id, &token)
                })
                .await;
                sink.send(AppEvent::RestoreFailed);
                return;
            }
            Err(error) => {
                let wait = RESTORE_BACKOFF[failures.min(RESTORE_BACKOFF.len() - 1)];
                tracing::warn!(%error, failures, ?wait, "restore: can't reach the server; trying again");
                if failures == 0 {
                    sink.send(AppEvent::Offline {
                        account_id: account_id.clone(),
                    });
                }
                failures += 1;
                tokio::time::sleep(wait).await;
            }
        }
    }
}

/// Load everything the home screen shows, in one shot. The four browse calls run
/// concurrently; a failed row degrades to empty rather than failing the page, so
/// a partial outage still renders what it can.
pub(crate) async fn load_home(client: Client, user_id: String) -> AppEvent {
    use crate::media::{Loaded, SLIDES};
    let today = today_utc();
    #[allow(clippy::cast_possible_truncation, reason = "a handful of slides")]
    let slides = SLIDES as u32 * 2;
    let (featured, resume, next_up, libraries) = tokio::join!(
        client.newest_films(&user_id, &today, slides),
        client.resume_items(&user_id, 12),
        client.next_up(&user_id, 16),
        client.user_views(&user_id),
    );
    let libraries = row("libraries", libraries);

    // A shelf for each library of films, series or music, side by side;
    // and for every library what its cover is drawn from: whether its
    // picture is its own, and, with no shelf to take them from, its
    // newest few posters.
    let mut shelves = tokio::task::JoinSet::new();
    let mut covers = tokio::task::JoinSet::new();
    for library in crate::shell::nav::Library::from_views(&libraries) {
        let shelf = crate::media::has_shelf(library.kind);
        if shelf {
            let (client, user_id, id) = (client.clone(), user_id.clone(), library.id.clone());
            shelves.spawn(async move {
                let items = row("latest", client.latest_in(&user_id, &id, 20).await);
                (id, items)
            });
        }
        let (client, user_id) = (client.clone(), user_id.clone());
        covers.spawn(async move {
            #[allow(clippy::cast_possible_truncation, reason = "a handful of posters")]
            let few = crate::shell::nav::COVER_POSTERS as u32;
            let latest = async {
                if shelf {
                    return Ok(Vec::new());
                }
                // `/Items/Latest` knows nothing of collections or
                // playlists, so for those libraries their own newest
                // children are asked for, then anything below them.
                let latest = client.latest_in(&user_id, &library.id, few).await?;
                if has_posters(&latest) {
                    return Ok(latest);
                }
                let children = client
                    .newest_with_posters(&user_id, &library.id, few, false)
                    .await?;
                if has_posters(&children) {
                    return Ok(children);
                }
                client
                    .newest_with_posters(&user_id, &library.id, few, true)
                    .await
            };
            let (own, latest) = tokio::join!(client.library_has_own_cover(&library.id), latest);
            let own = own.unwrap_or_else(|error| {
                tracing::warn!(%error, "library cover: couldn't tell whose it is");
                true
            });
            (library.id, own, row("cover", latest))
        });
    }
    let (shelves, covers) = tokio::join!(shelves.join_all(), covers.join_all());

    let data = HomeData::build(&Loaded {
        featured: row("newest films", featured),
        resume: row("continue watching", resume),
        next_up: row("next up", next_up),
        libraries,
        shelves,
        covers,
    });
    AppEvent::HomeData(data)
}

/// Whether any of `items` has a poster for a library's cover.
fn has_posters(items: &[api::BaseItemDto]) -> bool {
    items
        .iter()
        .any(|item| crate::shell::nav::Poster::of(item).is_some())
}

/// Today's date in UTC, `YYYY-MM-DD` — the latest release date Home
/// features.
pub(crate) fn today_utc() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let days = i64::try_from(seconds / 86_400).unwrap_or(0);
    // Days since 1970-01-01 to a calendar date (Howard Hinnant's
    // `civil_from_days`).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// One page of library `id`, `start` items in, for the filters in `refine`
/// A failure is logged and comes back as `None`.
pub(crate) async fn load_library_page(
    client: Client,
    user_id: String,
    id: String,
    attempt: u32,
    start: usize,
    refine: crate::shell::refine::Refine,
) -> AppEvent {
    let start_index = u32::try_from(start).unwrap_or(u32::MAX);
    let filter = refine.to_filter();
    let page = match client
        .library_items(&user_id, &id, start_index, crate::library::PAGE, &filter)
        .await
    {
        Ok(page) => Some(page),
        Err(error) => {
            tracing::warn!(%error, library = id, "couldn't load a page of a library");
            None
        }
    };
    AppEvent::LibraryPage {
        id,
        attempt,
        start,
        page,
    }
}

/// What library `id` can be filtered by: its genres and years. A failure is
/// logged and the filters offer what they can without it.
pub(crate) async fn load_library_options(
    client: Client,
    user_id: String,
    id: String,
) -> Option<AppEvent> {
    match client.library_filters(&user_id, &id).await {
        Ok(found) => Some(AppEvent::LibraryOptions {
            id,
            options: crate::shell::refine::Options::from_server(found),
        }),
        Err(error) => {
            tracing::warn!(%error, library = id, "couldn't load a library's filters");
            None
        }
    }
}

/// Asks the server whether Koi Enhanced is installed and what is on (once
/// per server, after signing in), and whether the user administers it
/// A failure is logged and means "couldn't ask".
/// The sessions `user_id` may drive; none if the server says no.
pub(crate) async fn load_sessions(client: Client, user_id: String) -> AppEvent {
    let sessions = client.sessions(&user_id).await.unwrap_or_else(|error| {
        tracing::debug!(%error, "remote: couldn't list the sessions");
        Vec::new()
    });
    AppEvent::Sessions(sessions)
}

/// The server's Jellyfin version (`GET /System/Info/Public`), for Settings
/// → Server. A failure is logged and shown as unknown.
pub(crate) async fn load_server_version(client: Client, account: String) -> AppEvent {
    let version = match client.public_system_info().await {
        Ok(info) => info.version,
        Err(error) => {
            tracing::warn!(%error, "couldn't ask the server for its version");
            None
        }
    };
    AppEvent::ServerVersion { account, version }
}

/// Koi Enhanced's compatibility list, read once a session: it changes
/// with a plugin release, not from one sign-in to the next. A failure isn't
/// kept, so the next check tries again.
static COMPAT: tokio::sync::OnceCell<Option<api::koi_enhanced::Compat>> =
    tokio::sync::OnceCell::const_new();

async fn compat_list() -> Option<api::koi_enhanced::Compat> {
    COMPAT
        .get_or_try_init(|| async {
            api::koi_enhanced::compat(api::koi_enhanced::COMPAT_URL).await
        })
        .await
        .map_err(|error| tracing::warn!(%error, "couldn't read Koi Enhanced's compatibility list"))
        .ok()
        .cloned()
        .flatten()
}

pub(crate) async fn load_enhanced(client: Client, account: String) -> AppEvent {
    use crate::enhanced::{Answer, Enhanced, Fit};
    let mut fit = Fit::Fits;
    // Both at once: a slow list doesn't hold up the plugin's answer more
    // than the slower of the two.
    let (asked, listed) = tokio::join!(client.koi_enhanced(), compat_list());
    let answer = match asked {
        Ok(Some(info)) => {
            // The published list can narrow the range after a release; when
            // it can't be read, the plugin's own word stands.
            let koi = api::releases::Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or(
                api::releases::Version {
                    major: 0,
                    minor: 0,
                    patch: 0,
                    commit: None,
                },
            );
            let range = listed
                .as_ref()
                .and_then(|list| list.koi_range(&info.version));
            fit = Fit::of(&info, range, &koi, crate::config::OFFICIAL);
            if fit != Fit::Fits {
                tracing::info!(?fit, plugin = %info.version, "koi enhanced: doesn't fit this Koi");
            }
            Answer::Installed(info)
        }
        Ok(None) => Answer::NotInstalled,
        Err(error) => {
            tracing::warn!(%error, "couldn't ask whether Koi Enhanced is installed");
            Answer::Unreachable
        }
    };
    let admin = match client.current_user().await {
        Ok(user) => user.policy.is_some_and(|policy| policy.is_administrator),
        Err(error) => {
            tracing::warn!(%error, "couldn't ask whether the user administers the server");
            false
        }
    };
    AppEvent::Enhanced {
        account,
        enhanced: Enhanced {
            answer,
            admin,
            checked: Some(std::time::Instant::now()),
            asking: false,
            fit,
        },
    }
}

/// Koi Enhanced's ratings of items `ids`, as many at a time as it takes.
/// A failed batch is logged and handed back as failed: those items show
/// Jellyfin's own until they are asked for again.
pub(crate) async fn load_ratings(client: Client, account: String, ids: Vec<String>) -> AppEvent {
    let mut found = Vec::new();
    let mut failed = Vec::new();
    for batch in ids.chunks(api::koi_enhanced::RATINGS_AT_ONCE) {
        match client.koi_enhanced_ratings(batch).await {
            Ok(mut answered) => found.append(&mut answered),
            Err(error) => {
                tracing::warn!(%error, "couldn't load ratings from Koi Enhanced");
                failed.extend_from_slice(batch);
            }
        }
    }
    AppEvent::Ratings {
        account,
        found,
        failed,
    }
}

/// One item, for its detail page. A failure — gone, no
/// access, unreachable — is logged and comes back as `None`.
pub(crate) async fn load_item(client: Client, user_id: String, item_id: String) -> AppEvent {
    let item = match client.item(&user_id, &item_id).await {
        Ok(item) => Some(Box::new(item)),
        Err(error) => {
            tracing::warn!(item_id, %error, "couldn't load an item for its page");
            None
        }
    };
    AppEvent::Item { id: item_id, item }
}

/// The parts of `item_id` that can be skipped. A failure is
/// logged and means nothing to skip.
pub(crate) async fn load_segments(client: Client, item_id: String) -> AppEvent {
    let segments = match client.media_segments(&item_id).await {
        Ok(found) => crate::segments::from_dtos(&found),
        Err(error) => {
            tracing::warn!(item_id, %error, "couldn't load an item's segments");
            Vec::new()
        }
    };
    tracing::info!(item_id, segments = segments.len(), "segments loaded");
    AppEvent::Segments {
        id: item_id,
        segments,
    }
}

/// What the server finds most like film `item_id`, as cards: the picks its
/// credits show. Films already played are left out. A
/// failure is logged and comes back as none.
pub(crate) async fn load_similar(client: Client, user_id: String, item_id: String) -> AppEvent {
    let picks = match client.similar(&user_id, &item_id, 24).await {
        Ok(items) => items
            .iter()
            .filter(|item| !item.user_data.as_ref().is_some_and(|data| data.played))
            .map(crate::media::MediaCard::poster)
            .collect(),
        Err(error) => {
            tracing::warn!(item_id, %error, "couldn't load what is like an item");
            Vec::new()
        }
    };
    AppEvent::Similar { id: item_id, picks }
}

/// A series' seasons, episodes and next episode, for its detail card
/// — three requests side by side. A failure is logged and
/// comes back as `None`.
pub(crate) async fn load_series(client: Client, user_id: String, series_id: String) -> AppEvent {
    let (seasons, episodes, missing, next) = tokio::join!(
        client.seasons(&user_id, &series_id),
        client.episodes(&user_id, &series_id, false),
        client.episodes(&user_id, &series_id, true),
        client.next_up_in(&user_id, &series_id),
    );
    let series = match (seasons, episodes) {
        (Ok(seasons), Ok(episodes)) => {
            let next = next.ok().flatten();
            // Missing episodes are extra: without them, the series is
            // still shown.
            let missing = missing.unwrap_or_else(|error| {
                tracing::warn!(series_id, %error, "couldn't ask for a series' missing episodes");
                Vec::new()
            });
            let today = today_utc();
            let future = missing
                .iter()
                .filter(|e| {
                    e.premiere_date.as_deref().and_then(|d| d.get(..10)) > Some(today.as_str())
                })
                .count();
            // Why a show has (no) upcoming episodes: they come only from
            // episodes the server knows of without a file.
            tracing::info!(
                series_id,
                seasons = seasons.len(),
                episodes = episodes.len(),
                missing = missing.len(),
                missing_undated = missing.iter().filter(|e| e.premiere_date.is_none()).count(),
                upcoming = future,
                "series loaded"
            );
            Some(Box::new(crate::series::Series::new(
                &seasons,
                &episodes,
                &missing,
                next.as_ref(),
                &today,
            )))
        }
        (Err(error), _) | (_, Err(error)) => {
            tracing::warn!(series_id, %error, "couldn't load a series' episodes");
            None
        }
    };
    AppEvent::Series {
        id: series_id,
        series,
    }
}

/// A search the quick switcher or the search page asked for.
/// One query per kind of result, side by side, so each row or section fills
/// however many of another kind match. A failure is logged and answers with
/// nothing found.
pub(crate) async fn search(
    client: Client,
    user_id: String,
    request: crate::shell::results::Request,
) -> AppEvent {
    use crate::shell::results::{Filter, Hit, Scope};
    use crate::ui::tokens::{search_page, switcher};
    let term = request.term.as_str();
    let filter = request.refine.to_filter();
    let ask = |types: &'static str, limit: u32| {
        let (client, user_id, filter) = (&client, &user_id, &filter);
        async move {
            row(
                "search",
                client.search(user_id, term, types, limit, filter).await,
            )
        }
    };
    let found: Vec<Vec<BaseItemDto>> = match request.scope {
        Scope::Quick => {
            use crate::shell::switcher::QUERIES;
            #[allow(clippy::cast_possible_truncation, reason = "a handful of columns")]
            let each = switcher::COLUMNS as u32;
            let (series, films, albums) = tokio::join!(
                ask(QUERIES[0], each),
                ask(QUERIES[1], each),
                ask(QUERIES[2], each),
            );
            vec![series, films, albums]
        }
        Scope::Page(Filter::All) => {
            let [series, films, albums, episodes, collections, songs] =
                Filter::KINDS.map(|kind| kind.types().unwrap_or_default());
            let each = search_page::EACH;
            let (series, films, albums, episodes, collections, songs) = tokio::join!(
                ask(series, each),
                ask(films, each),
                ask(albums, each),
                ask(episodes, each),
                ask(collections, each),
                ask(songs, each),
            );
            vec![series, films, albums, episodes, collections, songs]
        }
        Scope::Page(filter) => match filter.types() {
            Some(types) => vec![ask(types, search_page::LIMIT).await],
            None => Vec::new(),
        },
    };
    let hits = found.iter().flatten().filter_map(Hit::from_item).collect();
    AppEvent::Search {
        scope: request.scope,
        attempt: request.attempt,
        hits,
    }
}

/// What the server has to filter `filter`'s kind by (genres, years), for
/// the search page. A failure is logged and answers with nothing: the page
/// then offers every decade and no genres.
pub(crate) async fn search_options(
    client: Client,
    user_id: String,
    filter: crate::shell::results::Filter,
) -> AppEvent {
    use crate::shell::refine::Options;
    let options = match client.filter_options(&user_id, &filter.every_type()).await {
        Ok(found) => Options::from_server(found),
        Err(error) => {
            tracing::warn!(%error, "couldn't load the search filters");
            Options::default()
        }
    };
    AppEvent::SearchOptions { filter, options }
}

/// Unwrap one home row, logging (but swallowing) a failure as an empty row.
fn row(label: &str, result: api::Result<Vec<BaseItemDto>>) -> Vec<BaseItemDto> {
    result.unwrap_or_else(|error| {
        tracing::warn!(row = label, %error, "home row failed to load");
        Vec::new()
    })
}

fn connected_event(
    server_url: String,
    server_name: Option<String>,
    user: Option<UserDto>,
    token: AccessToken,
) -> AppEvent {
    let mut user_id = String::new();
    let mut user_name = String::new();
    let mut avatar_tag = None;
    if let Some(user) = user {
        user_id = user.id.unwrap_or_default();
        user_name = user.name.unwrap_or_default();
        avatar_tag = user.primary_image_tag;
    }
    AppEvent::Connected {
        server_url,
        server_name,
        user_id,
        user_name,
        avatar_tag,
        token,
    }
}

/// Map an API error to a clear, specific, user-facing message. The M0 exit
/// criterion wants unreachable / not-Jellyfin / wrong-password / server-error to
/// each read distinctly.
pub(crate) fn user_message(error: &api::Error) -> String {
    match error {
        api::Error::Network(_) => {
            "Couldn't reach the server. Check the address and that it's online.".to_owned()
        }
        api::Error::NotJellyfin { .. } => {
            "That address responded, but it doesn't look like a Jellyfin server.".to_owned()
        }
        api::Error::Unauthorized => "Incorrect username or password.".to_owned(),
        api::Error::InvalidUrl(_) => "That isn't a valid server address.".to_owned(),
        api::Error::Http { status } => format!("The server returned an error (HTTP {status})."),
        api::Error::Decode(_) => "The server's response couldn't be understood.".to_owned(),
        api::Error::Socket(_) => "Lost the live connection to the server.".to_owned(),
        api::Error::Unsupported(what) => format!("The server can't do that: {what}."),
    }
}
