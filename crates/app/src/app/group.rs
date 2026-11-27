//! The app's side of watch together (features/0010, phase 3): what the
//! group machine orders is carried out here — the player at once, the
//! server's requests on the runtime — and in a group the player's controls
//! and Play go through the group instead of straight to mpv.

use std::time::Duration;

use eframe::egui;

use super::{KoiApp, Screen};
use crate::session::AppEvent;
use crate::together::machine::{Event, Input, Output, Player, Request};

/// A request that failed is tried once more after this.
const RETRY: Duration = Duration::from_millis(500);

/// What the watch-together dialog asks for.
#[derive(Debug, Clone)]
pub(crate) enum Ask {
    /// Start a group, and join it.
    Start,
    Join(String),
    Leave,
    /// The server's groups, for the dialog's list.
    List,
}

impl KoiApp {
    /// Hands `input` to the group machine and carries out what it orders.
    pub(super) fn group_step(&mut self, input: Input) {
        let out = self.together.step(input);
        self.group_run(out);
    }

    /// Each frame: what the player did, for the machine; and a wake-up for
    /// when the machine next needs one.
    pub(super) fn group_frame(&mut self, ctx: &egui::Context) {
        let out = self.together.watch_player();
        self.group_run(out);
        if let Some(wait) = self.together.wake_in() {
            ctx.request_repaint_after(wait);
        }
    }

    /// Carries out the machine's orders.
    fn group_run(&mut self, out: Vec<Output>) {
        for output in out {
            match output {
                Output::Player(player) => self.group_player(player),
                Output::Server(request) => self.group_request(request),
            }
        }
    }

    fn group_player(&mut self, player: Player) {
        match player {
            Player::Load { item_id, start, .. } => {
                // The group's item, where the group is, paused until the
                // group starts.
                #[allow(clippy::cast_precision_loss, reason = "a position in ms")]
                crate::about::play_from(&self.egui_ctx, &item_id, start as f64 / 1_000.0);
                self.hold_paused = true;
                let title = self.title_of(&item_id);
                self.play_here(item_id, title);
            }
            Player::Pause => crate::player::set_paused(true),
            Player::Play => crate::player::set_paused(false),
            Player::Seek { to, seek } => {
                #[allow(clippy::cast_precision_loss, reason = "a position in ms")]
                let number = crate::player::seek(to as f64 / 1_000.0, true);
                self.together.seek_started(seek, number);
            }
            Player::Speed(speed) => crate::player::set_speed(speed),
            Player::Stop => {
                crate::player::stop();
                if let Screen::Connected(view) = &mut self.screen {
                    view.playing = None;
                }
            }
        }
    }

    /// The item's title, if its details are here.
    fn title_of(&self, item_id: &str) -> String {
        match self.details.get(item_id) {
            Some(crate::detail::State::Ready(found)) => found.card.title.clone(),
            _ => String::new(),
        }
    }

    /// Sends a request for the group, trying once more if it fails. The
    /// outcome comes back over the server's socket.
    fn group_request(&self, request: Request) {
        let Some(client) = self.client.clone() else {
            return;
        };
        drop(self.runtime.spawn(async move {
            for attempt in 0..2 {
                let result = match &request {
                    Request::Pause => client.syncplay_pause().await,
                    Request::Unpause => client.syncplay_unpause().await,
                    Request::Seek(ms) => client.syncplay_seek(*ms).await,
                    Request::Ready(report) => client.syncplay_ready(report).await,
                    Request::Buffering(report) => client.syncplay_buffering(report).await,
                    Request::Join(id) => client.syncplay_join(id).await,
                    Request::Leave => client.syncplay_leave().await,
                };
                match result {
                    Ok(()) => return,
                    Err(error) => {
                        tracing::warn!(%error, ?request, attempt, "together: a request failed");
                        tokio::time::sleep(RETRY).await;
                    }
                }
            }
        }));
    }

    /// What the server said about the group, and its clock.
    pub(super) fn group_event(&mut self, event: crate::server_events::Event) {
        use crate::server_events::Event as Server;
        match event {
            Server::SyncPlayCommand(command) => self.group_step(Input::Command(command)),
            Server::SyncPlayUpdate(update) => self.group_step(Input::Update(update)),
            Server::Clock {
                sent,
                received,
                server,
            } => {
                if let Some(ping) = self.together.clock_sample(sent, received, server)
                    && let Some(client) = self.client.clone()
                {
                    drop(self.runtime.spawn(async move {
                        let _ = client.syncplay_ping(ping).await;
                    }));
                }
            }
            _ => {}
        }
    }

    /// In a group, the player's pause and jumps go to the group. Returns
    /// whether it took `act`.
    pub(super) fn group_act(&mut self, act: &crate::player_screen::Act) -> bool {
        use crate::player_screen::Act;
        if !self.together.in_group() {
            return false;
        }
        match act {
            Act::Pause => {
                let paused = crate::player::playback().is_none_or(|(_, paused)| paused);
                self.group_step(if paused { Input::Play } else { Input::Pause });
                true
            }
            Act::Seek { to, .. } => {
                #[allow(clippy::cast_possible_truncation, reason = "a position in ms")]
                let ms = (to * 1_000.0).round() as i64;
                self.group_step(Input::Seek(ms));
                true
            }
            _ => false,
        }
    }

    /// In a group, playing something plays it for the whole group: it
    /// becomes the group's queue, and the server's queue update loads it
    /// everywhere, here included. Returns whether it did.
    pub(super) fn group_play(&mut self, item_id: &str) -> bool {
        if !self.together.in_group() {
            return false;
        }
        let Some(client) = self.client.clone() else {
            return false;
        };
        let start_ms = match self.details.get(item_id) {
            Some(crate::detail::State::Ready(found)) => found.about.resume.unwrap_or(0.0),
            _ => 0.0,
        };
        #[allow(clippy::cast_possible_truncation, reason = "a position in ms")]
        let start_ms = (start_ms * 1_000.0).round() as i64;
        let item = item_id.to_owned();
        drop(self.runtime.spawn(async move {
            if let Err(error) = client.syncplay_set_queue(&[item], 0, start_ms).await {
                tracing::warn!(%error, "together: couldn't set the group's queue");
            }
        }));
        true
    }

    /// Carries out what the watch-together dialog asks.
    pub(super) fn group_ask(&mut self, ask: Ask) {
        let Some(client) = self.client.clone() else {
            return;
        };
        match ask {
            Ask::Start => {
                let name = self
                    .config
                    .active_account()
                    .map_or_else(|| "Watch together".to_owned(), |a| format!("{}'s group", a.user_name));
                drop(self.runtime.spawn(async move {
                    if let Err(error) = client.syncplay_new(&name).await {
                        tracing::warn!(%error, "together: couldn't start a group");
                    }
                }));
            }
            Ask::Join(id) => self.group_request(Request::Join(id)),
            Ask::Leave => self.group_step(Input::Leave),
            Ask::List => {
                let sink = crate::session::Sink {
                    events: self.events_tx.clone(),
                    ctx: self.egui_ctx.clone(),
                };
                drop(self.runtime.spawn(async move {
                    match client.syncplay_list().await {
                        Ok(groups) => sink.send(AppEvent::Groups(groups)),
                        Err(error) => tracing::warn!(%error, "together: couldn't list the groups"),
                    }
                }));
            }
        }
    }
}

/// A line about the group for the player, if there is one worth showing:
/// what is being waited for, or what just happened.
pub(crate) fn status_line(status: &crate::together::machine::Status, now: i64) -> Option<String> {
    if status.waiting_long {
        return Some("Someone is taking a while · press play to go on without them".to_owned());
    }
    if let Some(at) = status.starting_at
        && at > now
    {
        return Some("Starting…".to_owned());
    }
    if status.getting_ready {
        return Some("Getting ready…".to_owned());
    }
    if status.state == api::syncplay::GroupState::Waiting {
        return Some("Waiting for everyone…".to_owned());
    }
    let (event, at) = status.last_event.as_ref()?;
    if now - at > 3_000 {
        return None;
    }
    Some(match event {
        Event::Paused => "Paused".to_owned(),
        Event::Resumed => "Playing".to_owned(),
        Event::Jumped(ms) => format!("Jumped to {}", clock_time(*ms)),
        Event::Joined(name) => format!("{name} joined"),
        Event::Left(name) => format!("{name} left"),
    })
}

fn clock_time(ms: i64) -> String {
    let s = ms.max(0) / 1_000;
    if s >= 3_600 {
        format!("{}:{:02}:{:02}", s / 3_600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

impl KoiApp {
    /// The watch-together dialog (a first, plain one; phase 4 gives it a
    /// place in the bar): start a group or join one of the server's; in a
    /// group, who is in it, and leave.
    pub(super) fn together_dialog(&mut self, ui: &egui::Ui) {
        use crate::ui::components::{Button, ButtonKind, Dialog};
        use crate::ui::tokens::{Size, space};
        let status = self.together.status();
        let groups = &self.groups;
        let rows = status.as_ref().map_or(groups.len() + 1, |status| status.members.len() + 2);
        #[allow(clippy::cast_precision_loss, reason = "a handful of rows")]
        let height = rows as f32 * (Size::Medium.height() + space::S);
        let message = match &status {
            Some(status) => format!("You're in {}.", status.name),
            None => "Start a group, or join one. Whatever anyone in it plays, plays for everyone.".to_owned(),
        };
        let buttons = [("Close", ButtonKind::Plain)];
        let mut ask = None;
        let _ = Dialog::new("Watch together")
            .message(&message)
            .buttons(&buttons)
            .show_with(ui, &mut self.together_open, height, |ui| {
                if let Some(status) = &status {
                    for member in &status.members {
                        ui.label(egui::RichText::new(member).size(15.0));
                    }
                    ui.add_space(space::S);
                    if ui.add(Button::new("Leave the group").size(Size::Medium)).clicked() {
                        ask = Some(Ask::Leave);
                    }
                } else {
                    if ui
                        .add(Button::new("Start a group").kind(ButtonKind::Prominent).size(Size::Medium))
                        .clicked()
                    {
                        ask = Some(Ask::Start);
                    }
                    for group in groups {
                        ui.horizontal(|ui| {
                            let label = format!("{} · {}", group.name, group.members.join(", "));
                            ui.label(egui::RichText::new(label).size(15.0));
                            if ui.add(Button::new("Join").size(Size::Small)).clicked() {
                                ask = Some(Ask::Join(group.id.clone()));
                            }
                        });
                    }
                }
            });
        if let Some(ask) = ask {
            self.group_ask(ask);
        }
    }

    /// Over the player, in a group: what is being waited for, or what just
    /// happened.
    pub(super) fn group_status(&self, ui: &egui::Ui) {
        let Screen::Connected(view) = &self.screen else {
            return;
        };
        if view.playing.is_none() {
            return;
        }
        let Some(status) = self.together.status() else {
            return;
        };
        let Some(line) = status_line(&status, self.together.server_now()) else {
            return;
        };
        let ctx = ui.ctx();
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::unique("together-status"),
        ));
        let top = ctx.content_rect().center_top() + egui::vec2(0.0, 24.0);
        let font = crate::ui::tokens::text::body();
        let galley = painter.layout_no_wrap(line, font, crate::ui::tokens::color::TEXT);
        let pill = egui::Rect::from_center_size(
            top + egui::vec2(0.0, galley.size().y * 0.5 + 8.0),
            galley.size() + egui::vec2(28.0, 16.0),
        );
        painter.rect_filled(pill, pill.height() * 0.5, egui::Color32::from_black_alpha(170));
        painter.galley(
            pill.center() - galley.size() * 0.5,
            galley,
            crate::ui::tokens::color::TEXT,
        );
        ctx.request_repaint_after(Duration::from_millis(250));
    }
}
