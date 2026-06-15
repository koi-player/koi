//! The eframe application: app state, the UI↔runtime bridge, rendering, and
//! persistence. egui code here stays synchronous and only *polls* for results
//! (`docs/02 §2.4`, `docs/06 §6.4`); all I/O happens in [`crate::tasks`].

use std::future::Future;
use std::sync::mpsc::{Receiver, Sender};

use eframe::egui;

use api::{AccessToken, AuthContext};

use crate::config::{self, AppPaths, Config};
use crate::secrets;
use crate::session::{AppEvent, ConnectForm, ConnectedView, Screen, UiAction};
use crate::tasks;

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
        };
        if let Some(server) = app.config.server_url.clone() {
            app.spawn(tasks::restore(server, app.base_auth()));
        } else {
            app.screen = Screen::Connect(app.fresh_form());
        }
        app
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

    /// A login form prefilled with the last server/user, if any.
    fn fresh_form(&self) -> ConnectForm {
        ConnectForm {
            server: self.config.server_url.clone().unwrap_or_default(),
            username: self.config.user_name.clone().unwrap_or_default(),
            password: String::new(),
            error: None,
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
        if let Err(error) = secrets::delete_token() {
            tracing::warn!(%error, "couldn't clear the stored token on logout");
        }
        self.screen = Screen::Connect(self.fresh_form());
    }

    fn handle_event(&mut self, event: AppEvent) {
        match event {
            AppEvent::Connected {
                server_url,
                user_id,
                user_name,
                token,
            } => self.on_connected(server_url, user_id, user_name, &token),
            AppEvent::LoginFailed(message) => {
                let mut form = self.fresh_form();
                form.error = Some(message);
                self.screen = Screen::Connect(form);
            }
            AppEvent::RestoreFailed => {
                self.screen = Screen::Connect(self.fresh_form());
            }
        }
    }

    fn on_connected(
        &mut self,
        server_url: String,
        user_id: String,
        user_name: String,
        token: &AccessToken,
    ) {
        // Persist the non-secret metadata + the token. Best-effort: a persistence
        // failure is logged but must not drop the working in-memory session.
        self.config.server_url = Some(server_url.clone());
        self.config.user_id = Some(user_id);
        self.config.user_name = Some(user_name.clone());
        if let Err(error) = self.config.save(&self.paths.config_file) {
            tracing::error!(%error, "failed to save config");
        }
        if let Err(error) = secrets::store_token(token) {
            tracing::error!(%error, "failed to store the access token");
        }
        self.screen = Screen::Connected(ConnectedView {
            user_name,
            server_url,
        });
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
            Screen::Connected(view) => connected_view(ui, view),
        };

        match action {
            UiAction::Connect => self.start_login(),
            UiAction::Logout => self.logout(),
            UiAction::None => {}
        }
    }
}

fn connect_view(ui: &mut egui::Ui, form: &mut ConnectForm) -> UiAction {
    let mut action = UiAction::None;
    ui.vertical_centered(|ui| {
        ui.add_space(36.0);
        ui.heading("Connect to Jellyfin");
    });
    ui.add_space(16.0);
    egui::Grid::new("login_form")
        .num_columns(2)
        .spacing([8.0, 8.0])
        .show(ui, |ui| {
            ui.label("Server");
            ui.text_edit_singleline(&mut form.server);
            ui.end_row();
            ui.label("Username");
            ui.text_edit_singleline(&mut form.username);
            ui.end_row();
            ui.label("Password");
            ui.add(egui::TextEdit::singleline(&mut form.password).password(true));
            ui.end_row();
        });
    ui.add_space(12.0);
    if ui.button("Connect").clicked() {
        action = UiAction::Connect;
    }
    if let Some(error) = &form.error {
        ui.add_space(8.0);
        let color = ui.visuals().error_fg_color;
        ui.colored_label(color, error);
    }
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

fn connected_view(ui: &mut egui::Ui, view: &ConnectedView) -> UiAction {
    let mut action = UiAction::None;
    ui.vertical_centered(|ui| {
        ui.add_space(36.0);
        ui.heading(format!("Connected as {}", view.user_name));
        ui.add_space(4.0);
        ui.label(format!("on {}", view.server_url));
        ui.add_space(16.0);
        if ui.button("Log out").clicked() {
            action = UiAction::Logout;
        }
    });
    action
}
