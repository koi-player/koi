//! The eframe application: app state, the UI↔runtime bridge, rendering, and
//! persistence. egui code here stays synchronous and only *polls* for results
//! (`docs/02 §2.4`, `docs/06 §6.4`); all I/O happens in [`crate::tasks`].

use std::future::Future;
use std::sync::mpsc::{Receiver, Sender};

use eframe::egui;

use api::{AccessToken, AuthContext, ImageType};

use crate::config::{self, Account, AppPaths, Config};
use crate::home::{HERO_REQ_W, POSTER_REQ_W, WIDE_REQ_W};
use crate::images::{ImageKey, ImageStore};
use crate::media::HomeData;
use crate::secrets;
use crate::session::{AppEvent, ConnectForm, ConnectedView, Page, Screen, UiAction};
use crate::shell::{self, AVATAR_REQ_W};
use crate::tasks;
use crate::theme;
use crate::widgets::icon;
use crate::widgets::{Button, ButtonSize, Input};

const CLIENT_NAME: &str = "JellyRS";
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The whole application state, owned by eframe.
pub(crate) struct JellyrsApp {
    runtime: tokio::runtime::Runtime,
    egui_ctx: egui::Context,
    events_tx: Sender<AppEvent>,
    events_rx: Receiver<AppEvent>,
    paths: AppPaths,
    config: Config,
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
}

impl JellyrsApp {
    /// Build the app and kick off a best-effort session restore if a previous
    /// server is on record (without blocking startup on the network).
    pub(crate) fn new(
        cc: &eframe::CreationContext<'_>,
        runtime: tokio::runtime::Runtime,
        paths: AppPaths,
        config: Config,
    ) -> Self {
        // Apply the JellyRS design system (brand fonts + dark cool-ink style) before
        // any UI is drawn (docs/15, features/0002).
        crate::theme::apply(&cc.egui_ctx);
        let (events_tx, events_rx) = std::sync::mpsc::channel();
        let mut app = Self {
            runtime,
            egui_ctx: cc.egui_ctx.clone(),
            events_tx,
            events_rx,
            paths,
            config,
            screen: Screen::Connecting,
            client: None,
            images: ImageStore::new(),
            home: HomeData::default(),
            home_loading: false,
            confirm_logout: false,
        };
        app.migrate_legacy_account();
        if let Some(account) = app.config.active_account() {
            let server = account.server_url.clone();
            let id = account.id.clone();
            app.spawn(tasks::restore(server, id, app.base_auth()));
        } else {
            app.screen = Screen::Connect(app.login_form(true));
        }
        app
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

    /// A login form. When `prefill` is set it seeds the server/user from the
    /// active account; `can_cancel` is set when there's a live session to return
    /// to (so adding an account is cancellable).
    fn login_form(&self, prefill: bool) -> ConnectForm {
        let (server, username) = if prefill {
            self.config
                .active_account()
                .map(|account| (account.server_url.clone(), account.user_name.clone()))
                .unwrap_or_default()
        } else {
            (String::new(), String::new())
        };
        ConnectForm {
            server,
            username,
            password: String::new(),
            error: None,
            can_cancel: self.client.is_some(),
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

    fn start_login(&mut self) {
        let (server, username, password) = {
            let Screen::Connect(form) = &self.screen else {
                return;
            };
            (
                form.server.trim().to_owned(),
                form.username.trim().to_owned(),
                form.password.clone(),
            )
        };
        if server.is_empty() || username.is_empty() {
            if let Screen::Connect(form) = &mut self.screen {
                form.error = Some("Enter a server address and a username.".to_owned());
            }
            return;
        }
        self.screen = Screen::Connecting;
        self.spawn(tasks::login(server, username, password, self.base_auth()));
    }

    fn logout(&mut self) {
        if let Some(id) = self
            .config
            .active_account()
            .map(|account| account.id.clone())
        {
            if let Err(error) = secrets::delete_token(&id) {
                tracing::warn!(%error, "couldn't clear the stored token on logout");
            }
            self.config.remove_account(&id);
            if let Err(error) = self.config.save(&self.paths.config_file) {
                tracing::error!(%error, "failed to save config after logout");
            }
        }
        self.client = None;
        self.home = HomeData::default();
        self.home_loading = false;
        // Fall back to a remaining account, or the login form.
        match self
            .config
            .active_account()
            .map(|account| account.id.clone())
        {
            Some(next) => self.switch_account(&next),
            None => self.screen = Screen::Connect(self.login_form(true)),
        }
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
            AppEvent::LoginFailed(message) => {
                let mut form = self.login_form(true);
                form.error = Some(message);
                self.screen = Screen::Connect(form);
            }
            AppEvent::RestoreFailed => {
                self.screen = Screen::Connect(self.login_form(true));
            }
            AppEvent::HomeData(data) => self.on_home_data(data),
        }
    }

    /// Store the freshly-loaded home rows and kick off art prefetch for them.
    fn on_home_data(&mut self, data: HomeData) {
        self.home_loading = false;
        if let Some(client) = &self.client {
            prefetch_home(
                &self.images,
                &self.egui_ctx,
                self.runtime.handle(),
                client,
                &data,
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
        // Upsert the account (made active), then persist metadata + token under it.
        // Best-effort: a persistence failure is logged but mustn't drop the session.
        let id =
            self.config
                .upsert_account(server_url, user_id, user_name, server_name, avatar_tag);
        if let Err(error) = self.config.save(&self.paths.config_file) {
            tracing::error!(%error, "failed to save config");
        }
        if let Err(error) = secrets::store_token(&id, token) {
            tracing::error!(%error, "failed to store the access token");
        }
        if let Some(account) = self.config.active_account().cloned() {
            self.enter_account(account, token.clone());
        }
    }

    /// Build the authenticated client for `account`, show its shell, kick off its
    /// home load, and prefetch its avatar. Shared by login and account-switching.
    fn enter_account(&mut self, account: Account, token: AccessToken) {
        self.home = HomeData::default();
        self.home_loading = false;
        match api::Client::new(&account.server_url, self.base_auth().with_token(token)) {
            Ok(client) => {
                self.client = Some(client.clone());
                self.home_loading = true;
                if !account.user_id.is_empty() {
                    self.images.prefetch(
                        &self.egui_ctx,
                        self.runtime.handle(),
                        &client,
                        ImageKey::user(&account.user_id, AVATAR_REQ_W),
                        account.avatar_tag.clone(),
                    );
                }
                self.spawn(tasks::load_home(client, account.user_id.clone()));
            }
            Err(error) => {
                tracing::error!(%error, "couldn't build the authenticated client");
                self.client = None;
            }
        }
        self.screen = Screen::Connected(ConnectedView {
            account,
            page: Page::default(),
            sidebar_collapsed: false,
            search: String::new(),
        });
    }

    /// Switch to the account `id`: restore its client from the stored token and
    /// reload its home. Falls back to the login form if its token is gone.
    fn switch_account(&mut self, id: &str) {
        self.config.set_active(id);
        if let Err(error) = self.config.save(&self.paths.config_file) {
            tracing::error!(%error, "failed to save the active account");
        }
        let Some(account) = self.config.active_account().cloned() else {
            self.screen = Screen::Connect(self.login_form(true));
            return;
        };
        if let Some(token) = secrets::load_token(&account.id) {
            self.enter_account(account, token);
        } else {
            tracing::warn!(account = %account.id, "no stored token; prompting login");
            let mut form = self.login_form(false);
            form.server.clone_from(&account.server_url);
            form.username.clone_from(&account.user_name);
            self.screen = Screen::Connect(form);
        }
    }

    /// Open the login form to add another account, keeping the current session
    /// live so [`Self::cancel_add`] can return to it.
    fn add_account(&mut self) {
        self.screen = Screen::Connect(self.login_form(false));
    }

    /// Cancel adding an account and return to the active session.
    fn cancel_add(&mut self) {
        if let Some(account) = self.config.active_account().cloned() {
            self.screen = Screen::Connected(ConnectedView {
                account,
                page: Page::default(),
                sidebar_collapsed: false,
                search: String::new(),
            });
        }
    }

    /// Show the log-out confirmation modal; perform the logout only on confirm.
    fn show_logout_confirm(&mut self, ctx: &egui::Context) {
        let name = self
            .config
            .active_account()
            .map(|account| account.user_name.clone())
            .unwrap_or_default();
        let modal = egui::Modal::new(egui::Id::new("confirm_logout")).show(ctx, |ui| {
            ui.set_width(300.0);
            ui.label(
                egui::RichText::new("Log out?")
                    .font(egui::FontId::new(
                        20.0,
                        egui::FontFamily::Name("display".into()),
                    ))
                    .color(theme::TEXT_STRONG),
            );
            ui.add_space(8.0);
            let detail = if name.is_empty() {
                "You'll be signed out of this account.".to_owned()
            } else {
                format!("You'll be signed out of {name}.")
            };
            ui.label(egui::RichText::new(detail).color(theme::TEXT_MUTED));
            ui.add_space(18.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let confirm = ui.add(Button::new("Log out").danger()).clicked();
                ui.add_space(8.0);
                let cancel = ui.add(Button::new("Cancel").ghost()).clicked();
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

/// Kick off background art loads for everything on the freshly-loaded home
/// screen. The widths here **must** match the lookup keys in [`crate::home`], or
/// the rendered cards won't find their textures.
fn prefetch_home(
    images: &ImageStore,
    ctx: &egui::Context,
    runtime: &tokio::runtime::Handle,
    client: &api::Client,
    data: &HomeData,
) {
    let want = |id: &str, tag: Option<&str>, kind: ImageType, width: u32| {
        if id.is_empty() {
            return;
        }
        images.prefetch(
            ctx,
            runtime,
            client,
            ImageKey::new(id, kind, width),
            tag.map(str::to_owned),
        );
    };
    for card in data.resume.iter().chain(&data.next_up) {
        want(
            &card.item_id,
            card.image_tag.as_deref(),
            ImageType::Primary,
            WIDE_REQ_W,
        );
    }
    for card in data.latest.iter().chain(&data.libraries) {
        want(
            &card.item_id,
            card.image_tag.as_deref(),
            ImageType::Primary,
            POSTER_REQ_W,
        );
    }
    if let Some(hero) = &data.hero {
        if hero.backdrop_tag.is_some() {
            want(
                &hero.item_id,
                hero.backdrop_tag.as_deref(),
                ImageType::Backdrop,
                HERO_REQ_W,
            );
        } else {
            want(
                &hero.item_id,
                hero.primary_tag.as_deref(),
                ImageType::Primary,
                HERO_REQ_W,
            );
        }
    }
}

impl eframe::App for JellyrsApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Drain results delivered by background tasks since the last frame.
        while let Ok(event) = self.events_rx.try_recv() {
            self.handle_event(event);
        }

        let action = match &mut self.screen {
            Screen::Connect(form) => connect_view(ui, form),
            Screen::Connecting => {
                connecting_view(ui);
                UiAction::None
            }
            Screen::Connected(view) => shell::shell(
                ui,
                view,
                &self.home,
                self.home_loading,
                &self.images,
                &self.config.accounts,
            ),
        };

        match action {
            UiAction::Connect => self.start_login(),
            UiAction::Logout => self.confirm_logout = true,
            UiAction::SwitchAccount(id) => self.switch_account(&id),
            UiAction::AddAccount => self.add_account(),
            UiAction::CancelAdd => self.cancel_add(),
            UiAction::None => {}
        }

        if self.confirm_logout {
            let ctx = ui.ctx().clone();
            self.show_logout_confirm(&ctx);
        }
    }
}

fn connect_view(ui: &mut egui::Ui, form: &mut ConnectForm) -> UiAction {
    let mut action = UiAction::None;
    ui.vertical_centered(|ui| {
        ui.set_max_width(340.0);
        ui.add_space(64.0);
        let title = if form.can_cancel {
            "Add an account"
        } else {
            "Connect to Jellyfin"
        };
        ui.label(
            egui::RichText::new(title)
                .font(egui::FontId::new(
                    28.0,
                    egui::FontFamily::Name("display".into()),
                ))
                .color(theme::TEXT_STRONG),
        );
        ui.add_space(2.0);
        ui.label(egui::RichText::new("Sign in to your Jellyfin server.").color(theme::TEXT_MUTED));
        ui.add_space(22.0);

        ui.add(
            Input::new(&mut form.server)
                .icon(icon::lucide::SERVER)
                .placeholder("Server address"),
        );
        ui.add_space(10.0);
        ui.add(
            Input::new(&mut form.username)
                .icon(icon::lucide::USER)
                .placeholder("Username"),
        );
        ui.add_space(10.0);
        ui.add(
            Input::new(&mut form.password)
                .password(true)
                .icon(icon::lucide::LOCK)
                .placeholder("Password"),
        );
        ui.add_space(18.0);
        if ui
            .add(
                Button::new("Connect")
                    .primary()
                    .size(ButtonSize::Lg)
                    .full_width(true),
            )
            .clicked()
        {
            action = UiAction::Connect;
        }
        if form.can_cancel {
            ui.add_space(8.0);
            if ui
                .add(Button::new("Cancel").ghost().full_width(true))
                .clicked()
            {
                action = UiAction::CancelAdd;
            }
        }
        if let Some(error) = &form.error {
            ui.add_space(10.0);
            ui.colored_label(theme::DANGER, error);
        }
    });
    action
}

fn connecting_view(ui: &mut egui::Ui) {
    ui.vertical_centered(|ui| {
        ui.add_space(64.0);
        ui.spinner();
        ui.add_space(8.0);
        ui.label("Connecting…");
    });
}
