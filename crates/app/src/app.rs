//! The eframe application: app state, the UI↔runtime bridge, rendering, and
//! persistence. egui code here stays synchronous and only *polls* for results;
//! all I/O happens in [`crate::tasks`].

use std::future::Future;
use std::sync::mpsc::{Receiver, Sender};

use eframe::egui;

use api::{AccessToken, AuthContext};

use crate::config::{self, Account, AppPaths, Config, ConfigPrefs as _, Prefs};
use crate::detail;
use crate::images::ImageStore;
use crate::media::HomeData;
use crate::session::{AppEvent, ConnectedView, NowPlaying, Screen, Sink, UiAction};
use crate::setup::{self, Setup};
use crate::shell;
use crate::splash::Splash;
use crate::splash::avatar::Avatar;
use crate::splash::posters::Posters;
use crate::tasks;
use crate::ui::components::{ButtonKind, Dialog};

mod group;
mod os_media;
pub(crate) mod profile;
mod remote;
mod stream;

pub(crate) const CLIENT_NAME: &str = "Koi";
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// What every `egui::Context` of ours needs before its first frame: the
/// (placeholder) dark visuals and the app's fonts. Shared with the headless
/// UI tests (`ui_test`), so a test frame is styled like the app's.
pub(crate) fn prepare_context(ctx: &egui::Context) {
    // egui's own colours for the appearance in force (dark until the
    // config says otherwise; `appearance::apply` sets them again when it
    // changes). `ui::fonts` registers the icon font and the UI typeface
    // under their own family names.
    crate::appearance::set_visuals(ctx);
    // egui's own few animations — the scroll bars fading in and out — at
    // a pace that reads as a fade, not a blink (egui's default is 1/12 s).
    // Everything of ours goes through `ui::motion`.
    ctx.all_styles_mut(|style| style.animation_time = crate::ui::tokens::scroll::FADE);
    crate::ui::fonts::install(ctx);
    // The logo's letters are drawn in its own families; egui panics on a
    // family it was never given.
    crate::ui::fonts::add_families(ctx, koi_brand::fonts::add);
    crate::ui::fonts::use_system_for_controls(ctx);
}

/// How frosted glass is by default: the configured amount (`0.0`, clear,
/// unless the user changed it), or `KOI_GLASS` for one run.
fn glassiness(configured: f32) -> f32 {
    std::env::var("KOI_GLASS")
        .ok()
        .and_then(|value| value.trim().parse::<f32>().ok())
        .unwrap_or(configured)
}

/// Sets the motion policy up before the first frame: reads the operating
/// system's animation setting, and applies the user's choice — the config
/// file's, unless `KOI_MOTION` overrides it for this run.
fn start_motion(ctx: &egui::Context, configured: crate::ui::motion::Setting) {
    use crate::ui::motion;
    motion::policy::refresh_system_setting();
    let setting = std::env::var("KOI_MOTION")
        .ok()
        .and_then(|value| motion::Setting::parse(&value))
        .unwrap_or(configured);
    // `KOI_MOTION_SPEED=0.2` runs every animation at a fifth of its
    // speed for this run — for photographing one frame by frame.
    let speed = std::env::var("KOI_MOTION_SPEED")
        .ok()
        .and_then(|value| value.trim().parse::<f32>().ok())
        .filter(|speed| speed.is_finite() && *speed > 0.0);
    motion::update_settings(ctx, |settings| {
        settings.setting = setting;
        if let Some(speed) = speed {
            settings.time_scale = speed;
        }
    });
    tracing::info!(?setting, policy = ?setting.resolve(), "motion policy");
}

/// A short message at the top: its symbol, its words (and a second part
/// after them, from the server), and when it goes by itself.
pub(crate) struct Message {
    pub(crate) icon: char,
    pub(crate) title: String,
    pub(crate) text: String,
    pub(crate) until: std::time::Instant,
}

/// The whole application state, owned by eframe.
#[allow(
    clippy::struct_excessive_bools,
    reason = "unrelated flags of separate parts of the app (home loading, a question open, the volume to save), not one state spread over bools"
)]
pub(crate) struct KoiApp {
    /// The tokio runtime's handle. The runtime itself stays in `main`,
    /// which shuts it down without waiting once the window has closed.
    runtime: tokio::runtime::Handle,
    egui_ctx: egui::Context,
    events_tx: Sender<AppEvent>,
    events_rx: Receiver<AppEvent>,
    paths: AppPaths,
    config: Config,
    /// Writes the config file and the credential store off the UI thread,
    /// in order (see `persist`).
    persist: crate::persist::Persist,
    screen: Screen,
    /// The authenticated client, present once connected — used for browse/art.
    client: Option<api::Client>,
    /// Decoded-texture cache shared with the background art-loading tasks.
    images: ImageStore,
    /// Koi Enhanced on this server, asked once after signing in.
    enhanced: crate::enhanced::Enhanced,
    /// The ratings Koi Enhanced has given, by item.
    ratings: crate::ratings::Ratings,
    /// The server's Jellyfin version, once it answered (Settings → Server).
    server_version: crate::shell::settings::Jellyfin,
    /// What Koi keeps on the disk, once measured (Settings → Storage).
    storage: crate::storage::Usage,
    /// What each library's page has loaded and how it is filtered, by
    /// library id.
    library_pages: std::collections::HashMap<String, crate::library::State>,
    /// The loaded home screen (empty until the rows arrive).
    home: HomeData,
    /// Whether a home load is in flight (drives the loading state).
    home_loading: bool,
    /// The shell round the signed-in pages: the library menu, search and
    /// the account menu.
    shell: crate::shell::Shell,
    /// Signing out, or switching server or user, waiting on the user's
    /// answer — and whether the dialog asking it is open.
    leaving: Option<Leave>,
    asking: bool,
    /// Items fetched for their detail pages, by id.
    details: std::collections::HashMap<String, crate::detail::State>,
    /// Series' seasons and episodes, by series id, for their detail cards;
    /// `None` while loading or when they could not be had.
    series: std::collections::HashMap<String, Option<crate::series::Series>>,
    /// What of each item played can be skipped, by item id;
    /// `None` while loading.
    segments: std::collections::HashMap<String, Option<Vec<crate::segments::Segment>>>,
    /// What to watch after each film, for its credits — `None` while on
    /// its way.
    similar: std::collections::HashMap<String, Option<Vec<crate::media::MediaCard>>>,
    /// A search result to open as a detail card once its item is here: its
    /// id, title, and where it was on screen.
    pending_card: Option<(String, String, egui::Rect)>,
    /// The player's volume changed and isn't saved yet: saved once the
    /// pointer lets go, not on every step of a drag.
    volume_unsaved: bool,
    /// The item the player is open on and waiting to start, until its
    /// details are here (`play`).
    waiting_to_play: Option<String>,
    /// The Quick Connect request being waited on, if any — aborted when the
    /// user leaves that step.
    quick_connect: Option<tokio::task::JoinHandle<()>>,
    /// Restoring the active account's saved session, which keeps trying
    /// while its server can't be reached — aborted when the window leaves
    /// that account.
    restoring: Option<tokio::task::JoinHandle<()>>,
    /// Signed in, but the server couldn't be reached yet: its name, for
    /// saying so. Home stays empty until `restoring` gets through.
    offline: Option<String>,
    /// The signed-in screen, set aside while another account is added: Back
    /// returns to it as it was, and only a sign-in to the new account lets
    /// it go.
    parked: Option<ConnectedView>,
    /// Debug-only frame profiler — per-frame history, late-frame detection,
    /// the on-screen readout and the JSON report (see `dev_perf`'s module
    /// doc). Shown on every screen.
    #[cfg(debug_assertions)]
    perf: crate::dev_perf::Perf,
    /// Whether the home screen's items have arrived (or, in preview mode,
    /// been made up) — what a scenario's `wait_for home_loaded` waits for.
    #[cfg(debug_assertions)]
    home_arrived: bool,
    /// The scenario this run was started with, if any (`--scenario`): drives
    /// the app through its own real input path, then writes its results and
    /// closes the window — see `dev_scenario`'s module doc.
    #[cfg(debug_assertions)]
    scenario: Option<crate::dev_scenario::Runner>,
    /// Debug-only component and motion gallery (F2).
    #[cfg(debug_assertions)]
    gallery: crate::dev_gallery::Gallery,
    /// Debug-only dev menu (F1): glass, art loading, the frame readout —
    /// remembered between runs (`dev_menu`).
    #[cfg(debug_assertions)]
    dev_menu: crate::dev_menu::DevMenu,
    /// What the window shows while the app starts (`splash`).
    splash: crate::splash::Splash,
    /// "Watching …" on the user's Discord profile.
    presence: crate::discord::Presence,
    /// The system's media controls and the taskbar button's progress.
    os_media: crate::os_media::OsMedia,
    /// Koi's own updates from GitHub (`update`).
    updater: crate::update::Updater,
    /// Each saved account's picture (the account menu, Settings →
    /// Servers).
    account_pictures: crate::account_pictures::Pictures,
    /// A profile picture just chosen, while its square is picked
    /// (Settings → Profile's crop dialog).
    chosen_picture: Option<std::sync::Arc<image::RgbaImage>>,
    /// The welcome tour, the first time someone is signed in.
    welcome: crate::welcome::Welcome,
    /// The setup after it.
    first_setup: crate::first_setup::FirstSetup,
    /// What's new in this version.
    whats_new: crate::whats_new::WhatsNew,
    /// The player on a sample film, for the tour's player steps.
    demo: crate::demo::Demo,
    /// Check now was pressed (the clock's seconds), and when its answer
    /// came: the notice at the top says so, and the answer a moment.
    update_notice: Option<(f64, Option<f64>)>,
    /// The release the notice last announced, so a found update is said
    /// once, not every frame.
    update_announced: Option<String>,
    /// Watch together: the group machine, the server's
    /// groups for the popover, and the members' pictures — by user name,
    /// from the server's users (looked up once).
    together: crate::together::driver::Together,
    groups: Vec<api::syncplay::GroupInfo>,
    faces: std::collections::HashMap<String, Avatar>,
    people: std::collections::HashMap<String, (String, Option<String>)>,
    people_asked: bool,
    /// What the screen shows of watch together, built each frame.
    group_view: crate::together_ui::GroupView,
    /// The next item started stays paused, unmuted: the group starts it.
    hold_paused: bool,
    /// What another session asked to be played, with the audio and subtitle
    /// streams it named, until the item starts (`app/remote.rs`).
    remote_tracks: Option<(String, Option<i32>, Option<i32>)>,
    /// The other devices the player may cast to (id, name), when they were
    /// last asked for, and the one cast to now (`app/remote.rs`).
    cast_devices: Vec<(String, String)>,
    cast_asked: Option<std::time::Instant>,
    casting: Option<(String, String)>,
    /// The server's transcode of what plays, if it is one
    /// (`app/stream.rs`); a film to play as it is whatever the quality
    /// (the server would not transcode it); the line measured, or being.
    transcode: Option<stream::ActiveTranscode>,
    /// Which asking of the server for a transcode is the newest: an answer
    /// to an older one (the quality changed again meanwhile) is dropped.
    transcode_serial: u64,
    force_direct: Option<String>,
    speed_testing: bool,
    speed_asked: bool,
    /// The live connection dropped: a group must be rejoined when it is
    /// back (v12 ends the session with it).
    server_lost: bool,
    /// The bar at the foot while the group's film plays on without us.
    away_bar: Option<crate::together_bar::Away>,
    /// What has been reported to the server as playing, and the task that
    /// reports it (`playstate.rs`).
    playstate: crate::playstate::Tracker,
    playstate_sender: crate::playstate::Sender,
    /// A short message showing at the top (`notice.rs`): one of the app's
    /// own ("Picture changed") or from the server's dashboard.
    message: Option<Message>,
    /// The live connection to the server while signed in.
    server_events: Option<crate::server_events::ServerEvents>,
    /// When to reload Home because the server said something changed;
    /// changes arriving before then fold into the same reload.
    refresh_home_at: Option<std::time::Instant>,
}

impl KoiApp {
    /// Build the app and kick off a best-effort session restore if a previous
    /// server is on record (without blocking startup on the network).
    #[allow(
        clippy::too_many_lines,
        clippy::needless_pass_by_value,
        reason = "one place that sets up every part of the app, from what main hands it"
    )]
    pub(crate) fn new(
        cc: &eframe::CreationContext<'_>,
        runtime: tokio::runtime::Handle,
        paths: AppPaths,
        config: Config,
        #[cfg(debug_assertions)] scenario: Option<crate::dev_scenario::Launch>,
        #[cfg(debug_assertions)] dev_settings: crate::dev_menu::DevSettings,
    ) -> Self {
        prepare_context(&cc.egui_ctx);
        start_motion(&cc.egui_ctx, config::motion(config.appearance.motion));
        let glass = &config.appearance.glass;
        crate::ui::material::system::refresh(!glass.ignores_system);
        crate::ui::material::set_glassiness(&cc.egui_ctx, glassiness(glass.intensity));
        crate::tracks::set_preference(&cc.egui_ctx, config.prefs().subtitle_preference());
        crate::tracks::set_audio_language(&cc.egui_ctx, config.prefs().audio_language);
        crate::keys::install(&cc.egui_ctx, config.prefs().keys);
        crate::spatial::follow(&config.audio.device);
        crate::spatial::watch(&cc.egui_ctx);
        // A scenario starts without the splash unless `KOI_SPLASH` asks
        // for it: it would cover the first seconds of every screenshot and
        // measurement.
        #[cfg(debug_assertions)]
        let skip_splash = scenario.is_some() && std::env::var_os("KOI_SPLASH").is_none();
        #[cfg(not(debug_assertions))]
        let skip_splash = false;
        let splash = if skip_splash {
            crate::splash::Splash::skipped()
        } else {
            crate::splash::Splash::new(&runtime, &paths.cache_dir, &cc.egui_ctx)
        };
        #[cfg(debug_assertions)]
        let testing = scenario.is_some();
        #[cfg(not(debug_assertions))]
        let testing = false;
        let presence = start_presence(&config, &paths, &runtime, testing);
        let (events_tx, events_rx) = std::sync::mpsc::channel();
        // Scenario runs start muted and stay so until a scenario's `mute`
        // step says otherwise: they are run over and over, unattended, and
        // nobody wants a film's soundtrack each time. Remembered by the
        // player and honoured when playback starts. (Not every dev build:
        // the perf build is also the one used to watch, and there a muted
        // player that a volume change can't unmute is a bug.)
        #[cfg(debug_assertions)]
        if scenario.is_some() {
            crate::player::force_mute(true);
        }
        #[cfg(debug_assertions)]
        let gallery = crate::dev_gallery::Gallery::new(&paths.cache_dir, &cc.egui_ctx);
        #[cfg(debug_assertions)]
        let preview = std::env::var("KOI_DEV_PREVIEW_SHELL").is_ok()
            || scenario
                .as_ref()
                .is_some_and(crate::dev_scenario::Launch::preview_data);
        // Scenarios start from nothing kept, so each run loads the same way.
        let images = if testing {
            ImageStore::new()
        } else {
            ImageStore::with_disk(paths.shared_cache_dir.join("images"), &runtime)
        };
        let updater = crate::update::Updater::start(
            &runtime,
            &cc.egui_ctx,
            config::channel(config.updates.channel),
            config.updates.check,
        );
        // The dev menu's settings, remembered from the last run — not for a
        // scenario, which starts from the defaults and saves nothing.
        #[cfg(debug_assertions)]
        let mut perf = crate::dev_perf::Perf::default();
        #[cfg(debug_assertions)]
        let dev_menu = crate::dev_menu::DevMenu::new(
            scenario
                .is_none()
                .then_some((dev_settings, paths.cache_dir.as_path())),
            &images,
            &mut perf,
        );
        #[cfg(debug_assertions)]
        let scenario = scenario.map(|launch| {
            crate::dev_scenario::Runner::new(
                launch,
                &cc.egui_ctx,
                paths.log_dir.join(crate::LOG_FILE_NAME),
            )
        });
        let mut app = Self {
            runtime: runtime.clone(),
            egui_ctx: cc.egui_ctx.clone(),
            events_tx,
            events_rx,
            paths,
            config,
            screen: Screen::Connecting,
            client: None,
            persist: crate::persist::Persist::start(),
            images,
            enhanced: crate::enhanced::Enhanced::default(),
            ratings: crate::ratings::Ratings::default(),
            server_version: crate::shell::settings::Jellyfin::Asking,
            storage: crate::storage::Usage::default(),
            library_pages: std::collections::HashMap::new(),
            home: HomeData::default(),
            home_loading: false,
            shell: crate::shell::Shell::default(),
            leaving: None,
            asking: false,
            details: std::collections::HashMap::new(),
            series: std::collections::HashMap::new(),
            segments: std::collections::HashMap::new(),
            similar: std::collections::HashMap::new(),
            pending_card: None,
            volume_unsaved: false,
            waiting_to_play: None,
            quick_connect: None,
            restoring: None,
            offline: None,
            parked: None,
            #[cfg(debug_assertions)]
            perf,
            #[cfg(debug_assertions)]
            home_arrived: false,
            #[cfg(debug_assertions)]
            scenario,
            #[cfg(debug_assertions)]
            gallery,
            #[cfg(debug_assertions)]
            dev_menu,
            splash,
            presence,
            os_media: crate::os_media::OsMedia::default(),
            server_events: None,
            refresh_home_at: None,
            account_pictures: crate::account_pictures::Pictures::default(),
            chosen_picture: None,
            welcome: crate::welcome::Welcome::default(),
            first_setup: crate::first_setup::FirstSetup::default(),
            whats_new: crate::whats_new::WhatsNew::default(),
            demo: crate::demo::Demo::default(),
            update_notice: None,
            update_announced: None,
            together: crate::together::driver::Together::default(),
            groups: Vec::new(),
            faces: std::collections::HashMap::new(),
            people: std::collections::HashMap::new(),
            people_asked: false,
            group_view: crate::together_ui::GroupView::default(),
            hold_paused: false,
            remote_tracks: None,
            cast_devices: Vec::new(),
            cast_asked: None,
            casting: None,
            transcode: None,
            transcode_serial: 0,
            force_direct: None,
            speed_testing: false,
            speed_asked: false,
            server_lost: false,
            away_bar: None,
            playstate: crate::playstate::Tracker::default(),
            playstate_sender: crate::playstate::Sender::start(&runtime),
            message: None,
            updater,
        };
        // Dev-only: show the card screen with made-up items, bypassing
        // login/restore entirely, so the UI can be worked on and tested
        // without a Jellyfin server: a scenario with `data = "preview"`
        // (`dev_scenario`), or the `KOI_DEV_PREVIEW_SHELL` variable.
        #[cfg(debug_assertions)]
        if preview {
            app.apply_dev_preview(&cc.egui_ctx);
            return app;
        }

        app.start_session(&cc.egui_ctx);
        app
    }

    /// What Discord should show the user watching: the item in the player,
    /// if it is open.
    fn watching(&self) -> Option<crate::discord::Watching> {
        use crate::discord::{Clock, Watching};
        let Screen::Connected(view) = &self.screen else {
            return None;
        };
        let playing = view.playing.as_ref()?;
        let found = match self.details.get(&playing.item_id) {
            Some(detail::State::Ready(found)) => Some(found.as_ref()),
            _ => None,
        };
        // Not for the kinds switched off in Settings → Discord
        // Until the item's details are here its kind is not known, and
        // nothing is shown.
        let discord = &self.config.discord;
        let shown = match found.map(|found| found.kind) {
            Some("Episode") => discord.shows,
            Some("Song" | "Album" | "Audio") => discord.music,
            Some(_) => discord.movies,
            None => discord.movies && discord.shows && discord.music,
        };
        if !shown {
            return None;
        }
        let card = found.map(|found| &found.card);
        let (title, subtitle) = card.map_or_else(
            || (playing.title.clone(), String::new()),
            |card| (card.title.clone(), card.subtitle.clone()),
        );
        // The poster (a series' for an episode), if this account chose
        // posters and Discord can fetch it: only from a server on the
        // internet, so only over https.
        let posters = self.config.account_prefs().discord.posters;
        let poster = self
            .client
            .as_ref()
            .filter(|client| posters && client.base_url().starts_with("https://"))
            .zip(card.filter(|card| card.image_tag.is_some()))
            .map(|(client, card)| {
                client.public_image_url(
                    &card.art_id,
                    api::ImageType::Primary,
                    card.image_tag.as_deref(),
                    // 512 looked pixelated in Discord,
                    // though the server sent a sharp 512×768: Discord fits
                    // the poster into a square and resizes it itself.
                    1024,
                )
            });
        let clock = match crate::player::playback() {
            Some((_, true)) => Clock::Paused,
            Some((playback, false)) if playback.duration > 0.0 => Clock::playing(
                std::time::SystemTime::now(),
                playback.position,
                Some(playback.duration),
            ),
            _ => Clock::Unknown,
        };
        if clock == Clock::Paused && !discord.while_paused {
            return None;
        }
        Some(Watching {
            title,
            subtitle,
            clock,
            poster,
        })
    }

    /// Opens the player on `item_id`. It starts once the item's own details
    /// are here — where it was left off, the subtitles the server picks for
    /// the user, its chapters and trickplay. An episode played from its
    /// series' card has none of them yet, and started at its beginning with
    /// no subtitles when it didn't wait for them.
    fn play(&mut self, item_id: String, title: String) {
        // In a group, it plays for the whole group: the server's queue
        // update loads it everywhere, here too. The card
        // it grew from waits, full window, for that.
        if self.group_play(&item_id) {
            crate::home::zoom::wait_for_player(&self.egui_ctx);
            return;
        }
        // Grown from a card: its player now. Without one (search's Play),
        // it grows out of the middle first.
        if crate::home::zoom::showing(&self.egui_ctx) {
            self.play_here(item_id, title);
        } else {
            let card = self.card_of(&item_id, &title);
            crate::home::zoom::grow_into_player(&self.egui_ctx, &card);
        }
    }

    /// The card of `item_id` for growing the player out of: its own, once
    /// its details are here; a bare one meanwhile.
    pub(crate) fn card_of(&mut self, item_id: &str, title: &str) -> crate::media::MediaCard {
        match self.details.get(item_id) {
            Some(detail::State::Ready(found)) => found.card.clone(),
            Some(_) => crate::media::MediaCard::bare(item_id, title),
            None => {
                self.load_item(item_id.to_owned());
                crate::media::MediaCard::bare(item_id, title)
            }
        }
    }

    /// A film started for the window (a group's, joined) has no title until
    /// its details arrive: put it in once they have.
    fn fill_playing_title(&mut self) {
        let Screen::Connected(view) = &mut self.screen else {
            return;
        };
        let Some(playing) = view.playing.as_mut().filter(|p| p.title.is_empty()) else {
            return;
        };
        if let Some(detail::State::Ready(found)) = self.details.get(&playing.item_id) {
            playing.title.clone_from(&found.card.title);
        }
    }

    /// Tells the server what plays here, as it changes (`playstate.rs`).
    fn report_playstate(&mut self) {
        let playing = match &self.screen {
            Screen::Connected(view) => view.playing.as_ref().map(|p| p.item_id.clone()),
            _ => None,
        };
        // Once its first frame is there, until it ends or closes.
        let seen = playing
            .filter(|_| crate::player::video_ready())
            .and_then(|item_id| {
                let (playback, paused) = crate::player::playback()?;
                // The transcode of this film, if what plays is one.
                let transcode = self.transcode.as_ref().filter(|t| t.item_id == item_id);
                // Which streams play, as the server numbers them.
                let (audio_index, subtitle_index) = match self.details.get(&item_id) {
                    Some(detail::State::Ready(found)) => {
                        found.streams.as_ref().map_or((None, None), |streams| {
                            streams.server_indices(streams.chosen(&self.egui_ctx, &item_id))
                        })
                    }
                    _ => (None, None),
                };
                (!playback.ended).then(|| {
                    #[allow(
                        clippy::cast_possible_truncation,
                        reason = "a position in ms, a volume 0-100"
                    )]
                    api::playstate::PlayState {
                        media_source_id: item_id.clone(),
                        item_id,
                        position_ms: (playback.position * 1_000.0).round() as i64,
                        duration_ms: (playback.duration * 1_000.0).round() as i64,
                        paused,
                        muted: playback.muted,
                        // Jellyfin's volume is 0–100: a boost is full.
                        volume: playback.volume.min(100.0).round() as i32,
                        audio_index,
                        subtitle_index,
                        // A transcode has the server's own; else the tracker
                        // gives one, once per playback.
                        play_session_id: transcode
                            .map_or_else(String::new, |t| t.play_session_id.clone()),
                        transcoding: transcode.is_some(),
                    }
                })
            });
        let reports = self.playstate.step(crate::together::clock::now_ms(), seen);
        // Something stopped past nine tenths of the way is watched. (The
        // server is meant to decide that from the stop; it didn't here.)
        let finished: Vec<String> = reports
            .iter()
            .filter_map(|report| match report {
                // Not from a dev build, which reports nothing it plays.
                crate::playstate::Report::Stopped(state)
                    if crate::playstate::REPORTS
                        && crate::playstate::watched_to_the_end(state)
                        && !crate::watched::is(&self.egui_ctx, &state.item_id, false) =>
                {
                    Some(state.item_id.clone())
                }
                _ => None,
            })
            .collect();
        if let Some(client) = &self.client {
            for report in reports {
                self.playstate_sender.send(client.clone(), report);
            }
        }
        for id in finished {
            self.mark(id, shell::Mark::Watched, true);
        }
    }

    /// Plays `item_id` in this window's player, whatever the group.
    fn play_here(&mut self, item_id: String, title: String) {
        crate::home::zoom::player_opened(&self.egui_ctx);
        if let Screen::Connected(view) = &mut self.screen {
            view.playing = Some(NowPlaying {
                item_id: item_id.clone(),
                title,
            });
        }
        if self.client.is_none() {
            tracing::warn!("play requested with no active client; ignoring");
            return;
        }
        self.waiting_to_play = Some(item_id);
        self.load_item_showing();
        self.start_when_ready();
    }

    /// Starts the item [`Self::play`] is waiting on, once its details are
    /// here — or couldn't be had, when it starts with mpv's own choices.
    fn start_when_ready(&mut self) {
        let Some(item_id) = self.waiting_to_play.clone() else {
            return;
        };
        if matches!(self.details.get(&item_id), Some(detail::State::Loading)) {
            return;
        }
        self.waiting_to_play = None;
        self.start_playing(&item_id);
    }

    /// Hands `item_id` to mpv, with its tracks and its starting point.
    fn start_playing(&mut self, item_id: &str) {
        let item_id = item_id.to_owned();
        // Streams another session asked for, if it asked for this item.
        if self
            .remote_tracks
            .as_ref()
            .is_some_and(|(asked, ..)| *asked == item_id)
        {
            self.apply_remote_tracks();
        }
        if let Some(client) = &self.client {
            let url = client.direct_stream_url(&item_id);
            // The tracks chosen on the detail card, or the server's
            // pick; mpv's own if the item isn't here.
            let found = match self.details.get(&item_id) {
                Some(detail::State::Ready(found)) => Some(found),
                _ => None,
            };
            // An episode nothing was chosen for: the like of the tracks
            // chosen for its series (on the series' card, or in another
            // episode), if any were.
            if !crate::tracks::has_choice(&self.egui_ctx, &item_id)
                && let Some(found) = found
                && let (Some(series_id), Some(streams)) =
                    (found.card.series_id.as_deref(), found.streams.as_ref())
                && let Some(like) = crate::tracks::for_series(&self.egui_ctx, series_id, streams)
            {
                crate::tracks::choose(&self.egui_ctx, &item_id, like);
            }
            let mut pick = found.and_then(|found| found.streams.as_ref()).map_or_else(
                Default::default,
                |streams| {
                    let choice = streams.chosen(&self.egui_ctx, &item_id);
                    streams.pick(choice, |source, index, format| {
                        client.subtitle_url(&item_id, source, index, format)
                    })
                },
            );
            // Where to start: a scene or Start over asked for, or
            // where it was left off.
            let start = crate::about::take_start(&self.egui_ctx, &item_id)
                .or_else(|| found.and_then(|found| found.about.resume));
            pick.start = start.filter(|s| *s > 0.0).map(|s| format!("{s:.3}"));
            // What the quality chosen means for this file: the server
            // makes the stream, and it is played when it is ready.
            if let Some(plan) = self.transcode_plan(&item_id, start) {
                self.begin_transcode(plan);
                return;
            }
            let had_details = found.is_some();
            self.force_direct = None;
            // The old stream goes on until the new one is loaded: ending its
            // encoding first ends the file under the player, which then
            // looks like the film's end.
            let before = self.transcode.take();
            // Whatever transcode is still being made is not wanted now.
            self.transcode_serial += 1;
            crate::player::load(&url, &pick);
            self.after_load(&item_id);
            self.stop_encoding_of(before);
            tracing::info!(
                item_id,
                details = had_details,
                start = pick.start.as_deref().unwrap_or("beginning"),
                audio = pick.audio,
                subtitle = pick.subtitle,
                subtitle_file = pick.subtitle_file.is_some(),
                "player: starting"
            );
        }
    }

    /// Fetches the pictures a screen asked for while it was drawn (the
    /// detail card's episodes, the player's trickplay), and those it may
    /// soon show (the detail card of the card under the pointer).
    fn fetch_wanted_images(&self) {
        let wanted = crate::images::ImageStore::take_wanted(&self.egui_ctx);
        let previews = crate::images::ImageStore::take_previews(&self.egui_ctx);
        if let Some(client) = &self.client {
            for (key, tag) in wanted {
                self.images
                    .prefetch(&self.egui_ctx, &self.runtime, client, key, tag);
            }
            for (key, tag) in previews {
                self.images
                    .preview(&self.egui_ctx, &self.runtime, client, key, tag);
            }
        }
    }

    /// Once a frame. While the player is open its item's details (chapters,
    /// tracks, trickplay) are fetched — the pages that otherwise do that
    /// aren't drawn — and it starts once they are here. A changed volume is
    /// saved once the pointer lets go.
    fn player_housekeeping(&mut self, ui: &egui::Ui) {
        if matches!(&self.screen, Screen::Connected(view) if view.playing.is_some()) {
            self.load_item_showing();
            self.start_when_ready();
            self.load_player_extras();
        }
        if self.volume_unsaved && !ui.input(|i| i.pointer.any_down()) {
            self.volume_unsaved = false;
            self.persist
                .save_config(&self.config, &self.paths.config_file);
        }
        // The computer stays awake while something plays (and the screen
        // while there is a picture); paused or ended, it may sleep as its
        // settings say.
        let playing =
            crate::player::playback().is_some_and(|(playback, paused)| !paused && !playback.ended);
        crate::player::awake::set(playing, playing && crate::player::video_ready());
    }

    /// What the player needs besides the item: what of it
    /// can be skipped, and — for an episode — its series, for the episode
    /// list and Next episode. Each fetched once.
    fn load_player_extras(&mut self) {
        let Screen::Connected(view) = &self.screen else {
            return;
        };
        let Some(item_id) = view.playing.as_ref().map(|p| p.item_id.clone()) else {
            return;
        };
        if !self.segments.contains_key(&item_id) {
            #[cfg(debug_assertions)]
            if self.client.is_none() {
                let made_up = crate::home::preview::segments(&item_id);
                self.segments.insert(item_id.clone(), Some(made_up));
            }
            if let Some(client) = self.client.clone() {
                self.segments.insert(item_id.clone(), None);
                self.spawn(tasks::load_segments(client, item_id.clone()));
            }
        }
        // A film whose credits are marked: what to watch after it, for the
        // credits.
        let found = match self.details.get(&item_id) {
            Some(detail::State::Ready(found)) => Some(found.as_ref()),
            _ => None,
        };
        let film = found.is_some_and(|found| found.kind == "Film");
        // Credits marked by the server, or a last chapter named and timed
        // like them.
        let by_chapters = found.is_some_and(|found| {
            let seconds = f64::from(found.card.runtime_minutes.unwrap_or(0)) * 60.0;
            crate::segments::credits_from_chapters(
                found
                    .about
                    .scenes
                    .iter()
                    .map(|s| (s.start, s.name.as_str())),
                seconds,
            )
            .is_some()
        });
        let credits = by_chapters
            || self
                .segments
                .get(&item_id)
                .and_then(Option::as_ref)
                .is_some_and(|found| found.iter().any(|s| s.kind == api::SegmentKind::Outro));
        if film
            && credits
            && !self.similar.contains_key(&item_id)
            && let Some((client, user)) = self.signed_in()
        {
            self.similar.insert(item_id.clone(), None);
            self.spawn(tasks::load_similar(client, user, item_id.clone()));
        }
        let series_id = match self.details.get(&item_id) {
            Some(detail::State::Ready(found)) if found.kind == "Episode" => {
                found.card.series_id.clone()
            }
            _ => None,
        };
        if let Some(series_id) = series_id
            && !self.series.contains_key(&series_id)
        {
            self.load_series(series_id);
        }
    }

    /// Plays episode `n` of the series playing, in place: the tracks chosen
    /// now carried over to it, its title the series' with its number.
    fn play_episode(&mut self, n: usize) {
        let Screen::Connected(view) = &self.screen else {
            return;
        };
        let Some(item_id) = view.playing.as_ref().map(|p| p.item_id.clone()) else {
            return;
        };
        let Some(detail::State::Ready(found)) = self.details.get(&item_id) else {
            return;
        };
        let Some(episode) = found
            .card
            .series_id
            .as_ref()
            .and_then(|id| self.series.get(id))
            .and_then(Option::as_ref)
            .and_then(|series| series.episodes.get(n))
        else {
            return;
        };
        let title = episode.title(&found.card.title);
        let id = episode.id.clone();
        // The tracks playing now go on to the next (`start_playing`).
        if let (Some(series_id), Some(streams)) =
            (found.card.series_id.as_deref(), found.streams.as_ref())
        {
            let chosen = streams.chosen(&self.egui_ctx, &item_id);
            crate::tracks::choose_for_series(&self.egui_ctx, series_id, streams, chosen);
        }
        tracing::info!(from = item_id, to = id, "player: switching episode");
        self.play(id, title);
    }

    /// The episodes before and after the one playing, by their place in
    /// its series (`player_screen::episode_steps`); none for a film, or
    /// before the series' episodes are here.
    fn episode_steps(&self) -> (Option<usize>, Option<usize>) {
        let Screen::Connected(view) = &self.screen else {
            return (None, None);
        };
        let Some(item_id) = view.playing.as_ref().map(|p| p.item_id.as_str()) else {
            return (None, None);
        };
        let Some(detail::State::Ready(found)) = self.details.get(item_id) else {
            return (None, None);
        };
        found
            .card
            .series_id
            .as_ref()
            .and_then(|id| self.series.get(id))
            .and_then(Option::as_ref)
            .map_or((None, None), |series| {
                crate::player_screen::episode_steps(series, item_id)
            })
    }

    /// Does what was done with the player's controls.
    fn player_act(&mut self, act: crate::player_screen::Act) {
        use crate::player_screen::Act;
        if self.group_act(&act) {
            return;
        }
        match act {
            Act::Group(ask) => self.group_ask(ask),
            Act::Close => {
                crate::together_ui::close_popovers(&self.egui_ctx);
                self.waiting_to_play = None;
                crate::player::stop();
                if let Screen::Connected(view) = &mut self.screen {
                    view.playing = None;
                }
                // Leaving the film leaves full screen too.
                crate::player::fullscreen::set(&self.egui_ctx, false);
            }
            Act::Pause => crate::player::toggle_pause(),
            Act::Seek { to, exact } => {
                crate::player::seek(to, exact);
            }
            Act::Volume(volume) => {
                let max = f64::from(crate::config::max_volume(self.config.audio.max_volume));
                let volume = volume.clamp(0.0, max);
                crate::player::set_volume(volume);
                // Only up to 100 is kept: a boost is for this video.
                self.config.playback.volume = volume.min(100.0);
                self.volume_unsaved = true;
            }
            Act::Mute(mute) => crate::player::set_mute(mute),
            Act::Speed(speed) => crate::player::set_speed(speed),
            Act::SubDelay(Some(by)) => crate::player::nudge_sub_delay(by),
            Act::SubDelay(None) => crate::player::set_sub_delay(0.0),
            Act::Fullscreen(on) => crate::player::fullscreen::set(&self.egui_ctx, on),
            Act::Episode(n) => self.play_episode(n),
            Act::Play(id, title) => self.play_here(id, title),
            Act::Cast(cast) => self.cast_act(cast),
            Act::Quality(quality) => self.set_quality(quality),
            Act::SpeedTest => self.start_speed_test(),
            Act::Tracks(choice) => {
                let Screen::Connected(view) = &self.screen else {
                    return;
                };
                let Some(item_id) = view.playing.as_ref().map(|p| p.item_id.clone()) else {
                    return;
                };
                crate::tracks::choose(&self.egui_ctx, &item_id, choice);
                // A transcode carries one audio track and burns its images
                // in: another is another stream.
                if self
                    .transcode
                    .as_ref()
                    .is_some_and(|t| t.item_id == item_id)
                {
                    self.restart_playing();
                    return;
                }
                let (Some(client), Some(detail::State::Ready(found))) =
                    (&self.client, self.details.get(&item_id))
                else {
                    return;
                };
                if let Some(streams) = &found.streams {
                    // An episode's: how the series is watched, from now on.
                    if let Some(series_id) = found.card.series_id.as_deref() {
                        crate::tracks::choose_for_series(
                            &self.egui_ctx,
                            series_id,
                            streams,
                            choice,
                        );
                    }
                    let pick = streams.pick(choice, |source, index, format| {
                        client.subtitle_url(&item_id, source, index, format)
                    });
                    let number = crate::player::set_tracks(&pick);
                    // In a group, the others wait while the player takes
                    // them up.
                    let out = self.together.tracks_changed(number);
                    self.group_run(out);
                }
            }
        }
    }

    /// Restores the saved session — its user greeted by the splash straight
    /// away, with their cached avatar, while it is being restored — or, with
    /// none on record, starts the first-launch setup.
    fn start_session(&mut self, ctx: &egui::Context) {
        if let Some(account) = self.config.active_account().cloned()
            && !self.splash.done()
        {
            let avatar = Avatar::load(
                &self.runtime,
                &self.paths.shared_cache_dir,
                None,
                &account.user_id,
                account.avatar_tag.as_deref(),
                ctx,
            );
            self.splash
                .greet(greeting(&account.user_name, false), avatar);
        }
        if let Some(account) = self.config.active_account() {
            let server = account.server_url.clone();
            let id = account.id.clone();
            self.start_restore(server, id);
        } else if self.config.accounts.is_empty() {
            self.screen = Screen::Setup(Box::new(Setup::new()));
        } else {
            // Saved accounts, none chosen (a new window):
            // signing in again, not a first welcome.
            self.screen = Screen::Setup(Box::new(Setup::signed_out()));
        }
    }

    /// Dev-only: populate `screen`/`home`/`images` with a handful of
    /// synthetic, colorful items (real `ImageStore` textures, not flat
    /// placeholders — the continuous-corner rendering and the detail-card
    /// transition both need varied content to judge against), bypassing
    /// login/restore entirely. See where [`Self::new`] calls it.
    #[cfg(debug_assertions)]
    fn apply_dev_preview(&mut self, ctx: &egui::Context) {
        self.home_arrived = true;
        self.screen = Screen::Connected(ConnectedView {
            account: Account {
                id: "dev-preview".to_owned(),
                server_url: "https://example.invalid".to_owned(),
                server_name: Some("Preview Server".to_owned()),
                user_id: String::new(),
                user_name: "Preview".to_owned(),
                avatar_tag: None,
                last_used: None,
            },
            playing: None,
        });

        self.home = crate::home::preview::data(ctx, &self.images);
        self.shell.set_libraries(self.home.views.clone());
    }

    /// The base auth context (no token) identifying this install.
    fn base_auth(&self) -> AuthContext {
        AuthContext::new(
            CLIENT_NAME,
            config::device_name(),
            self.config.device.id.clone(),
            VERSION,
        )
    }

    /// Back to the setup, from `server` (and `username`, if known): the
    /// server is looked up again at once and the setup lands on signing in.
    /// With no server, the setup starts from the beginning.
    fn setup_again(&mut self, server: String, username: String) {
        if server.trim().is_empty() {
            self.screen = Screen::Setup(Box::new(Setup::new()));
            return;
        }
        let (setup, command) = Setup::again(server, username);
        self.screen = Screen::Setup(Box::new(setup));
        if let Some(command) = command {
            self.run_setup(command);
        }
    }

    /// Start the work the setup screen asked for.
    fn run_setup(&mut self, command: setup::Command) {
        match command {
            setup::Command::FindServer { attempt, address } => {
                self.spawn(tasks::find_server(attempt, address, self.base_auth()));
            }
            setup::Command::SignIn {
                attempt,
                found,
                username,
                password,
            } => self.spawn(tasks::sign_in(attempt, found, username, password)),
            setup::Command::QuickConnect { attempt, found } => {
                self.stop_quick_connect();
                let sink = Sink {
                    events: self.events_tx.clone(),
                    ctx: self.egui_ctx.clone(),
                };
                self.quick_connect = Some(
                    self.runtime
                        .spawn(tasks::quick_connect(attempt, found, sink)),
                );
            }
            setup::Command::StopQuickConnect => self.stop_quick_connect(),
            setup::Command::Cancel => {
                // Back from adding an account: the one the user was on is
                // still the active one, and still signed in — its screen
                // comes back as it was.
                self.stop_quick_connect();
                match self.parked.take() {
                    Some(view) => self.screen = Screen::Connected(view),
                    None => self.restore_active(),
                }
            }
        }
    }

    fn stop_quick_connect(&mut self) {
        if let Some(task) = self.quick_connect.take() {
            task.abort();
        }
    }

    /// Run `future` on the runtime, deliver its [`AppEvent`] to the UI thread, and
    /// wake the UI.
    fn spawn(&self, future: impl Future<Output = AppEvent> + Send + 'static) {
        let tx = self.events_tx.clone();
        let ctx = self.egui_ctx.clone();
        self.runtime.spawn(async move {
            let event = future.await;
            // A failed send just means the UI is gone — ignore it.
            let _ = tx.send(event);
            ctx.request_repaint();
        });
    }

    fn logout(&mut self) {
        if let Some(id) = self
            .config
            .active_account()
            .map(|account| account.id.clone())
        {
            self.persist.delete_token(&id);
            self.persist.account(
                &self.paths.accounts_file,
                crate::accounts::Change::Remove(id.clone()),
            );
            self.config.remove_account(&id);
            self.persist
                .save_config(&self.config, &self.paths.config_file);
        }
        // Ends the session on the server as well, so the token stops working
        // there too. Best-effort, off this thread: signing
        // out here never waits on the network.
        if let Some(client) = self.client.clone() {
            drop(self.runtime.spawn(async move {
                if let Err(error) = client.logout().await {
                    tracing::warn!(%error, "couldn't end the session on the server");
                }
            }));
        }
        // The splash's posters are this account's library, and its avatar
        // their face: gone with it.
        crate::splash::posters::clear(&self.runtime, &self.paths.cache_dir);
        crate::splash::avatar::clear(&self.runtime, &self.paths.shared_cache_dir);
        self.leave_session();
        // Another saved account takes over (`remove_account` made it
        // active); with none, a clean setup, server field included, so
        // nothing of the last account is left on screen.
        if self.config.active_account().is_some() {
            self.restore_active();
        } else {
            self.screen = Screen::Setup(Box::new(Setup::signed_out()));
        }
    }

    /// Lets go of the signed-in session in this window: the player, the
    /// client, the live connection, and what was loaded with them. The
    /// account itself (and its token) stays saved.
    fn leave_session(&mut self) {
        self.stop_restore();
        crate::player::stop();
        // What was playing has stopped: say so while there is a client to
        // say it with.
        let reports = self.playstate.step(crate::together::clock::now_ms(), None);
        if let Some(client) = &self.client {
            for report in reports {
                self.playstate_sender.send(client.clone(), report);
            }
        }
        self.presence.set(None);
        self.client = None;
        self.server_events = None;
        self.refresh_home_at = None;
        crate::watched::forget_all(&self.egui_ctx);
        self.enhanced = crate::enhanced::Enhanced::default();
        self.ratings.clear();
        self.server_version = crate::shell::settings::Jellyfin::Asking;
        self.library_pages.clear();
        self.home = HomeData::default();
        self.home_loading = false;
        self.shell.reset();
        self.details.clear();
        self.series.clear();
        // The group was this session's; the new one isn't in it.
        self.together = crate::together::driver::Together::default();
        self.groups.clear();
        self.faces.clear();
        self.people.clear();
        self.people_asked = false;
    }

    /// Signs in as the active account with its saved token, as at start-up
    /// — after switching, signing out of another, or backing out of adding
    /// one.
    fn restore_active(&mut self) {
        let Some(account) = self.config.active_account() else {
            self.screen = Screen::Setup(Box::new(Setup::signed_out()));
            return;
        };
        let (server, id) = (account.server_url.clone(), account.id.clone());
        tracing::info!(account = %id, "accounts: signing in with the saved token");
        self.screen = Screen::Connecting;
        self.start_restore(server, id);
    }

    /// Restores account `id`'s session on `server`, in place of any restore
    /// still trying.
    fn start_restore(&mut self, server: String, id: String) {
        self.stop_restore();
        let sink = Sink {
            events: self.events_tx.clone(),
            ctx: self.egui_ctx.clone(),
        };
        self.restoring =
            Some(
                self.runtime
                    .spawn(tasks::restore(server, id, self.base_auth(), sink)),
            );
    }

    /// Stops a restore that is still trying, and forgets being offline.
    fn stop_restore(&mut self) {
        if let Some(task) = self.restoring.take() {
            task.abort();
        }
        self.offline = None;
    }

    /// The server of the account being restored couldn't be reached: the
    /// user stays signed in to it — their name, picture and window, with
    /// no client yet, so nothing asks the server — while the restore keeps
    /// trying. Only the server refusing the token signs out.
    fn on_offline(&mut self, account_id: &str) {
        if !matches!(self.screen, Screen::Connecting) {
            return;
        }
        let Some(account) = self
            .config
            .active_account()
            .filter(|account| account.id == account_id)
            .cloned()
        else {
            return;
        };
        self.offline = Some(
            account
                .server_name
                .clone()
                .unwrap_or_else(|| tasks::host_of(&account.server_url)),
        );
        self.shell.set_prefs(self.config.prefs());
        self.egui_ctx
            .send_viewport_cmd(egui::ViewportCommand::Title(window_title(
                &account.user_name,
                self.paths.window,
            )));
        self.shell.set_avatar(Avatar::load(
            &self.runtime,
            &self.paths.shared_cache_dir,
            None,
            &account.user_id,
            account.avatar_tag.as_deref(),
            &self.egui_ctx,
        ));
        self.screen = Screen::Connected(ConnectedView {
            account,
            playing: None,
        });
    }

    /// Switches this window to the saved account `id`.
    fn switch_account(&mut self, id: &str) {
        let already = self.config.active() == Some(id);
        let Some(to) = self
            .config
            .accounts
            .iter()
            .find(|account| account.id == id)
            .cloned()
        else {
            return;
        };
        if already {
            return;
        }
        // The splash comes back, showing the account being left — its
        // picture, taken from the bar before it goes — and turns over to
        // the new one.
        let from_name = self
            .config
            .active_account()
            .map_or_default(|account| account.user_name.clone());
        let from_avatar = self.shell.take_avatar();
        self.leave_session();
        self.config.set_active(id);
        self.persist
            .save_config(&self.config, &self.paths.config_file);
        // An empty wall: the new account's posters — perhaps from another
        // server — are fetched once it is signed in (`welcome`), and come
        // on after the badge has turned over.
        self.splash = Splash::switching(
            from_avatar,
            &from_name,
            &to.user_name,
            Posters::default(),
            &self.egui_ctx,
        );
        let avatar = Avatar::load(
            &self.runtime,
            &self.paths.shared_cache_dir,
            None,
            &to.user_id,
            to.avatar_tag.as_deref(),
            &self.egui_ctx,
        );
        self.splash.greet(greeting(&to.user_name, false), avatar);
        self.restore_active();
    }

    /// Signs in to another account, keeping this one: the setup, whose Back
    /// returns here.
    /// The session stays as it is until the new account has signed in
    /// (`on_connected`), so Back from the setup goes straight back to it,
    /// not through a shell emptied and loaded again.
    fn add_account(&mut self, server: Option<String>) {
        let (setup, command) = match server {
            Some(address) => Setup::adding_to(address),
            None => (Setup::adding(), None),
        };
        match std::mem::replace(&mut self.screen, Screen::Setup(Box::new(setup))) {
            // Its restore still trying would sign it back in mid-setup:
            // Back restores it again instead.
            Screen::Connected(_) if self.offline.is_some() => self.leave_session(),
            Screen::Connected(mut view) => {
                if view.playing.take().is_some() {
                    crate::player::stop();
                }
                self.parked = Some(view);
            }
            // Not signed in: nothing to come back to.
            _ => self.leave_session(),
        }
        if let Some(command) = command {
            self.run_setup(command);
        }
    }

    /// Opens another Koi window, signed in as the next saved account.
    fn new_window(&mut self) {
        let next = crate::config::next_window(self.paths.window);
        let active = self.config.active();
        let account = self
            .config
            .accounts
            .iter()
            .find(|account| Some(account.id.as_str()) != active)
            .map(|account| account.id.clone());
        crate::external::open_window(&self.runtime, next, account);
    }

    #[allow(clippy::too_many_lines, reason = "one arm for each kind of event")]
    fn handle_event(&mut self, event: AppEvent) {
        match event {
            AppEvent::Connected {
                server_url,
                server_name,
                user_id,
                user_name,
                avatar_tag,
                token,
            } => self.on_connected(
                server_url,
                server_name,
                user_id,
                user_name,
                avatar_tag,
                &token,
            ),
            AppEvent::Setup(event) => {
                if let Screen::Setup(setup) = &mut self.screen {
                    setup.on_event(event);
                }
            }
            AppEvent::Offline { account_id } => self.on_offline(&account_id),
            AppEvent::RestoreFailed => {
                self.stop_restore();
                let (server, username) = self.config.active_account().map_or_default(|account| {
                    (account.server_url.clone(), account.user_name.clone())
                });
                self.setup_again(server, username);
            }
            AppEvent::HomeData(data) => self.on_home_data(data),
            AppEvent::Item { id, item } => self.on_item(id, item),
            AppEvent::Series { id, series } => {
                self.series.insert(id, series.map(|s| *s));
            }
            AppEvent::Segments { id, segments } => {
                self.segments.insert(id, Some(segments));
            }
            AppEvent::Similar { id, picks } => {
                // Their pictures: the first's backdrop, the rest's posters.
                if let Some(client) = &self.client {
                    for (n, pick) in picks.iter().enumerate() {
                        let (key, tag) = if n == 0 {
                            (
                                crate::home::zoom::backdrop_key(&pick.item_id),
                                pick.backdrop_tag.clone(),
                            )
                        } else {
                            (
                                crate::home::poster_key(&pick.art_id),
                                pick.image_tag.clone(),
                            )
                        };
                        if tag.is_some() {
                            self.images
                                .prefetch(&self.egui_ctx, &self.runtime, client, key, tag);
                        }
                    }
                }
                self.similar.insert(id, Some(picks));
            }
            AppEvent::Search {
                scope,
                attempt,
                hits,
            } => {
                self.prefetch_posters(hits.iter().map(|hit| (&hit.id, &hit.image_tag)));
                self.shell.search_answer(scope, attempt, hits);
            }
            AppEvent::SearchOptions { filter, options } => {
                self.shell.search_options(filter, options);
            }
            AppEvent::Server(event) => self.on_server_event(event),
            AppEvent::LibraryPage {
                id,
                attempt,
                start,
                page,
            } => self.on_library_page(&id, attempt, start, page),
            AppEvent::LibraryOptions { id, options } => {
                if let Some(state) = self.library_pages.get_mut(&id) {
                    state.options = Some(options);
                }
            }
            AppEvent::Storage(usage) => self.storage = usage,
            AppEvent::Enhanced { account, .. }
            | AppEvent::Ratings { account, .. }
            | AppEvent::ServerVersion { account, .. }
                if self.config.active() != Some(account.as_str()) =>
            {
                tracing::debug!("an answer for an account no longer active; dropped");
            }
            AppEvent::Enhanced { enhanced, .. } => {
                tracing::info!(?enhanced, "koi enhanced: asked");
                self.enhanced = enhanced;
                // Home may have come first.
                self.ask_ratings(&home_rated_ids(&self.home));
            }
            AppEvent::Ratings { found, failed, .. } => {
                tracing::debug!(
                    items = found.len(),
                    failed = failed.len(),
                    "ratings: from the server"
                );
                self.ratings.add(found);
                // Asked for again where they show next.
                self.ratings.forget_asked(&failed);
            }
            AppEvent::ServerVersion { version, .. } => {
                tracing::info!(?version, "server: jellyfin version");
                self.server_version = version.map_or(
                    crate::shell::settings::Jellyfin::Unknown,
                    crate::shell::settings::Jellyfin::Said,
                );
            }
            AppEvent::MarkFailed { id, mark, on } => self.on_mark_failed(&id, mark, on),
            AppEvent::Profile(done) => self.on_profile(done),
            AppEvent::Accounts(accounts) => self.config.accounts = accounts,
            AppEvent::Groups(groups) => self.groups = groups,
            AppEvent::Sessions(sessions) => self.on_sessions(&sessions),
            AppEvent::Transcoded {
                item_id,
                serial,
                transcode,
                pick,
                target,
                start,
            } => {
                // An answer to an older asking: the quality changed again
                // while the server was still starting it. Its encoding is
                // stopped, nothing is loaded.
                if serial == self.transcode_serial {
                    self.on_transcoded(&item_id, transcode, (pick, target, start));
                } else if let Some(stale) = transcode {
                    self.stop_encoding_of(Some(stream::ActiveTranscode {
                        item_id,
                        play_session_id: stale.play_session_id,
                        target,
                    }));
                }
            }
            AppEvent::Speed(speed) => self.on_speed(speed),
            AppEvent::People(users) => {
                self.people = users
                    .into_iter()
                    .filter_map(|user| Some((user.name?, (user.id?, user.primary_image_tag))))
                    .collect();
            }
        }
    }

    /// Handles what background tasks delivered since the last frame, and
    /// the Home reload the server's changes asked for.
    fn drain_events(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.events_rx.try_recv() {
            self.handle_event(event);
        }
        self.send_watched_asks();
        self.refresh_home_when_due(ctx);
    }

    /// What the live connection brought. Changes reload
    /// Home a moment later, folded together; so does coming back after a
    /// drop, when changes may have been missed.
    fn on_server_event(&mut self, event: crate::server_events::Event) {
        use crate::server_events::Event;
        /// How long changes are gathered before Home is reloaded.
        const GATHER: std::time::Duration = std::time::Duration::from_secs(2);
        match event {
            Event::UserDataChanged(items) => {
                tracing::info!(?items, "server: watched state changed");
                // Every card of those items shows it now.
                for (id, played) in &items {
                    crate::watched::set(&self.egui_ctx, id, *played);
                }
                self.refresh_home_at
                    .get_or_insert_with(|| std::time::Instant::now() + GATHER);
            }
            Event::LibraryChanged => {
                tracing::info!("server: library changed");
                // The collection pages load again when next opened.
                self.library_pages.clear();
                self.refresh_home_at
                    .get_or_insert_with(|| std::time::Instant::now() + GATHER);
            }
            Event::Connected => {
                // Changes may have been missed while it was down.
                crate::watched::forget_all(&self.egui_ctx);
                if self.home_loaded_once() {
                    self.refresh_home_at
                        .get_or_insert_with(|| std::time::Instant::now() + GATHER);
                }
                if std::mem::take(&mut self.server_lost) {
                    self.group_step(crate::together::machine::Input::Reconnected);
                }
            }
            Event::Disconnected => self.server_lost = true,
            event
            @ (Event::SyncPlayCommand(_) | Event::SyncPlayUpdate(_) | Event::Clock { .. }) => {
                self.group_event(event);
            }
            Event::ServerGoingAway => {
                tracing::info!("server: restarting or shutting down; will reconnect");
            }
            Event::Remote(command) => self.on_remote(command),
            Event::Message {
                header,
                text,
                timeout_ms,
            } => {
                tracing::info!("server: a message to show");
                // Shown as a notice at the top, long enough to read it —
                // 5 to 20 s by its length, or as long as the sender said
                // if that is longer (still at most 20 s).
                let title = if header.is_empty() {
                    "Message from the server".to_owned()
                } else {
                    header
                };
                let reading = crate::notice::reading_time(&format!("{title} {text}"));
                let asked = std::time::Duration::from_millis(timeout_ms.unwrap_or(0));
                let until = std::time::Instant::now()
                    + reading.max(asked).min(std::time::Duration::from_secs(20));
                self.message = Some(Message {
                    icon: crate::widgets::icon::lucide::MESSAGE_SQUARE,
                    title,
                    text,
                    until,
                });
            }
        }
    }

    /// Whether Home's rows have arrived at least once this session.
    fn home_loaded_once(&self) -> bool {
        !self.home_loading && !self.home.views.is_empty()
    }

    /// Reloads Home once a change the server reported is due (see
    /// [`Self::on_server_event`]); otherwise wakes the UI when it will be.
    fn refresh_home_when_due(&mut self, ctx: &egui::Context) {
        let Some(at) = self.refresh_home_at else {
            return;
        };
        let now = std::time::Instant::now();
        if now < at {
            ctx.request_repaint_after(at - now);
            return;
        }
        if self.home_loading {
            return; // the load in flight brings the change
        }
        self.refresh_home_at = None;
        if let (Some(client), Some(account)) = (&self.client, self.config.active_account()) {
            tracing::info!("server: something changed; reloading Home");
            self.home_loading = true;
            self.spawn(tasks::load_home(client.clone(), account.user_id.clone()));
        }
    }

    /// Store the freshly-loaded home rows and kick off art prefetch for them.
    fn on_home_data(&mut self, data: HomeData) {
        self.home_loading = false;
        #[cfg(debug_assertions)]
        {
            // Only the first time: Home is reloaded when the server reports
            // changes.
            let first = !self.home_arrived;
            self.home_arrived = true;
            // `KOI_DEV_PLAY=<item id>`: play that item once Home is here
            // — for reaching one item on the real server from a scenario.
            if let Ok(id) = std::env::var("KOI_DEV_PLAY")
                && !id.is_empty()
                && first
            {
                self.play(id, "Dev play".to_owned());
            }
        }
        tracing::info!(latest_count = data.latest.len(), "home data loaded");
        if let Some(client) = &self.client {
            prefetch_home(&self.images, &self.egui_ctx, &self.runtime, client, &data);
            // And keep a few posters for the next start's splash.
            crate::splash::posters::save(&self.runtime, client, &data, &self.paths.cache_dir);
        }
        // This account's choices: each has libraries of its own.
        let libraries = self.config.account_prefs().libraries.clone();
        self.shell.set_hidden(libraries.hidden);
        self.shell.set_order(libraries.order);
        self.shell.set_libraries(data.views.clone());
        self.prefetch_posters(
            data.views
                .iter()
                .map(|library| (&library.id, &library.image_tag)),
        );
        self.ask_ratings(&home_rated_ids(&data));
        self.home = data;
    }

    /// Asks Koi Enhanced for the ratings of `ids` it hasn't been asked
    /// about, when this server has the feature.
    fn ask_ratings(&mut self, ids: &[String]) {
        if !self.enhanced.is_on(crate::ratings::FEATURE) {
            return;
        }
        let Some(client) = &self.client else {
            return;
        };
        let ask = self.ratings.unasked(ids.iter().map(String::as_str));
        if !ask.is_empty() {
            let account = self.config.active().unwrap_or_default().to_owned();
            let task = tasks::load_ratings(client.clone(), account, ask);
            self.spawn(task);
        }
    }

    fn on_connected(
        &mut self,
        server_url: String,
        server_name: Option<String>,
        user_id: String,
        user_name: String,
        avatar_tag: Option<String>,
        token: &AccessToken,
    ) {
        self.stop_quick_connect();
        self.stop_restore();
        // Signed in from the setup screen, not a session restored at start:
        // the splash comes back over the setup's wall.
        let from_setup = matches!(self.screen, Screen::Setup(_));
        // Signed in to an added account: the one set aside goes now.
        if self.parked.take().is_some() {
            self.leave_session();
        }
        // Upsert the account (made active), then persist metadata + token under it.
        // Best-effort, and off this thread (`persist`): a persistence failure is
        // logged but mustn't drop the session, and neither the disk nor the OS
        // credential store gets to hold up a frame.
        let id =
            self.config
                .upsert_account(server_url, user_id, user_name, server_name, avatar_tag);
        self.persist
            .save_config(&self.config, &self.paths.config_file);
        self.persist.store_token(&id, token);
        if let Some(account) = self.config.active_account() {
            self.persist.account(
                &self.paths.accounts_file,
                crate::accounts::Change::Upsert(account.clone()),
            );
        }
        if let Some(account) = self.config.active_account().cloned() {
            let (user_id, name, avatar_tag) = (
                account.user_id.clone(),
                account.user_name.clone(),
                account.avatar_tag.clone(),
            );
            self.enter_account(account, token.clone());
            self.welcome(from_setup, &user_id, &name, avatar_tag.as_deref());
        }
    }

    /// The splash after signing in. From the setup screen it
    /// comes back — over the setup's wall, filling with the user's posters
    /// from the server — and opens onto the library once that has loaded and
    /// the wall is full. A session restored at start has it up already (and
    /// so does F4 in a dev build). Each time it greets the user, with their
    /// avatar in its badge.
    fn welcome(&mut self, from_setup: bool, user_id: &str, name: &str, avatar_tag: Option<&str>) {
        let Some(client) = &self.client else {
            return;
        };
        let runtime = &self.runtime;
        let posters = || Posters::fetch(runtime, client, user_id, &self.egui_ctx);
        if from_setup {
            self.splash = Splash::after_sign_in(posters(), &self.egui_ctx);
        } else if self.splash.wants_posters() {
            // The cache had none (the first start since signing in): fetch
            // them for this splash, as after signing in.
            self.splash.fill_with(posters());
        }
        if self.splash.done() {
            return;
        }
        // Greeted from the cache already, its avatar showing: nothing to
        // change — restarting it would make it blink.
        if !from_setup && self.splash.greeted() && self.splash.avatar_shown() {
            return;
        }
        let avatar = Avatar::load(
            runtime,
            &self.paths.shared_cache_dir,
            Some(client),
            user_id,
            avatar_tag,
            &self.egui_ctx,
        );
        self.splash.greet(greeting(name, from_setup), avatar);
    }

    /// Build the authenticated client for `account`, show the card screen,
    /// and kick off its home load.
    fn enter_account(&mut self, account: Account, token: AccessToken) {
        self.home = HomeData::default();
        self.home_loading = false;
        match api::Client::new(&account.server_url, self.base_auth().with_token(token)) {
            Ok(client) => {
                // The account menu's picture: the splash's cached avatar,
                // or fetched.
                self.shell.set_prefs(self.config.prefs());
                // Which account this window is, when there are several.
                self.egui_ctx
                    .send_viewport_cmd(egui::ViewportCommand::Title(window_title(
                        &account.user_name,
                        self.paths.window,
                    )));
                self.shell.set_avatar(Avatar::load(
                    &self.runtime,
                    &self.paths.shared_cache_dir,
                    Some(&client),
                    &account.user_id,
                    account.avatar_tag.as_deref(),
                    &self.egui_ctx,
                ));
                self.client = Some(client.clone());
                self.server_events = Some(crate::server_events::ServerEvents::start(
                    &self.runtime,
                    client.clone(),
                    crate::session::Sink {
                        events: self.events_tx.clone(),
                        ctx: self.egui_ctx.clone(),
                    },
                ));
                self.home_loading = true;
                self.spawn(tasks::load_enhanced(client.clone(), account.id.clone()));
                self.spawn(tasks::load_server_version(
                    client.clone(),
                    account.id.clone(),
                ));
                self.spawn(tasks::load_home(client, account.user_id.clone()));
            }
            Err(error) => {
                tracing::error!(%error, "couldn't build the authenticated client");
                self.client = None;
                self.server_events = None;
            }
        }
        self.screen = Screen::Connected(ConnectedView {
            account,
            playing: None,
        });
    }

    /// What the app can say about itself this frame, for a scenario's
    /// `wait_for` steps (`dev_scenario`). A handful of flags it already has.
    #[cfg(debug_assertions)]
    fn world(&self) -> crate::dev_scenario::World {
        let connected = matches!(self.screen, Screen::Connected(_));
        let player_open = matches!(&self.screen, Screen::Connected(view) if view.playing.is_some());
        crate::dev_scenario::World {
            screen: match &self.screen {
                Screen::Setup(_) => "the setup screen (is there a saved session to restore?)",
                Screen::Connecting => "the connecting spinner",
                Screen::Connected(_) if player_open => "the fullscreen player",
                Screen::Connected(_) => "Home",
            },
            home_loaded: connected && self.home_arrived,
            card_open: crate::home::zoom::is_open(&self.egui_ctx),
            card_closed: !crate::home::zoom::showing(&self.egui_ctx),
            player_open,
            picture_on_screen: crate::player::video_ready(),
            images_loading: self.images.loading(),
        }
    }

    /// The dialog asking whether to sign out (or switch server or user);
    /// signs out only on its yes. Drawn every frame while there is a
    /// question, so it fades out after an answer as it faded in.
    /// The app's own questions on the signed-in pages: signing out or
    /// switching, and an update — never over a film.
    fn dialogs(&mut self, ui: &egui::Ui) {
        let Screen::Connected(view) = &self.screen else {
            return;
        };
        let playing = view.playing.is_some();
        self.ask_leave(ui);
        if !playing {
            self.welcome_tour(ui.ctx());
            self.whats_new(ui.ctx());
            self.updater.show(ui);
        }
    }

    /// What's new: opened once for each set of notes, after
    /// the welcome tour and the setup have been seen — someone new has just
    /// had the tour, so it is marked seen with them.
    fn whats_new(&mut self, ctx: &egui::Context) {
        #[cfg(debug_assertions)]
        let testing = self.scenario.is_some();
        #[cfg(not(debug_assertions))]
        let testing = false;
        let latest = crate::whats_new::releases::latest().map(|release| release.id);
        if let Some(id) = latest
            && id != self.config.seen.whats_new
            && self.config.seen.welcome
            && self.config.seen.setup
            && !testing
            && !self.whats_new.is_open()
            && !self.welcome.is_open()
            && !self.first_setup.is_open()
            && !self.asking
            && !self.home_loading
            && self.splash.done()
        {
            self.whats_new.open();
        }
        if self.whats_new.show(ctx)
            && let Some(id) = latest
            && id != self.config.seen.whats_new
        {
            id.clone_into(&mut self.config.seen.whats_new);
            self.persist
                .save_config(&self.config, &self.paths.config_file);
        }
    }

    /// The welcome tour: opened the first time someone is
    /// signed in, once the splash has gone — never for a scenario run, whose
    /// screenshots it would cover — and what is chosen in it.
    fn welcome_tour(&mut self, ctx: &egui::Context) {
        #[cfg(debug_assertions)]
        let testing = self.scenario.is_some();
        #[cfg(not(debug_assertions))]
        let testing = false;
        if !self.config.seen.welcome
            && !testing
            && !self.welcome.is_open()
            && !self.first_setup.is_open()
            && !self.asking
            && !self.home_loading
            && self.splash.done()
        {
            self.welcome.open();
        }
        // Home's steps point at Home: take the user there, at its top, and
        // close a detail card left open.
        if self.welcome.wants_home() {
            self.shell.go_home();
            if self.welcome.take_started() {
                crate::home::scroll_to_top(ctx);
            }
            if crate::home::zoom::showing(ctx) {
                crate::home::zoom::close(ctx);
            }
        }
        let film = tour_film(&self.home).cloned();
        let card = self.config.browsing.item_view == crate::config::ItemView::Card;
        for outcome in self.welcome.show(ctx, film.as_ref(), card) {
            match outcome {
                // Opened as the user's setting opens things: the detail
                // card (from the middle of the window), or the page.
                crate::welcome::Outcome::OpenFilm => {
                    if let Some(film) = &film {
                        if card {
                            let origin = egui::Rect::from_center_size(
                                ctx.content_rect().center(),
                                egui::vec2(160.0, 240.0),
                            );
                            self.pending_card =
                                Some((film.item_id.clone(), film.title.clone(), origin));
                        } else {
                            self.shell.open(shell::Route::Item {
                                id: film.item_id.clone(),
                                title: film.title.clone(),
                            });
                        }
                    }
                }
                crate::welcome::Outcome::LeaveFilm => {
                    if card {
                        crate::home::zoom::close(ctx);
                    } else {
                        let _ = self.shell.back();
                    }
                }
                crate::welcome::Outcome::OpenDemo => self.demo.open(ctx),
                crate::welcome::Outcome::CloseDemo => self.demo.close(ctx),
                crate::welcome::Outcome::Done => {
                    // The setup comes after the tour, every time.
                    if !testing {
                        self.first_setup.open();
                    }
                    self.config.seen.welcome = true;
                    // The tour is newer than any notes: someone new needs
                    // no What's new.
                    if let Some(release) = crate::whats_new::releases::latest() {
                        release.id.clone_into(&mut self.config.seen.whats_new);
                    }
                    self.persist
                        .save_config(&self.config, &self.paths.config_file);
                }
            }
        }
    }

    /// What the first-run setup chose.
    fn setup_outcomes(&mut self, outcomes: Vec<crate::first_setup::Outcome>) {
        for outcome in outcomes {
            match outcome {
                crate::first_setup::Outcome::Prefs(prefs) => self.apply_prefs(prefs),
                crate::first_setup::Outcome::Done => {
                    self.config.seen.setup = true;
                    self.persist
                        .save_config(&self.config, &self.paths.config_file);
                }
            }
        }
    }

    /// Keeps the settings, changed in Settings or in the welcome tour, and
    /// applies what has to change at once: the update channel, the motion
    /// policy, Discord presence.
    fn apply_prefs(&mut self, prefs: Prefs) {
        let before = self.config.prefs();
        if prefs.updates != before.updates {
            self.updater.check(&self.egui_ctx, prefs.updates);
        }
        if prefs.motion != before.motion {
            crate::ui::motion::update_settings(&self.egui_ctx, |settings| {
                settings.setting = prefs.motion;
            });
        }
        if prefs.subtitle_size != before.subtitle_size {
            crate::player::set_sub_scale(prefs.subtitle_size.scale());
        }
        if prefs.subtitle_look != before.subtitle_look {
            crate::player::set_sub_style(prefs.subtitle_look.player());
        }
        crate::tracks::set_preference(&self.egui_ctx, prefs.subtitle_preference());
        crate::tracks::set_audio_language(&self.egui_ctx, prefs.audio_language);
        if prefs.audio_setup() != before.audio_setup() {
            crate::player::set_audio(prefs.audio_setup());
        }
        if prefs.audio_device != before.audio_device {
            crate::player::set_audio_device(prefs.audio_device);
            crate::spatial::follow(prefs.audio_device);
        }
        if prefs.max_volume < before.max_volume {
            // A boost past the new limit comes down to it.
            if let Some((now, _)) = crate::player::playback()
                && now.volume > f64::from(prefs.max_volume)
            {
                crate::player::set_volume(f64::from(prefs.max_volume));
            }
        }
        crate::keys::install(&self.egui_ctx, prefs.keys);
        if prefs.quality != before.quality {
            // As the player's quality panel does: kept, and what plays
            // now plays on at it.
            self.set_quality(prefs.quality);
        }
        self.config.set_prefs(prefs);
        if prefs.discord.on != before.discord.on {
            self.restart_presence();
        }
        self.shell.set_prefs(prefs);
        self.persist
            .save_config(&self.config, &self.paths.config_file);
    }

    /// Discord presence switched on or off in the settings: a new
    /// connection, or none. Dropping the old handle ends its task and
    /// closes its connection, which clears the status in Discord.
    fn restart_presence(&mut self) {
        #[cfg(debug_assertions)]
        let testing = self.scenario.is_some();
        #[cfg(not(debug_assertions))]
        let testing = false;
        self.presence.set(None);
        self.presence = start_presence(&self.config, &self.paths, &self.runtime, testing);
    }

    /// Reads the shared list of accounts again: another window may have
    /// added or signed out an account.
    fn refresh_accounts(&self) {
        let path = self.paths.accounts_file.clone();
        let (tx, ctx) = (self.events_tx.clone(), self.egui_ctx.clone());
        self.runtime.spawn(async move {
            if let Some(event) = tasks::reload_accounts(path).await {
                let _ = tx.send(event);
                ctx.request_repaint();
            }
        });
    }

    /// Switches to, signs out or adds an account, as the account menu or
    /// Settings → Servers asked.
    fn account_ask(&mut self, ask: shell::account::Ask) {
        use shell::account::Ask;
        match ask {
            Ask::Switch(id) => self.switch_account(&id),
            Ask::Add => self.add_account(None),
            Ask::AddTo(server) => self.add_account(Some(server)),
            // Asked first, in a dialog (`ask_leave`).
            Ask::SignOut(id) => {
                self.leaving = Some(Leave { account: Some(id) });
                self.asking = true;
            }
        }
    }

    /// The saved accounts as the account menu and Settings → Servers show
    /// them: the one in this window first, then the most recently used.
    fn saved_accounts(&self) -> Vec<shell::account::Saved> {
        let active = self.config.active();
        let now = crate::config::now();
        let mut accounts: Vec<&crate::config::Account> = self.config.accounts.iter().collect();
        accounts.sort_by_key(|account| {
            (
                Some(account.id.as_str()) != active,
                std::cmp::Reverse(account.last_used.unwrap_or(0)),
            )
        });
        accounts
            .into_iter()
            .map(|account| {
                let current = Some(account.id.as_str()) == active;
                shell::account::Saved {
                    id: account.id.clone(),
                    user: account.user_name.clone(),
                    server: account.server_url.clone(),
                    server_name: account
                        .server_name
                        .clone()
                        .unwrap_or_else(|| crate::tasks::host_of(&account.server_url)),
                    used: if current {
                        "In this window".to_owned()
                    } else {
                        shell::account::last_used(now, account.last_used)
                    },
                    current,
                    // This window's own account: the toolbar's picture.
                    // The shared loader reads only the cache, and gives up
                    // when it reads before the toolbar's fetch has saved
                    // a new picture there (one changed on the web page).
                    picture: if current {
                        self.shell
                            .picture()
                            .or_else(|| self.account_pictures.get(&account.id))
                    } else {
                        self.account_pictures.get(&account.id)
                    },
                }
            })
            .collect()
    }

    /// Signs out an account this window isn't on: its token and its place
    /// in the shared list go, and its session on the server ends.
    fn sign_out_other(&mut self, id: &str) {
        let Some(account) = self.config.accounts.iter().find(|a| a.id == id).cloned() else {
            return;
        };
        drop(self.runtime.spawn(tasks::end_session(
            account.server_url,
            account.id.clone(),
            self.base_auth(),
        )));
        self.persist.delete_token(id);
        self.persist.account(
            &self.paths.accounts_file,
            crate::accounts::Change::Remove(id.to_owned()),
        );
        self.config.remove_account(id);
    }

    /// Asks before signing an account out — the one in this window, or
    /// another from its server's page — and signs it out on Sign out.
    fn ask_leave(&mut self, ui: &egui::Ui) {
        let Some(leave) = self.leaving.clone() else {
            return;
        };
        let active = self.config.active().map(str::to_owned);
        let id = leave.account.or(active.clone());
        let account = self
            .config
            .accounts
            .iter()
            .find(|account| Some(&account.id) == id.as_ref());
        let who = account.map_or_else(
            || "this account".to_owned(),
            |account| {
                let server = account
                    .server_name
                    .clone()
                    .unwrap_or_else(|| crate::tasks::host_of(&account.server_url));
                format!("{} on {server}", account.user_name)
            },
        );
        let message = format!("Koi signs {who} out on this computer.");
        let buttons = [
            ("Cancel", ButtonKind::Plain),
            ("Sign out", ButtonKind::Tinted),
        ];
        let answer = Dialog::new("Sign out?")
            .message(&message)
            .buttons(&buttons)
            .show(ui, &mut self.asking);
        if answer.is_some() || !self.asking {
            self.asking = false;
            self.leaving = None;
        }
        if answer == Some(1) {
            match id {
                Some(id) if id.as_str() != active.as_deref().unwrap_or_default() => {
                    self.sign_out_other(&id);
                }
                _ => self.logout(),
            }
        }
    }
}

/// Signing an account out, once asked: `None` is the one in
/// this window; another is signed out without switching to it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Leave {
    account: Option<String>,
}

/// The items on Home whose ratings can show: each card's own, and the
/// series of an episode's card, which its detail card is about.
fn home_rated_ids(home: &HomeData) -> Vec<String> {
    home.featured
        .iter()
        .chain(&home.continue_watching)
        .chain(home.shelves.iter().flat_map(|shelf| &shelf.items))
        .flat_map(|card| [Some(&card.item_id), card.series_id.as_ref()])
        .flatten()
        .cloned()
        .collect()
}

/// The film the welcome tour opens: one part watched,
/// else the newest in a films library, else the hero's first that isn't a
/// series' episode.
fn tour_film(home: &HomeData) -> Option<&crate::media::MediaCard> {
    let film = |card: &&crate::media::MediaCard| card.series_id.is_none();
    home.continue_watching
        .iter()
        .find(film)
        .or_else(|| {
            home.shelves
                .iter()
                .filter(|shelf| shelf.library.kind == crate::shell::nav::Kind::Movies)
                .flat_map(|shelf| shelf.items.iter())
                .next()
        })
        .or_else(|| home.featured.iter().find(film))
}

/// Discord presence, if it is on and has an application.
/// Not for a scenario run: it would tell the user's friends they are
/// watching whatever the test opened. Not in a second window either: one
/// Discord status per computer, the main window's.
fn start_presence(
    config: &Config,
    paths: &AppPaths,
    runtime: &tokio::runtime::Handle,
    testing: bool,
) -> crate::discord::Presence {
    match config.discord.client_id() {
        Some(id) if !testing && paths.window.is_none() => {
            crate::discord::Presence::start(runtime, id)
        }
        _ => crate::discord::Presence::off(),
    }
}

/// The window's title: which account it is, and which window if it isn't
/// the first.
fn window_title(user_name: &str, window: Option<u32>) -> String {
    match window {
        Some(n) => format!("{} ({n}) — {user_name}", crate::config::APP_NAME),
        None => format!("{} — {user_name}", crate::config::APP_NAME),
    }
}

/// What the splash says to the user signing in: "Welcome, Alex" after
/// signing in, "Welcome back, Alex" when a saved session is restored.
fn greeting(name: &str, just_signed_in: bool) -> String {
    match (name.is_empty(), just_signed_in) {
        (true, _) => "Welcome".to_owned(),
        (false, true) => format!("Welcome, {name}"),
        (false, false) => format!("Welcome back, {name}"),
    }
}

/// Kick off background art loads for the home screen just loaded.
fn prefetch_home(
    images: &ImageStore,
    ctx: &egui::Context,
    runtime: &tokio::runtime::Handle,
    client: &api::Client,
    data: &HomeData,
) {
    let wanted = crate::home::wanted(data);
    // A Continue watching card whose still fails shows its poster instead.
    let fallbacks = data
        .continue_watching
        .iter()
        .map(|card| crate::home::poster_key(&card.art_id));
    images.keep_home(wanted.iter().map(|(key, _)| key.clone()).chain(fallbacks));
    for (key, tag) in wanted {
        images.prefetch(ctx, runtime, client, key, tag);
    }
}

impl KoiApp {
    /// The splash covers everything else until the app has its first
    /// screen. It is told how many of its steps (`splash::STEPS`) are
    /// done: the app has started; a saved session is restored, or there
    /// is none to restore; and, when signed in, the home rows are loaded.
    /// In a dev build F4 shows it, to stay, and sends it away again.
    fn show_splash(&mut self, ctx: &egui::Context) {
        #[cfg(debug_assertions)]
        if ctx.input(|i| i.key_pressed(egui::Key::F4)) {
            let brought_back = self.splash.toggle();
            // Brought back while signed in, it is the splash as the user
            // sees it: their posters, the greeting, their avatar. (Not when
            // it is being sent away: that would restart its avatar.)
            if brought_back && let Some(account) = self.config.active_account().cloned() {
                self.welcome(
                    false,
                    &account.user_id,
                    &account.user_name,
                    account.avatar_tag.as_deref(),
                );
            }
        }
        if !self.splash.done() {
            let signed_in = !matches!(self.screen, Screen::Connecting);
            let loaded = signed_in && !self.home_loading;
            self.splash
                .show(ctx, 1 + u8::from(signed_in) + u8::from(loaded));
        }
    }
}

impl KoiApp {
    /// The signed-in pages, in the shell: Home; an item's detail page; a
    /// library's page of posters.
    #[allow(clippy::too_many_lines, reason = "one frame's pages and their answers")]
    fn signed_in_screen(&mut self, ui: &mut egui::Ui, user_name: &str) -> UiAction {
        let mut action = UiAction::None;
        let mut from_home = None;
        let mut library_ask = None;
        let (home, images, details, series, library_pages) = (
            &self.home,
            &self.images,
            &self.details,
            &self.series,
            &mut self.library_pages,
        );
        let zoom = self.config.browsing.item_view == crate::config::ItemView::Card;
        let offline = self.offline.as_deref();
        self.shell.set_quiet(self.asking || self.welcome.is_open());

        let asked = self
            .shell
            .show(ui, user_name, images, |ui, page| match page {
                shell::Page::Home => match offline {
                    Some(server) => shell::placeholder(
                        ui,
                        crate::widgets::icon::lucide::WIFI_OFF,
                        &format!("Can't reach {server}"),
                        "You're still signed in. Koi keeps trying, and your library comes back as soon as the server does.",
                    ),
                    None => from_home = crate::home::show(ui, home, images, zoom),
                },
                shell::Page::Library(library) => {
                    let state = library_pages.entry(library.id.clone()).or_default();
                    let shown = crate::library::show(ui, library, state, images, zoom);
                    from_home = shown.action.or(from_home.take());
                    library_ask = shown.ask.map(|ask| (library.id.clone(), ask));
                }
                shell::Page::Item { id, title } => {
                    match detail::show(ui, title, details.get(id), images) {
                        Some(detail::Action::Play { id, title }) => {
                            action = UiAction::Play(id, title);
                        }
                        Some(detail::Action::Trailer(url)) => action = UiAction::OpenLink(url),
                        None => {}
                    }
                }
                // The shell draws the search and settings pages itself.
                shell::Page::Search | shell::Page::Settings(_) => {}
            });
        // The detail card, over whatever page it was opened on.
        let overlay = crate::home::zoom_overlay(&self.egui_ctx, images, details, series);
        let from_home = overlay.or(from_home);
        // The card in the back history: opened and closed here are steps;
        // Back and Forward open and close it. Nothing is decided while a
        // card asked for is still loading.
        let seen = if self.pending_card.is_some() {
            crate::home::zoom::Seen::Changing
        } else {
            crate::home::zoom::seen(&self.egui_ctx)
        };
        self.shell.card_seen(seen);
        match self.shell.take_card_change() {
            // From the middle of the window, as a search result's card.
            Some(shell::CardChange::Open(card)) => {
                let middle = egui::Rect::from_center_size(
                    self.egui_ctx.content_rect().center(),
                    egui::vec2(160.0, 240.0),
                );
                self.pending_card = Some((card.id, card.title, middle));
            }
            Some(shell::CardChange::Close) => crate::home::zoom::close(&self.egui_ctx),
            None => {}
        }
        if let Some((id, ask)) = library_ask {
            self.library_ask(&id, ask);
        }
        match from_home {
            Some(crate::home::Action::Open { id, title }) => {
                self.shell.open(shell::Route::Item { id, title });
            }
            Some(crate::home::Action::Play { id, title }) => action = UiAction::Play(id, title),
            Some(crate::home::Action::PlayHere { id, title }) => {
                action = UiAction::PlayHere(id, title);
            }
            Some(crate::home::Action::Library(id)) => self.shell.go_to_library(&id),
            Some(crate::home::Action::Fetch(wanted)) => {
                if let Some(client) = &self.client {
                    for (key, tag) in wanted {
                        self.images
                            .prefetch(&self.egui_ctx, &self.runtime, client, key, tag);
                    }
                }
            }
            None => {}
        }
        if let Some(shell::Action::OpenCard { id, title }) = &asked {
            // From where the result was (the middle of the window, opened
            // from the keyboard), once the item is here.
            let origin = crate::shell::results::take_origin(&self.egui_ctx).unwrap_or_else(|| {
                egui::Rect::from_center_size(
                    self.egui_ctx.content_rect().center(),
                    egui::vec2(160.0, 240.0),
                )
            });
            self.pending_card = Some((id.clone(), title.clone(), origin));
        }
        self.open_pending_card();
        self.load_item_showing();
        match asked {
            Some(shell::Action::OpenCard { .. }) | None => action,
            Some(shell::Action::Leave(leave)) => UiAction::Leave(leave),
            Some(shell::Action::Account(ask)) => UiAction::Account(ask),
            Some(shell::Action::RefreshAccounts) => {
                self.refresh_accounts();
                UiAction::None
            }
            Some(shell::Action::Posters(on)) => {
                self.config
                    .set_account_prefs(|prefs| prefs.discord.posters = on);
                self.persist
                    .save_config(&self.config, &self.paths.config_file);
                UiAction::None
            }
            Some(shell::Action::Group(ask)) => UiAction::Group(ask),
            Some(shell::Action::NewWindow) => UiAction::NewWindow,
            Some(shell::Action::Search(request)) => UiAction::Search(request),
            Some(shell::Action::Play { id, title }) => UiAction::Play(id, title),
            Some(shell::Action::Mark { id, mark, on }) => UiAction::Mark { id, mark, on },
            Some(shell::Action::Prefs(prefs)) => UiAction::Prefs(prefs),
            Some(shell::Action::Storage(ask)) => {
                self.storage_ask(ask);
                UiAction::None
            }
            Some(shell::Action::Profile(ask)) => {
                self.profile_ask(ask);
                UiAction::None
            }
            // Kept for the account signed in: each has its own libraries.
            Some(shell::Action::NavOrder(order)) => {
                self.config
                    .set_account_prefs(|prefs| prefs.libraries.order = order);
                self.persist
                    .save_config(&self.config, &self.paths.config_file);
                UiAction::None
            }
            Some(shell::Action::HiddenLibraries(hidden)) => {
                self.config
                    .set_account_prefs(|prefs| prefs.libraries.hidden = hidden);
                self.persist
                    .save_config(&self.config, &self.paths.config_file);
                UiAction::None
            }
            Some(shell::Action::Tour) => {
                self.welcome.open();
                UiAction::None
            }
            Some(shell::Action::WhatsNew) => {
                self.whats_new.open();
                UiAction::None
            }
            Some(shell::Action::Setup) => {
                self.first_setup.open();
                UiAction::None
            }
            Some(shell::Action::Reset) => {
                // Done once the window has closed (`reset.rs`).
                let accounts = self.config.accounts.iter().map(|a| a.id.clone()).collect();
                crate::reset::ask(accounts);
                self.egui_ctx
                    .send_viewport_cmd(egui::ViewportCommand::Close);
                UiAction::None
            }
            Some(shell::Action::CheckEnhanced) => {
                if let Some(client) = self.client.clone() {
                    // Asking again: the page says so until the answer.
                    self.enhanced.asking = true;
                    let account = self.config.active().unwrap_or_default().to_owned();
                    self.spawn(tasks::load_enhanced(client, account));
                }
                UiAction::None
            }
            Some(shell::Action::CheckUpdates) => {
                self.updater
                    .check_now(&self.egui_ctx, config::channel(self.config.updates.channel));
                self.update_notice = Some((self.egui_ctx.input(|i| i.time), None));
                UiAction::None
            }
            Some(shell::Action::InstallUpdate) => {
                self.updater.install(&self.egui_ctx);
                UiAction::None
            }
            Some(shell::Action::OpenLink(url)) => UiAction::OpenLink(url),
            Some(shell::Action::OpenLogs) => {
                crate::external::open_folder(&self.runtime, self.paths.log_dir.clone());
                UiAction::None
            }
            Some(shell::Action::SearchOptions(filter)) => UiAction::SearchOptions(filter),
        }
    }

    /// Fetches the posters the quick switcher shows, for these `(id, tag)`s:
    /// a search's results, and the libraries.
    fn prefetch_posters<'a>(
        &self,
        posters: impl Iterator<Item = (&'a String, &'a Option<String>)>,
    ) {
        let Some(client) = &self.client else {
            return;
        };
        for (id, tag) in posters {
            if tag.is_some() {
                self.images.prefetch(
                    &self.egui_ctx,
                    &self.runtime,
                    client,
                    shell::results::poster_key(id),
                    tag.clone(),
                );
            }
        }
    }

    /// Puts `mark` on the item `id`, or takes it off, on the server — off
    /// this thread, and without waiting: the search result shows it
    /// already. A failure is logged. A detail page fetched earlier is
    /// forgotten, so it is fetched afresh.
    fn mark(&mut self, id: String, mark: shell::Mark, on: bool) {
        let (Some(client), Some(account)) = (self.client.clone(), self.config.active_account())
        else {
            return;
        };
        let user_id = account.user_id.clone();
        if mark == shell::Mark::Watched {
            // On every card of it at once, before the server answers. Its
            // page stays as it is (forgetting it would blank the tracks
            // while it is fetched again). No message: the check on the
            // cards says it.
            crate::watched::set(&self.egui_ctx, &id, on);
        } else {
            self.details.remove(&id);
        }
        let (tx, ctx) = (self.events_tx.clone(), self.egui_ctx.clone());
        drop(self.runtime.spawn(async move {
            let done = match mark {
                shell::Mark::Watched => client.set_played(&user_id, &id, on).await,
                shell::Mark::Favourite => client.set_favorite(&user_id, &id, on).await,
            };
            match done {
                Err(error) => {
                    tracing::warn!(%error, ?mark, on, "couldn't change a mark on an item");
                    let _ = tx.send(AppEvent::MarkFailed { id, mark, on });
                }
                // Its page is fetched again, in place, for the play count
                // and the date the server has now.
                Ok(()) if mark == shell::Mark::Watched => {
                    let fresh = crate::tasks::load_item(client, user_id, id).await;
                    let _ = tx.send(fresh);
                }
                Ok(()) => {}
            }
            ctx.request_repaint();
        }));
    }

    /// Measures what Koi keeps on the disk, or clears one kind and measures
    /// again — on the blocking pool.
    fn storage_ask(&mut self, ask: crate::storage::Ask) {
        use crate::storage::{Ask, Kind, Usage};
        let dirs = crate::storage::Dirs::of(&self.paths);
        if let Ask::Open(kind) = ask {
            if let Some(folder) = dirs.folder(kind) {
                crate::external::open_folder(&self.runtime, folder);
            }
            return;
        }
        if self.storage == Usage::Measuring {
            return;
        }
        let (tx, ctx) = (self.events_tx.clone(), self.egui_ctx.clone());
        self.storage = Usage::Measuring;
        drop(self.runtime.spawn_blocking(move || {
            match ask {
                Ask::Clear(kind) => dirs.clear(kind),
                Ask::ClearAll => Kind::ALL
                    .into_iter()
                    .filter(|kind| kind.spare())
                    .for_each(|kind| dirs.clear(kind)),
                Ask::Measure | Ask::Open(_) => {}
            }
            let _ = tx.send(AppEvent::Storage(dirs.measure()));
            ctx.request_repaint();
        }));
    }

    /// Carries out what library `id`'s page asked for.
    fn library_ask(&mut self, id: &str, ask: crate::library::Ask) {
        use crate::library::Ask;
        let Some((client, user_id)) = self.signed_in() else {
            return;
        };
        let Some(state) = self.library_pages.get_mut(id) else {
            return;
        };
        if ask == Ask::Reset {
            state.reset();
        }
        let (attempt, start, refine) = (state.attempt, state.next_start(), state.refine.clone());
        if ask == Ask::Reset && state.options.is_none() {
            let task = tasks::load_library_options(client.clone(), user_id.clone(), id.to_owned());
            let (tx, ctx) = (self.events_tx.clone(), self.egui_ctx.clone());
            drop(self.runtime.spawn(async move {
                if let Some(event) = task.await {
                    let _ = tx.send(event);
                    ctx.request_repaint();
                }
            }));
        }
        self.spawn(tasks::load_library_page(
            client,
            user_id,
            id.to_owned(),
            attempt,
            start,
            refine,
        ));
    }

    /// A page of a library arrived: its posters are added, and fetched as
    /// they come into view.
    fn on_library_page(
        &mut self,
        id: &str,
        attempt: u32,
        start: usize,
        page: Option<api::LibraryPage>,
    ) {
        let Some(state) = self.library_pages.get_mut(id) else {
            return;
        };
        match page {
            Some(page) => {
                let cards = page
                    .items
                    .iter()
                    .map(crate::media::MediaCard::poster)
                    .collect();
                state.add(attempt, start, cards, page.total);
            }
            None if attempt == state.attempt => {
                state.loading = false;
                state.failed = true;
            }
            None => {}
        }
    }

    /// Sends what the cards' buttons asked for this frame (`watched`).
    fn send_watched_asks(&mut self) {
        for (id, on) in crate::watched::take_asked(&self.egui_ctx) {
            self.mark(id, shell::Mark::Watched, on);
        }
    }

    /// The server refused a mark: the card goes back to what it was, with a
    /// notice.
    fn on_mark_failed(&mut self, id: &str, mark: shell::Mark, on: bool) {
        let words = match (mark, on) {
            (shell::Mark::Watched, true) => "Couldn't mark it as watched",
            (shell::Mark::Watched, false) => "Couldn't mark it as unwatched",
            (shell::Mark::Favourite, true) => "Couldn't add it to your favourites",
            (shell::Mark::Favourite, false) => "Couldn't remove it from your favourites",
        };
        if mark == shell::Mark::Watched {
            crate::watched::revert(&self.egui_ctx, id, on);
        }
        self.tell(crate::widgets::icon::lucide::CIRCLE_ALERT, words, 5);
    }

    /// Shows `words` at the top for `seconds`, after `icon`: a check for
    /// what worked, a warning for what didn't, the thing's own symbol
    /// otherwise. One a time; a new one replaces it.
    pub(super) fn tell(&mut self, icon: char, words: impl Into<String>, seconds: u64) {
        self.message = Some(Message {
            icon,
            title: words.into(),
            text: String::new(),
            until: std::time::Instant::now() + std::time::Duration::from_secs(seconds),
        });
    }

    /// The dev menu (F1), and saving what it remembers.
    #[cfg(debug_assertions)]
    fn dev_tools(&mut self, ctx: &egui::Context) {
        if let Some((path, text)) = self.dev_menu.show(ctx, &self.images, &self.perf) {
            self.persist.write_file(&path, text);
        }
        self.perf.set_overlay_layout(self.dev_menu.readout());
    }

    /// The client and the signed-in user's id, if there is one.
    fn signed_in(&self) -> Option<(api::Client, String)> {
        let client = self.client.clone()?;
        let user = self.config.active_account()?.user_id.clone();
        Some((client, user))
    }

    /// Fetches the item whose page is showing, the first time it shows.
    fn load_item_showing(&mut self) {
        // The page's item — or the detail card's on Home, for its tracks
        // and quality.
        // While playing, the item playing: the player's chapters, tracks
        // and trickplay come from it.
        let playing = match &self.screen {
            Screen::Connected(view) => view.playing.as_ref().map(|p| p.item_id.clone()),
            _ => None,
        };
        let Some(id) = playing
            .or_else(|| self.shell.item_showing().map(str::to_owned))
            .or_else(|| crate::home::zoom::item(&self.egui_ctx))
        else {
            return;
        };
        if let Some(state) = self.details.get(&id) {
            // A series: its seasons and episodes too, once — and the episode
            // its card's Play starts, for that card's audio and subtitles.
            let is_series = matches!(state, detail::State::Ready(found) if found.about.series);
            if is_series && !self.series.contains_key(&id) {
                self.load_series(id);
            } else if is_series
                && let Some(episode) =
                    crate::home::zoom::next_episode_of(&self.egui_ctx, &self.series)
                && !self.details.contains_key(&episode)
            {
                self.load_item(episode);
            }
            return;
        }
        self.load_item(id);
    }

    /// Fetches item `id` for its page, card or player — or, in the dev
    /// preview, makes it up.
    fn load_item(&mut self, id: String) {
        // The dev preview's made-up items have a made-up full item too.
        #[cfg(debug_assertions)]
        if self.client.is_none()
            && id.starts_with("dev-")
            && let Some(item) = crate::home::preview::item(&id)
        {
            let found = detail::Detail::from_item(&item);
            self.details
                .insert(id, detail::State::Ready(Box::new(found)));
            return;
        }
        let (Some(client), Some(account)) = (&self.client, self.config.active_account()) else {
            return;
        };
        let task = tasks::load_item(client.clone(), account.user_id.clone(), id.clone());
        self.details.insert(id, detail::State::Loading);
        self.spawn(task);
    }

    /// A search result asked to open as a detail card: once its item is
    /// here, the card zooms open from the result; if it can't be had, its
    /// page opens instead (which says so).
    fn open_pending_card(&mut self) {
        let Some((id, title, origin)) = self.pending_card.clone() else {
            return;
        };
        match self.details.get(&id) {
            Some(detail::State::Ready(found)) => {
                let wanted = crate::home::open_card(&self.egui_ctx, &found.card, origin);
                if let Some(client) = &self.client {
                    for (key, tag) in wanted {
                        self.images
                            .prefetch(&self.egui_ctx, &self.runtime, client, key, tag);
                    }
                }
                self.pending_card = None;
            }
            Some(detail::State::Failed) => {
                self.shell.open(shell::Route::Item { id, title });
                self.pending_card = None;
            }
            Some(detail::State::Loading) => {}
            None => {
                let (Some(client), Some(account)) = (&self.client, self.config.active_account())
                else {
                    self.pending_card = None;
                    return;
                };
                let task = tasks::load_item(client.clone(), account.user_id.clone(), id.clone());
                self.details.insert(id, detail::State::Loading);
                self.spawn(task);
            }
        }
    }

    /// Fetches series `id`'s seasons and episodes.
    fn load_series(&mut self, id: String) {
        // The dev preview's made-up series has made-up episodes.
        #[cfg(debug_assertions)]
        if self.client.is_none() {
            let made_up = crate::home::preview::series(&id);
            self.series.insert(id, made_up);
            return;
        }
        let (Some(client), Some(account)) = (&self.client, self.config.active_account()) else {
            return;
        };
        let task = tasks::load_series(client.clone(), account.user_id.clone(), id.clone());
        self.series.insert(id, None);
        self.spawn(task);
    }

    /// An item for its page has arrived (or failed): keep it, and fetch
    /// the pictures the page shows.
    fn on_item(&mut self, id: String, item: Option<Box<api::BaseItemDto>>) {
        let state = match item {
            Some(item) => {
                let found = detail::Detail::from_item(&item);
                if let Some(client) = &self.client {
                    let about = found.about.images(&found.card.item_id);
                    for (key, tag) in found.images().into_iter().chain(about) {
                        self.images
                            .prefetch(&self.egui_ctx, &self.runtime, client, key, tag);
                    }
                }
                // Playing already with no title — a group's film, started
                // before its details were here: name it now.
                if let Screen::Connected(view) = &mut self.screen
                    && let Some(playing) = &mut view.playing
                    && playing.item_id == id
                    && playing.title.is_empty()
                {
                    playing.title.clone_from(&found.card.title);
                }
                // A card or page opened from search or a library: its
                // ratings weren't asked for with Home's.
                let rated = [
                    Some(found.card.item_id.clone()),
                    found.card.series_id.clone(),
                ];
                self.ask_ratings(&rated.into_iter().flatten().collect::<Vec<_>>());
                detail::State::Ready(Box::new(found))
            }
            None => detail::State::Failed,
        };
        self.details.insert(id, state);
    }
}

impl eframe::App for KoiApp {
    /// While a scenario runs, this is where its clicks go in and the real
    /// mouse and keyboard are kept out — before egui has processed the
    /// frame's input, which is the only place either can be done.
    #[cfg(debug_assertions)]
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        if let Some(scenario) = &mut self.scenario {
            scenario.filter_input(raw_input);
        }
    }

    /// What eframe runs before each `ui`, and instead of it while the window
    /// is hidden, covered or overdue for a redraw: the system's media keys
    /// work on a minimised Koi too, and a scenario asks for its ui to run
    /// anyway.
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.os_media_frame(frame);
        #[cfg(debug_assertions)]
        if let Some(scenario) = &self.scenario {
            scenario.keep_painting(ctx);
        }
        #[cfg(not(debug_assertions))]
        let _ = ctx;
    }

    /// The window is closing, by its X as much as by closing the film:
    /// tell the server what was playing has stopped (and where, which is
    /// where it resumes), and wait a moment for it to be sent, or the
    /// server keeps showing the film as playing until it gives up on us.
    /// What was changed and not yet written goes to the disk too (the
    /// writer finishes its queue as the app is dropped).
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        crate::player::awake::set(false, false);
        if std::mem::take(&mut self.volume_unsaved) {
            self.persist
                .save_config(&self.config, &self.paths.config_file);
        }
        let reports = self.playstate.step(crate::together::clock::now_ms(), None);
        if let Some(client) = &self.client {
            for report in reports {
                self.playstate_sender.send(client.clone(), report);
            }
        }
        self.playstate_sender
            .flush(std::time::Duration::from_secs(3));
    }

    /// The page: the window is cleared to it, dark or light.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        crate::ui::tokens::color::page().to_normalized_gamma_f32()
    }

    #[allow(clippy::too_many_lines, reason = "the frame, in the order it is drawn")]
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        crate::player::fullscreen::remember_window(frame);
        // From here on this thread is "the UI thread".
        crate::ui_thread::claim();
        #[cfg(debug_assertions)]
        self.perf.begin_frame(ui);
        // First, so every screen (the splash, setup, the dev gallery too)
        // is drawn at the chosen text size and appearance from its first
        // frame.
        crate::text_size::apply(ui.ctx(), self.config.appearance.text_size);
        crate::appearance::apply(ui.ctx(), self.config.appearance.theme);

        // Hand egui this frame's share of the images that finished decoding.
        self.images.upload_ready(ui.ctx());

        self.drain_events(ui.ctx());
        self.ratings.publish(
            ui.ctx(),
            crate::ratings::Choice::from_config(
                &self.config.browsing.ratings,
                &self.config.account_prefs().ratings,
            ),
        );
        self.group_frame(ui.ctx());
        self.fill_playing_title();
        self.refresh_cast_devices();
        self.maybe_speed_test();
        self.report_playstate();

        #[cfg(debug_assertions)]
        if self.scenario.is_some() {
            let world = self.world();
            if let Some(scenario) = &mut self.scenario {
                scenario.tick(ui.ctx(), &world, &mut self.perf);
                scenario.keep_painting(ui.ctx());
            }
        }

        #[cfg(debug_assertions)]
        let screen_scope = crate::dev_perf::scope("ui_screen");
        #[cfg(debug_assertions)]
        let gallery_open = self.gallery.begin(ui.ctx());
        #[cfg(not(debug_assertions))]
        let gallery_open = false;
        // What the player's quality panel shows, read before the screen is
        // borrowed to draw.
        let quality_state = match &self.screen {
            Screen::Connected(view) => view
                .playing
                .as_ref()
                .map(|now| self.quality_view(&now.item_id)),
            _ => None,
        }
        .unwrap_or_default();
        // Anything drawn in the signed-in pages' place covers them: their
        // pictures wait for them (`ImageStore::set_covered`).
        let covered = matches!(&self.screen, Screen::Connected(view)
            if gallery_open
                || view.playing.is_some()
                || self.demo.is_open()
                || self.first_setup.is_open());
        self.images.set_covered(covered);
        let action = match (gallery_open, &mut self.screen) {
            (true, _) => {
                #[cfg(debug_assertions)]
                self.gallery.show(ui);
                UiAction::None
            }
            (false, Screen::Setup(setup)) => {
                setup::view::show(ui, setup).map_or(UiAction::None, UiAction::Setup)
            }
            (false, Screen::Connecting) => {
                connecting_view(ui);
                UiAction::None
            }
            (false, Screen::Connected(view)) if view.playing.is_some() => view
                .playing
                .as_ref()
                .map(|now| {
                    let known = (&self.details, &self.series, &self.segments, &self.similar);
                    let (found, mut extras) = player_extras(
                        known,
                        (
                            self.config.playback.skip,
                            self.config.playback.autoplay.start,
                            self.config.playback.credits_view,
                            self.config.autoplay_secs(),
                            self.config.playback.show_ends_at,
                        ),
                        &now.item_id,
                        &self.group_view,
                    );
                    extras.devices = &self.cast_devices;
                    extras.casting = self.casting.as_ref().map(|(_, name)| name.as_str());
                    extras.quality = quality_state;
                    extras.max_volume =
                        f64::from(crate::config::max_volume(self.config.audio.max_volume));
                    crate::player_screen::show(ui, now, found, &self.images, extras)
                })
                .filter(|acts| !acts.is_empty())
                .map_or(UiAction::None, UiAction::Player),
            (false, Screen::Connected(_)) if self.demo.is_open() => {
                self.demo.show(ui, &self.images, &self.group_view);
                UiAction::None
            }
            (false, Screen::Connected(_)) if self.first_setup.is_open() => {
                let outcomes = self.first_setup.show(ui, self.config.prefs());
                self.setup_outcomes(outcomes);
                UiAction::None
            }
            (false, Screen::Connected(view)) => {
                let name = view.account.user_name.clone();
                self.signed_in_screen(ui, &name)
            }
        };
        self.fetch_wanted_images();
        if let Some(url) = crate::external::take_asked(ui.ctx()) {
            let _ = crate::external::open_in_browser(&self.runtime, &url);
        }

        #[cfg(debug_assertions)]
        drop(screen_scope);

        match action {
            UiAction::Setup(command) => self.run_setup(command),
            UiAction::Search(request) => {
                if let Some((client, user)) = self.signed_in() {
                    self.spawn(tasks::search(client, user, request));
                }
            }
            UiAction::SearchOptions(filter) => {
                if let Some((client, user)) = self.signed_in() {
                    self.spawn(tasks::search_options(client, user, filter));
                }
            }
            UiAction::Mark { id, mark, on } => self.mark(id, mark, on),
            UiAction::Prefs(prefs) => self.apply_prefs(prefs),
            UiAction::OpenLink(url) => {
                let _ = crate::external::open_in_browser(&self.runtime, &url);
            }
            UiAction::Leave(shell::Leave::SignOut) => {
                self.leaving = Some(Leave { account: None });
                self.asking = true;
            }
            UiAction::Account(ask) => self.account_ask(ask),
            UiAction::Group(ask) => self.group_ask(ask),
            UiAction::NewWindow => self.new_window(),
            UiAction::Play(item_id, title) => self.play(item_id, title),
            UiAction::PlayHere(item_id, title) => self.play_here(item_id, title),
            UiAction::Player(acts) => {
                for act in acts {
                    self.player_act(act);
                }
            }
            UiAction::None => {}
        }
        self.player_housekeeping(ui);
        self.first_setup.opening(ui.ctx());
        self.updater.poll(ui.ctx());
        let now = ui.input(|i| i.time);
        let update = self.updater.view(now);
        let status = update.status;
        // A release found, by the check on start or by Check now: said once
        // at the top (the avatar's dot and Settings keep saying it).
        let found = update.found.as_ref().map(|found| found.version.clone());
        if found.is_some() && found != self.update_announced {
            self.update_notice = Some((now, Some(now)));
        }
        self.update_announced = found;
        self.shell.set_update(update);
        self.shell.set_enhanced(&self.enhanced);
        self.shell.set_storage(&self.storage);
        self.account_pictures.update(
            &self.runtime,
            &self.paths.shared_cache_dir,
            &self.config.accounts,
            &self.egui_ctx,
        );
        self.shell.set_accounts(self.saved_accounts());
        self.shell
            .set_posters(self.config.account_prefs().discord.posters);
        if let Some(account) = self.config.active_account() {
            self.shell.set_server(&shell::settings::Server {
                name: account.server_name.clone().unwrap_or_default(),
                address: account.server_url.clone(),
                user: account.user_name.clone(),
                version: self.server_version.clone(),
            });
        }
        crate::poster_size::set(&self.egui_ctx, self.config.appearance.poster_size);
        if let Some((_, answered @ None)) = &mut self.update_notice
            && status != crate::update::Status::Checking
        {
            *answered = Some(now);
        }
        self.presence.set(self.watching());

        self.dialogs(ui);

        // Every frame, on every screen — see `player::service`'s doc for why
        // this has to run even when no video is showing.
        crate::player::service(ui);

        // Below the bar while it's there; at the window's top in the player.
        let bar_shown = matches!(&self.screen, Screen::Connected(view) if view.playing.is_none());
        let below = if bar_shown {
            crate::ui::tokens::tab_bar::MARGIN + crate::ui::tokens::tab_bar::HEIGHT
        } else {
            0.0
        };
        crate::notice::show(ui.ctx(), self.current_notice(ui.ctx()).as_ref(), below);
        // The group's film playing on without us: where it is, and Rejoin.
        let away = self.away_bar.clone().filter(|_| bar_shown);
        if crate::together_bar::show(ui.ctx(), away.as_ref()) {
            self.group_step(crate::together::machine::Input::Back);
        }
        self.show_splash(ui.ctx());
        // Over the splash too: which build this is, from the first frame.
        crate::dev_tag::show(ui.ctx());
        #[cfg(debug_assertions)]
        self.dev_tools(ui.ctx());

        // Last thing this frame, after every other layer has painted: a
        // screenshot a scenario asked for must show the finished frame.
        #[cfg(debug_assertions)]
        if let Some(scenario) = &mut self.scenario {
            scenario.end_frame(ui);
        }
        #[cfg(debug_assertions)]
        self.perf.end_ui(ui.ctx());
    }
}

/// The player's extras for `item_id`: what of it can be
/// skipped, and the series it is an episode of, once each is here.
#[allow(clippy::type_complexity, reason = "the app's three stores, borrowed")]
fn player_extras<'a>(
    (details, series, segments, similar): (
        &'a std::collections::HashMap<String, detail::State>,
        &'a std::collections::HashMap<String, Option<crate::series::Series>>,
        &'a std::collections::HashMap<String, Option<Vec<crate::segments::Segment>>>,
        &'a std::collections::HashMap<String, Option<Vec<crate::media::MediaCard>>>,
    ),
    (skip, next_episode, credits_view, autoplay_secs, show_ends_at): (
        crate::segments::SkipMode,
        koi_config::NextEpisode,
        bool,
        u32,
        bool,
    ),
    item_id: &str,
    group: &'a crate::together_ui::GroupView,
) -> (Option<&'a detail::State>, crate::player_screen::Extras<'a>) {
    let found = details.get(item_id);
    let series = match found {
        Some(detail::State::Ready(found)) => found
            .card
            .series_id
            .as_ref()
            .and_then(|id| series.get(id))
            .and_then(Option::as_ref),
        _ => None,
    };
    let extras = crate::player_screen::Extras {
        segments: segments
            .get(item_id)
            .and_then(Option::as_deref)
            .unwrap_or(&[]),
        series,
        skip,
        autoplay_next: next_episode == koi_config::NextEpisode::Credits,
        play_on: next_episode != koi_config::NextEpisode::Off,
        autoplay_secs: f64::from(autoplay_secs),
        show_ends_at,
        // Filled in by the caller, which has them.
        devices: &[],
        casting: None,
        quality: crate::player_screen::QualityState::default(),
        group,
        keep_controls: false,
        // Filled in by the caller too.
        max_volume: 100.0,
        credits_view,
        picks: similar
            .get(item_id)
            .and_then(Option::as_deref)
            .unwrap_or(&[]),
    };
    (found, extras)
}

fn connecting_view(ui: &mut egui::Ui) {
    ui.vertical_centered(|ui| {
        ui.add_space(64.0);
        ui.spinner();
        ui.add_space(8.0);
        ui.label("Connecting…");
    });
}
