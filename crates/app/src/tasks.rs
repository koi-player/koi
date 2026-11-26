//! Background async work that feeds the UI (`docs/02 §2.4`).
//!
//! These run on the tokio runtime and return their result as an [`AppEvent`].
//! Async stays confined here; the egui code is synchronous (`docs/06 §6.4`).

use std::time::Duration;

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
fn host_of(base_url: &str) -> String {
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

/// Validate a saved token against `server` to restore a session without a fresh
/// login. A 401 means the token expired (so it's cleared); any other failure
/// keeps it and simply falls back to the login form.
pub(crate) async fn restore(
    server: String,
    account_id: String,
    auth_base: AuthContext,
) -> AppEvent {
    // The credential store is a blocking OS call: not for an async worker.
    let lookup_id = account_id.clone();
    let Some(token) = tokio::task::spawn_blocking(move || secrets::load_token(&lookup_id))
        .await
        .ok()
        .flatten()
    else {
        return AppEvent::RestoreFailed;
    };
    let auth = auth_base.with_token(token.clone());
    let Ok(client) = Client::new(&server, auth) else {
        return AppEvent::RestoreFailed;
    };
    match client.current_user().await {
        Ok(user) => connected_event(server, None, Some(user), token),
        Err(api::Error::Unauthorized) => {
            // Token is stale — drop it so we don't keep retrying with it.
            let _ = tokio::task::spawn_blocking(move || secrets::delete_token(&account_id)).await;
            AppEvent::RestoreFailed
        }
        Err(_) => AppEvent::RestoreFailed,
    }
}

/// Load everything the home screen shows, in one shot. The four browse calls run
/// concurrently; a failed row degrades to empty rather than failing the page, so
/// a partial outage still renders what it can.
pub(crate) async fn load_home(client: Client, user_id: String) -> AppEvent {
    let (resume, next_up, latest, libraries) = tokio::join!(
        client.resume_items(&user_id, 12),
        client.next_up(&user_id, 16),
        client.latest_items(&user_id, 18),
        client.user_views(&user_id),
    );
    let latest = row("recently added", latest);
    let data = HomeData::build(
        &row("continue watching", resume),
        &row("next up", next_up),
        &latest,
        &row("libraries", libraries),
    );
    AppEvent::HomeData(data)
}

/// One item, for its detail page (features/0013). A failure — gone, no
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

/// A search the quick switcher or the search page asked for (features/0013).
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_without_a_name_is_called_by_its_address() {
        assert_eq!(host_of("https://jf.example.com/"), "jf.example.com");
        assert_eq!(
            host_of("http://192.168.1.20:8096/jellyfin"),
            "192.168.1.20:8096/jellyfin"
        );
    }

    #[test]
    fn distinct_errors_get_distinct_messages() {
        let messages = [
            user_message(&api::Error::Unauthorized),
            user_message(&api::Error::NotJellyfin {
                url: "https://x".to_owned(),
            }),
            user_message(&api::Error::InvalidUrl("x".to_owned())),
            user_message(&api::Error::Http { status: 503 }),
        ];
        // Wrong-credentials message is specific; the HTTP one carries the code.
        assert!(messages[0].to_lowercase().contains("password"));
        assert!(messages[3].contains("503"));
        // All distinct and non-empty.
        for (i, a) in messages.iter().enumerate() {
            assert_ne!(*a, "");
            for b in &messages[i + 1..] {
                assert_ne!(a, b);
            }
        }
    }
}
