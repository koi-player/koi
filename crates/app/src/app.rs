//! The eframe application: app state, the UI↔runtime bridge, rendering, and
//! persistence. egui code here stays synchronous and only *polls* for results
//! (`docs/02 §2.4`, `docs/06 §6.4`); all I/O happens in [`crate::tasks`].

use std::future::Future;
use std::sync::mpsc::{Receiver, Sender};

use eframe::egui;

use api::{AccessToken, AuthContext, ImageType};

use crate::config::{self, Account, AppPaths, Config};
use crate::dev_art;
use crate::images::{ImageKey, ImageStore};
use crate::library::{self, POSTER_REQ_W};
use crate::media::HomeData;
use crate::secrets;
use crate::session::{AppEvent, ConnectedView, NowPlaying, Screen, Sink, UiAction};
use crate::setup::{self, Setup};
use crate::splash::Splash;
use crate::splash::avatar::Avatar;
use crate::splash::posters::Posters;
use crate::tasks;

const CLIENT_NAME: &str = "JellyRS";
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// What every `egui::Context` of ours needs before its first frame: the
/// (placeholder) dark visuals and the app's fonts. Shared with the headless
/// UI tests (`ui_test`), so a test frame is styled like the app's.
pub(crate) fn prepare_context(ctx: &egui::Context) {
    // Minimal placeholder styling — dark egui defaults. `ui::fonts`
    // registers the icon font and the UI typeface under their own family
    // names; egui's default font stays as it is, so the screens that have
    // not moved onto the foundation yet look unchanged. The old theme/shell
    // were dropped wholesale (AGENTS.md §7, 2026-11-23); a real design pass
    // comes once the card interaction is settled.
    ctx.set_visuals(egui::Visuals::dark());
    crate::ui::fonts::install(ctx);
    crate::ui::fonts::use_system_for_controls(ctx);
}

/// How frosted glass is by default: the configured amount (`0.0`, clear,
/// unless the user changed it), or `JELLYRS_GLASS` for one run.
fn glassiness(configured: f32) -> f32 {
    std::env::var("JELLYRS_GLASS")
        .ok()
        .and_then(|value| value.trim().parse::<f32>().ok())
        .unwrap_or(configured)
}

/// Sets the motion policy up before the first frame: reads the operating
/// system's animation setting, and applies the user's choice — the config
/// file's, unless `JELLYRS_MOTION` overrides it for this run (ADR-0008).
fn start_motion(ctx: &egui::Context, configured: crate::ui::motion::Setting) {
    use crate::ui::motion;
    motion::policy::refresh_system_setting();
    let setting = std::env::var("JELLYRS_MOTION")
        .ok()
        .and_then(|value| motion::Setting::parse(&value))
        .unwrap_or(configured);
    // `JELLYRS_MOTION_SPEED=0.2` runs every animation at a fifth of its
    // speed for this run — for photographing one frame by frame.
    let speed = std::env::var("JELLYRS_MOTION_SPEED")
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

/// The whole application state, owned by eframe.
pub(crate) struct JellyrsApp {
    runtime: tokio::runtime::Runtime,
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
    /// The loaded home screen (empty until the rows arrive).
    home: HomeData,
    /// Whether a home load is in flight (drives the loading state).
    home_loading: bool,
    /// Whether the log-out confirmation dialog is showing.
    confirm_logout: bool,
    /// The Quick Connect request being waited on, if any — aborted when the
    /// user leaves that step (features/0011).
    quick_connect: Option<tokio::task::JoinHandle<()>>,
    /// The card grid's expand/collapse state (features/0003 follow-up: the
    /// "make our cards perfect" pass).
    library: library::LibraryState,
    /// Debug-only frame profiler — per-frame history, late-frame detection,
    /// the on-screen readout and the JSON report (see `dev_perf`'s module
    /// doc). Shown on every screen, not just the library's.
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
    /// Debug-only component and motion gallery (F2) — features/0008 §1.
    #[cfg(debug_assertions)]
    gallery: crate::dev_gallery::Gallery,
    /// What the window shows while the app starts (`splash`).
    splash: crate::splash::Splash,
}

impl JellyrsApp {
    /// Build the app and kick off a best-effort session restore if a previous
    /// server is on record (without blocking startup on the network).
    pub(crate) fn new(
        cc: &eframe::CreationContext<'_>,
        runtime: tokio::runtime::Runtime,
        paths: AppPaths,
        config: Config,
        #[cfg(debug_assertions)] scenario: Option<crate::dev_scenario::Launch>,
    ) -> Self {
        prepare_context(&cc.egui_ctx);
        start_motion(&cc.egui_ctx, config.motion);
        crate::ui::material::set_glassiness(&cc.egui_ctx, glassiness(config.glass_intensity));
        // A scenario starts without the splash unless `JELLYRS_SPLASH` asks
        // for it: it would cover the first seconds of every screenshot and
        // measurement.
        #[cfg(debug_assertions)]
        let skip_splash = scenario.is_some() && std::env::var_os("JELLYRS_SPLASH").is_none();
        #[cfg(not(debug_assertions))]
        let skip_splash = false;
        let splash = if skip_splash {
            crate::splash::Splash::skipped()
        } else {
            crate::splash::Splash::new(runtime.handle(), &paths.cache_dir, &cc.egui_ctx)
        };
        let (events_tx, events_rx) = std::sync::mpsc::channel();
        // Dev builds start muted and stay so until a scenario's `mute` step
        // says otherwise: they are run over and over while testing, and
        // nobody wants a film's soundtrack each time (owner, 2026-11-24:
        // "can u keep the app muted so i dont hear it"). Remembered by the
        // player and honoured when playback starts.
        #[cfg(debug_assertions)]
        crate::player::force_mute(true);
        #[cfg(debug_assertions)]
        let gallery = crate::dev_gallery::Gallery::new(&paths.cache_dir, &cc.egui_ctx);
        #[cfg(debug_assertions)]
        let preview = std::env::var("JELLYRS_DEV_PREVIEW_SHELL").is_ok()
            || scenario
                .as_ref()
                .is_some_and(crate::dev_scenario::Launch::preview_data);
        #[cfg(debug_assertions)]
        let scenario = scenario.map(|launch| {
            crate::dev_scenario::Runner::new(
                launch,
                &cc.egui_ctx,
                paths.log_dir.join(crate::LOG_FILE_NAME),
            )
        });
        let mut app = Self {
            runtime,
            egui_ctx: cc.egui_ctx.clone(),
            events_tx,
            events_rx,
            paths,
            config,
            screen: Screen::Connecting,
            client: None,
            persist: crate::persist::Persist::start(),
            images: ImageStore::new(),
            home: HomeData::default(),
            home_loading: false,
            confirm_logout: false,
            quick_connect: None,
            library: library::LibraryState::new(),
            #[cfg(debug_assertions)]
            perf: crate::dev_perf::Perf::default(),
            #[cfg(debug_assertions)]
            home_arrived: false,
            #[cfg(debug_assertions)]
            scenario,
            #[cfg(debug_assertions)]
            gallery,
            splash,
        };
        // Dev-only: show the card screen with made-up items, bypassing
        // login/restore entirely, so the UI can be worked on and tested
        // without a Jellyfin server: a scenario with `data = "preview"`
        // (`dev_scenario`), or the `JELLYRS_DEV_PREVIEW_SHELL` variable.
        #[cfg(debug_assertions)]
        if preview {
            app.apply_dev_preview(&cc.egui_ctx);
            return app;
        }

        app.migrate_legacy_account();
        // A saved session: the splash greets its user straight away, with
        // their cached avatar, while the session is being restored.
        if let Some(account) = app.config.active_account().cloned()
            && !app.splash.done()
        {
            let avatar = Avatar::load(
                app.runtime.handle(),
                &app.paths.cache_dir,
                None,
                &account.user_id,
                account.avatar_tag.as_deref(),
                &cc.egui_ctx,
            );
            app.splash
                .greet(greeting(&account.user_name, false), avatar);
        }
        if let Some(account) = app.config.active_account() {
            let server = account.server_url.clone();
            let id = account.id.clone();
            app.spawn(tasks::restore(server, id, app.base_auth()));
        } else {
            app.screen = Screen::Setup(Box::new(Setup::new()));
        }
        app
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
            },
            playing: None,
        });

        let hues = [210.0, 320.0, 140.0, 40.0, 10.0, 280.0, 180.0];
        self.home = HomeData {
            hero: None,
            resume: vec![],
            next_up: vec![],
            latest: (1..=7)
                .map(|n| crate::media::MediaCard {
                    item_id: format!("dev-latest-{n}"),
                    title: format!("Glasswing {n}"),
                    subtitle: "2026".to_owned(),
                    image_tag: Some("preview".to_owned()),
                    shape: crate::media::Shape::Poster,
                    progress: 0.0,
                    overview: "A generated placeholder item for previewing the card grid \
                               without a live server."
                        .to_owned(),
                    year: Some(2026),
                    genres: vec!["Drama".to_owned(), "Sci-Fi".to_owned()],
                    official_rating: "TV-14".to_owned(),
                    runtime_minutes: Some(48),
                    logo_tag: None,
                    backdrop_tag: None,
                    trailer_urls: Vec::new(),
                })
                .collect(),
            libraries: vec![],
        };

        for (n, hue) in (1..=7u32).zip(hues.iter().cycle()) {
            let item_id = format!("dev-latest-{n}");
            let image = dev_art::gradient_poster(240, 360, *hue);
            self.images.insert_ready(
                ctx,
                ImageKey::new(item_id, ImageType::Primary, POSTER_REQ_W),
                image,
            );
        }
    }

    /// One-time migration of a pre-multi-account session into the accounts list,
    /// re-keying its token under the new account id. A no-op once accounts exist.
    fn migrate_legacy_account(&mut self) {
        let Some(account) = self.config.take_legacy_account() else {
            return;
        };
        if let Some(token) = secrets::load_legacy_token() {
            if let Err(error) = secrets::store_token(&account.id, &token) {
                tracing::error!(%error, "failed to migrate the stored token");
            }
            secrets::delete_legacy_token();
        }
        if let Err(error) = self.config.save(&self.paths.config_file) {
            tracing::error!(%error, "failed to save migrated config");
        }
    }

    /// The base auth context (no token) identifying this install.
    fn base_auth(&self) -> AuthContext {
        AuthContext::new(
            CLIENT_NAME,
            config::device_name(),
            self.config.device_id.clone(),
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
        }
    }

    fn stop_quick_connect(&mut self) {
        if let Some(task) = self.quick_connect.take() {
            task.abort();
        }
    }

    /// Run `future` on the runtime, deliver its [`AppEvent`] to the UI thread, and
    /// wake the UI (`docs/02 §2.4`).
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
            self.config.remove_account(&id);
            self.persist
                .save_config(&self.config, &self.paths.config_file);
        }
        // Ends the session on the server as well, so the token stops working
        // there too (docs/16 §16.3). Best-effort, off this thread: signing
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
        crate::splash::posters::clear(self.runtime.handle(), &self.paths.cache_dir);
        crate::splash::avatar::clear(self.runtime.handle(), &self.paths.cache_dir);
        self.client = None;
        self.home = HomeData::default();
        self.home_loading = false;
        // Signed out on purpose: a clean setup, server field included (the
        // owner's call, 2026-11-25).
        self.screen = Screen::Setup(Box::new(Setup::signed_out()));
    }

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
            AppEvent::RestoreFailed => {
                let (server, username) = self
                    .config
                    .active_account()
                    .map(|account| (account.server_url.clone(), account.user_name.clone()))
                    .unwrap_or_default();
                self.setup_again(server, username);
            }
            AppEvent::HomeData(data) => self.on_home_data(data),
        }
    }

    /// Store the freshly-loaded home rows and kick off art prefetch for them.
    fn on_home_data(&mut self, data: HomeData) {
        self.home_loading = false;
        #[cfg(debug_assertions)]
        {
            self.home_arrived = true;
        }
        tracing::info!(latest_count = data.latest.len(), "home data loaded");
        if let Some(client) = &self.client {
            prefetch_home(
                &self.images,
                &self.egui_ctx,
                self.runtime.handle(),
                client,
                &data,
            );
            // And keep a few posters for the next start's splash.
            crate::splash::posters::save(
                self.runtime.handle(),
                client,
                &data,
                &self.paths.cache_dir,
            );
        }
        self.home = data;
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
        // Signed in from the setup screen, not a session restored at start:
        // the splash comes back over the setup's wall (features/0011).
        let from_setup = matches!(self.screen, Screen::Setup(_));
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

    /// The splash after signing in (features/0011). From the setup screen it
    /// comes back — over the setup's wall, filling with the user's posters
    /// from the server — and opens onto the library once that has loaded and
    /// the wall is full. A session restored at start has it up already (and
    /// so does F4 in a dev build). Each time it greets the user, with their
    /// avatar in its badge.
    fn welcome(&mut self, from_setup: bool, user_id: &str, name: &str, avatar_tag: Option<&str>) {
        let Some(client) = &self.client else {
            return;
        };
        let runtime = self.runtime.handle();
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
            &self.paths.cache_dir,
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
                self.client = Some(client.clone());
                self.home_loading = true;
                self.spawn(tasks::load_home(client, account.user_id.clone()));
            }
            Err(error) => {
                tracing::error!(%error, "couldn't build the authenticated client");
                self.client = None;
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
                Screen::Connected(_) => "the card grid",
            },
            home_loaded: connected && self.home_arrived,
            card_open: self.library.detail_open(),
            card_closed: self.library.detail_closed(),
            player_open,
            picture_on_screen: crate::player::video_ready(),
            images_loading: self.images.loading(),
        }
    }

    /// Show the log-out confirmation modal; perform the logout only on confirm.
    fn show_logout_confirm(&mut self, ctx: &egui::Context) {
        let name = self
            .config
            .active_account()
            .map(|account| account.user_name.clone())
            .unwrap_or_default();
        let modal = egui::Modal::new(egui::Id::unique("confirm_logout")).show(ctx, |ui| {
            ui.set_width(300.0);
            ui.heading("Log out?");
            ui.add_space(8.0);
            let detail = if name.is_empty() {
                "You'll be signed out of this account.".to_owned()
            } else {
                format!("You'll be signed out of {name}.")
            };
            ui.label(detail);
            ui.add_space(18.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let confirm = ui.button("Log out").clicked();
                ui.add_space(8.0);
                let cancel = ui.button("Cancel").clicked();
                (confirm, cancel)
            })
            .inner
        });
        let (confirm, cancel) = modal.inner;
        if confirm {
            self.confirm_logout = false;
            self.logout();
        } else if cancel || modal.should_close() {
            self.confirm_logout = false;
        }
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

/// Kick off background art loads for the freshly-loaded `latest` row — the
/// only row the card screen renders right now (`crate::library`). The width
/// here **must** match the lookup key in `library::texture_for`.
fn prefetch_home(
    images: &ImageStore,
    ctx: &egui::Context,
    runtime: &tokio::runtime::Handle,
    client: &api::Client,
    data: &HomeData,
) {
    for card in &data.latest {
        if card.item_id.is_empty() {
            continue;
        }
        images.prefetch(
            ctx,
            runtime,
            client,
            ImageKey::new(&card.item_id, ImageType::Primary, POSTER_REQ_W),
            card.image_tag.clone(),
        );
    }
}

impl JellyrsApp {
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

impl eframe::App for JellyrsApp {
    /// While a scenario runs, this is where its clicks go in and the real
    /// mouse and keyboard are kept out — before egui has processed the
    /// frame's input, which is the only place either can be done.
    #[cfg(debug_assertions)]
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        if let Some(scenario) = &mut self.scenario {
            scenario.filter_input(raw_input);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // From here on this thread is "the UI thread" (ADR-0006).
        crate::ui_thread::claim();
        #[cfg(debug_assertions)]
        self.perf.begin_frame(ui);

        // Hand egui this frame's share of the images that finished decoding.
        self.images.upload_ready(ui.ctx());

        // Drain results delivered by background tasks since the last frame.
        while let Ok(event) = self.events_rx.try_recv() {
            self.handle_event(event);
        }

        #[cfg(debug_assertions)]
        if self.scenario.is_some() {
            let world = self.world();
            if let Some(scenario) = &mut self.scenario {
                scenario.tick(ui.ctx(), &world, &mut self.perf);
            }
        }

        #[cfg(debug_assertions)]
        let screen_scope = crate::dev_perf::scope("ui_screen");
        #[cfg(debug_assertions)]
        let gallery_open = self.gallery.begin(ui.ctx());
        #[cfg(not(debug_assertions))]
        let gallery_open = false;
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
            (false, Screen::Connected(view)) if view.playing.is_some() => player_view(ui, view),
            (false, Screen::Connected(_)) => {
                let network = self.client.as_ref().map(|client| library::NetworkContext {
                    client,
                    runtime: self.runtime.handle(),
                });
                library::screen(
                    ui,
                    &mut self.library,
                    &self.home,
                    &self.images,
                    network.as_ref(),
                )
            }
        };

        #[cfg(debug_assertions)]
        drop(screen_scope);

        match action {
            UiAction::Setup(command) => self.run_setup(command),
            UiAction::Logout => self.confirm_logout = true,
            UiAction::Play(item_id, title) => {
                if let Some(client) = &self.client {
                    let url = client.direct_stream_url(&item_id);
                    crate::player::load(&url);
                    crate::player::commit_playback();
                } else {
                    tracing::warn!("play requested with no active client; ignoring");
                }
                if let Screen::Connected(view) = &mut self.screen {
                    view.playing = Some(NowPlaying { item_id, title });
                }
            }
            UiAction::StopPlaying => {
                // Closing the fullscreen player previously just switched the
                // screen away while leaving the movie loaded (and possibly
                // still playing) in the shared player underneath — the
                // "close button doesn't work" the owner reported, and
                // confirmed live via the diagnostic logs (a movie sitting
                // loaded-but-paused for over a minute with nothing changing
                // it). `stop` actually frees the player's one loaded slot.
                crate::player::stop();
                if let Screen::Connected(view) = &mut self.screen {
                    view.playing = None;
                }
            }
            UiAction::None => {}
        }

        if self.confirm_logout {
            let ctx = ui.ctx().clone();
            self.show_logout_confirm(&ctx);
        }

        // Every frame, on every screen — see `player::service`'s doc for why
        // this has to run even when no video is showing.
        crate::player::service(ui);

        self.show_splash(ui.ctx());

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

fn connecting_view(ui: &mut egui::Ui) {
    ui.vertical_centered(|ui| {
        ui.add_space(64.0);
        ui.spinner();
        ui.add_space(8.0);
        ui.label("Connecting…");
    });
}

/// The names of the player view's two controls — what a screen reader says,
/// and what the UI tests and scenarios find them by.
pub(crate) const CLOSE_PLAYER_LABEL: &str = "Close player";
pub(crate) const VIDEO_LABEL: &str = "Video";

/// A minimal full-bleed player view (features/0005): the video fills the
/// screen, a plain close button sits top-left, and the title shows next to
/// it; clicking anywhere on the video toggles pause. Plain/unstyled for now,
/// same as the rest of this reset UI.
fn player_view(ui: &mut egui::Ui, view: &mut ConnectedView) -> UiAction {
    let mut action = UiAction::None;
    let rect = ui.max_rect();
    crate::player::paint(ui, rect, 1.0);

    let video_click = ui.interact(
        rect,
        ui.scope_id().with("player_video"),
        egui::Sense::click(),
    );
    video_click.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, VIDEO_LABEL));
    if video_click.clicked() {
        crate::player::toggle_pause();
    }

    let bar_rect = egui::Rect::from_min_size(rect.left_top(), egui::vec2(rect.width(), 48.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(bar_rect), |ui| {
        ui.horizontal_centered(|ui| {
            ui.add_space(12.0);
            let close = ui.button("✕ Close");
            // Its own name, not the button's text: "Close" alone is the
            // detail card's control (`library::CLOSE_LABEL`).
            close.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Button, true, CLOSE_PLAYER_LABEL)
            });
            if close.clicked() {
                action = UiAction::StopPlaying;
            }
            if let Some(playing) = &view.playing {
                ui.add_space(12.0);
                ui.label(egui::RichText::new(&playing.title).strong());
            }
        });
    });

    action
}
