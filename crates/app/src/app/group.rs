//! The app's side of watch together: what the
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
/// The groups are asked for again this long after leaving one.
const LIST_AFTER_LEAVE: Duration = Duration::from_millis(800);

pub(crate) use crate::together_ui::Ask;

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
        self.group_view = self.group_view();
        self.shell.set_group(self.group_view.clone());
        self.away_bar = self.away_bar(ctx);
        if let Some(wait) = self.together.wake_in() {
            ctx.request_repaint_after(wait);
        }
    }

    /// Carries out the machine's orders.
    pub(super) fn group_run(&mut self, out: Vec<Output>) {
        for output in out {
            match output {
                Output::Player(player) => self.group_player(player),
                Output::Server(request) => self.group_request(request),
            }
        }
    }

    fn group_player(&mut self, player: Player) {
        // The speed nudges that keep a group in step come every few
        // seconds: only with `RUST_LOG=debug`.
        if matches!(player, Player::Speed(_)) {
            tracing::debug!(?player, "together: player");
        } else {
            tracing::info!(?player, "together: player");
        }
        match player {
            Player::Load { item_id, .. }
                if matches!(&self.screen, Screen::Connected(view)
                    if view.playing.as_ref().is_some_and(|p| p.item_id == item_id))
                    && crate::player::video_ready()
                    // Only a group started over this film. One joined
                    // (it plays, is paused or waits) is copied, not
                    // kept playing: loaded and held where the group is.
                    && self.together.status().is_some_and(|status| {
                        status.state == api::syncplay::GroupState::Idle
                    }) =>
            {
                // Already here, paused where the group starts it (a group
                // started over it): not loaded again. Its first frame is
                // here already, so the next frame reports it loaded. And
                // the group stays paused until someone presses play: the
                // server would otherwise start it as soon as all are ready.
                self.group_request(Request::Pause);
            }
            Player::Load { item_id, start, .. } => {
                // The group's item, where the group is, paused until the
                // group starts.
                #[allow(clippy::cast_precision_loss, reason = "a position in ms")]
                crate::about::play_from(&self.egui_ctx, &item_id, start as f64 / 1_000.0);
                self.hold_paused = true;
                let title = self.title_of(&item_id);
                // Out of the card it was played from here, held full window
                // meanwhile; straight in when the player is already open;
                // else out of the middle of the window. Never a card grown
                // under an open player: the pages (and the card) aren't drawn
                // then, so it froze halfway and played the film once the
                // player closed, after the group was left.
                let player_open = matches!(&self.screen,
                    Screen::Connected(view) if view.playing.is_some());
                if player_open || crate::home::zoom::waiting_for_player(&self.egui_ctx) {
                    self.play_here(item_id, title);
                } else {
                    let card = self.card_of(&item_id, &title);
                    crate::home::zoom::grow_into_player(&self.egui_ctx, &card);
                }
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
                crate::together_ui::close_popovers(&self.egui_ctx);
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
            // A bad line on purpose (`dev_net`): lost, or late.
            if crate::dev_net::dropped() {
                tracing::info!(
                    ?request,
                    "together: a request dropped on purpose (dev menu)"
                );
                return;
            }
            tokio::time::sleep(crate::dev_net::delay()).await;
            for attempt in 0..2 {
                let result = match &request {
                    Request::Pause => client.syncplay_pause().await,
                    Request::Unpause => client.syncplay_unpause().await,
                    Request::Seek(ms) => client.syncplay_seek(*ms).await,
                    Request::Ready(report) => client.syncplay_ready(report).await,
                    Request::Buffering(report) => client.syncplay_buffering(report).await,
                    Request::Join(id) => client.syncplay_join(id).await,
                    Request::Leave => client.syncplay_leave().await,
                    Request::IgnoreWait(ignore) => client.syncplay_ignore_wait(*ignore).await,
                    Request::Stop => client.syncplay_stop().await,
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
            // Closing the film closes it here only: the group goes on, and
            // the group's menu offers to go back to it.
            Act::Close => {
                self.group_step(Input::Away);
                crate::together_ui::close_popovers(&self.egui_ctx);
                false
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
        // Where the user asked to start (a chapter on the card, Start over),
        // else where they left off.
        let start_ms = crate::about::take_start(&self.egui_ctx, item_id).unwrap_or_else(|| {
            match self.details.get(item_id) {
                Some(crate::detail::State::Ready(found)) => found.about.resume.unwrap_or(0.0),
                _ => 0.0,
            }
        });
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
                let name = self.config.active_account().map_or_else(
                    || "Watch together".to_owned(),
                    |a| format!("{}'s group", a.user_name),
                );
                // A film playing becomes the group's, from where it is. It
                // is paused there first, and the group starts it from that
                // spot: playing on while the group set itself up ended in
                // a jump when the group's start came, which was never quite
                // where the film had got to.
                let playing = match &self.screen {
                    Screen::Connected(view) => view.playing.as_ref().map(|p| p.item_id.clone()),
                    _ => None,
                };
                if playing.is_some() {
                    crate::player::set_paused(true);
                }
                drop(self.runtime.spawn(async move {
                    if let Err(error) = client.syncplay_new(&name).await {
                        tracing::warn!(%error, "together: couldn't start a group");
                        return;
                    }
                    #[allow(clippy::cast_possible_truncation, reason = "a position in ms")]
                    let at = crate::player::playback().map_or(0, |(playback, _)| {
                        (playback.position * 1_000.0).round() as i64
                    });
                    if let Some(item) = playing
                        && let Err(error) = client.syncplay_set_queue(&[item], 0, at).await
                    {
                        tracing::warn!(%error, "together: couldn't make the film the group's");
                    }
                }));
            }
            Ask::Join(id) => self.group_request(Request::Join(id)),
            Ask::Leave => {
                self.group_step(Input::Leave);
                // The list as it was had us in it: asked again once the
                // server has us out (the group, or we
                // in it, still showed).
                self.groups.clear();
                self.list_groups(client, LIST_AFTER_LEAVE);
            }
            Ask::List => self.list_groups(client, Duration::ZERO),
        }
    }

    /// The server's groups, after `after`, into `self.groups`.
    fn list_groups(&self, client: api::Client, after: Duration) {
        let sink = crate::session::Sink {
            events: self.events_tx.clone(),
            ctx: self.egui_ctx.clone(),
        };
        drop(self.runtime.spawn(async move {
            tokio::time::sleep(after).await;
            match client.syncplay_list().await {
                Ok(groups) => sink.send(AppEvent::Groups(groups)),
                Err(error) => tracing::warn!(%error, "together: couldn't list the groups"),
            }
        }));
    }
}

/// The notice about the group, if there is one worth showing: what is
/// being waited for, or what just happened (for three seconds).
pub(crate) fn status_line(
    status: &crate::together::machine::Status,
    now: i64,
) -> Option<crate::notice::Notice> {
    use crate::widgets::icon::lucide;
    let notice = |icon: char, words: String| Some(crate::notice::Notice { icon, words });
    if status.waiting_long {
        return notice(
            lucide::HOURGLASS,
            "Someone is taking a while · press play to go on without them".to_owned(),
        );
    }
    if let Some(at) = status.starting_at
        && at > now
    {
        return notice(lucide::PLAY, "Starting…".to_owned());
    }
    if status.getting_ready {
        return notice(lucide::LOADER, "Getting ready…".to_owned());
    }
    if status.state == api::syncplay::GroupState::Waiting {
        return notice(lucide::HOURGLASS, "Waiting for everyone…".to_owned());
    }
    let (event, at) = status.last_event.as_ref()?;
    if now - at > 3_000 {
        return None;
    }
    match event {
        Event::Paused => notice(lucide::PAUSE, "Paused".to_owned()),
        Event::Resumed => notice(lucide::PLAY, "Playing".to_owned()),
        Event::Jumped(ms) => notice(
            lucide::FAST_FORWARD,
            format!("Jumped to {}", clock_time(*ms)),
        ),
        Event::Joined(name) => notice(lucide::USER_PLUS, format!("{name} joined")),
        Event::Left(name) => notice(lucide::USER_MINUS, format!("{name} left")),
    }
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
    /// The notice to show at the top (`notice.rs`): a message from the
    /// server first, then the group's.
    pub(super) fn current_notice(&self, ctx: &egui::Context) -> Option<crate::notice::Notice> {
        if let Some(message) = &self.message {
            let now = std::time::Instant::now();
            if now < message.until {
                ctx.request_repaint_after(message.until - now);
                let words = if message.text.is_empty() {
                    message.title.clone()
                } else {
                    format!("{} · {}", message.title, message.text)
                };
                return Some(crate::notice::Notice {
                    icon: message.icon,
                    words,
                });
            }
        }
        if let Some(notice) = self.update_notice_now(ctx) {
            return Some(notice);
        }
        if let Some(server) = &self.offline {
            return Some(crate::notice::Notice {
                icon: crate::widgets::icon::lucide::WIFI_OFF,
                words: format!("Can't reach {server} · Reconnecting…"),
            });
        }
        let status = self.together.status()?;
        // The connection is gone: still in the group here, back in it
        // once the connection is (`Input::Reconnected`).
        if self.server_lost {
            return Some(crate::notice::Notice {
                icon: crate::widgets::icon::lucide::WIFI_OFF,
                words: "Reconnecting…".to_owned(),
            });
        }
        let notice = status_line(&status, self.together.server_now());
        if notice.is_some() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        notice
    }
}

impl KoiApp {
    /// The updater's notice: what Check now found, or a release found on
    /// start, for a few seconds. Only the answer: while it looks, the row
    /// in Settings has the spinner, and a notice that changed its words
    /// halfway read as two.
    fn update_notice_now(&self, ctx: &egui::Context) -> Option<crate::notice::Notice> {
        use crate::update::Status;
        use crate::widgets::icon::lucide;
        const ANSWER_FOR: f64 = 4.0;
        let (_, answered) = self.update_notice?;
        let at = answered?;
        let now = ctx.input(|i| i.time);
        if now - at >= ANSWER_FOR {
            return None;
        }
        ctx.request_repaint_after(Duration::from_secs_f64(ANSWER_FOR - (now - at)));
        let view = self.updater.view(now);
        let (icon, words) = match view.status {
            Status::Checking | Status::Unchecked => return None,
            Status::UpToDate => (lucide::CIRCLE_CHECK, "Koi is up to date".to_owned()),
            Status::Available => (
                lucide::DOWNLOAD,
                view.found.map_or_else(
                    || "An update is available".to_owned(),
                    |found| format!("Koi {} is available", found.version),
                ),
            ),
            Status::Unreachable => (lucide::WIFI_OFF, "Couldn't reach GitHub".to_owned()),
            Status::Off => (
                lucide::INFO,
                "Dev builds don't update by themselves".to_owned(),
            ),
        };
        Some(crate::notice::Notice { icon, words })
    }

    /// Watch together as the screen shows it: the group and its members
    /// with their pictures and states, or the server's groups.
    pub(super) fn group_view(&mut self) -> crate::together_ui::GroupView {
        use crate::together_ui::{GroupView, Joinable, Member, State};
        let status = self.together.status();
        let mut names: Vec<String> = match &status {
            Some(status) => status.members.clone(),
            None => self.groups.iter().flat_map(|g| g.members.clone()).collect(),
        };
        names.sort();
        names.dedup();
        self.want_faces(&names);
        let picture =
            |faces: &mut std::collections::HashMap<String, crate::splash::avatar::Avatar>,
             name: &str,
             ctx: &egui::Context| {
                faces.get_mut(name).and_then(|face| {
                    let _ = face.take_in(ctx);
                    face.picture()
                })
            };
        let ctx = self.egui_ctx.clone();
        let me = self
            .config
            .active_account()
            .map_or_default(|a| a.user_name.clone());
        let Some(status) = status else {
            let joinable = self
                .groups
                .iter()
                .map(|group| Joinable {
                    id: group.id.clone(),
                    name: group.name.clone(),
                    members: group
                        .members
                        .iter()
                        .map(|name| Member {
                            name: name.clone(),
                            picture: picture(&mut self.faces, name, &ctx),
                            state: State::Playing,
                        })
                        .collect(),
                })
                .collect();
            return GroupView {
                group: None,
                joinable,
            };
        };
        let group_state = match status.state {
            api::syncplay::GroupState::Playing => State::Playing,
            api::syncplay::GroupState::Waiting => State::Waiting,
            api::syncplay::GroupState::Paused | api::syncplay::GroupState::Idle => State::Paused,
        };
        // Ours is known exactly; the others only as the group is. While
        // the group waits for us, they are the ready ones (the badge
        // showed the other one stalling).
        let ours_holds = status.getting_ready || status.stalled;
        let waiting = status.state == api::syncplay::GroupState::Waiting;
        let mine = if status.away {
            // Not watching: the film was closed here.
            State::Paused
        } else if ours_holds {
            State::Loading
        } else if waiting {
            State::Ready
        } else {
            group_state
        };
        let others = if waiting && ours_holds {
            State::Ready
        } else {
            group_state
        };
        let members = status
            .members
            .iter()
            .map(|name| Member {
                name: name.clone(),
                picture: picture(&mut self.faces, name, &ctx),
                state: if *name == me { mine } else { others },
            })
            .collect();
        GroupView {
            group: Some((status.name.clone(), members)),
            joinable: Vec::new(),
        }
    }

    /// The bar at the foot while the group's film plays on without us
    /// (`together_bar.rs`): its details, and where the group is.
    fn away_bar(&mut self, ctx: &egui::Context) -> Option<crate::together_bar::Away> {
        let status = self.together.status()?;
        if !status.away {
            return None;
        }
        let item_id = status.item_id.clone()?;
        let card = match self.details.get(&item_id) {
            Some(crate::detail::State::Ready(found)) => Some(found.card.clone()),
            Some(_) => None,
            None => {
                self.load_item(item_id.clone());
                None
            }
        };
        let poster = card.as_ref().and_then(|card| {
            let key = crate::images::ImageKey::new(&card.art_id, api::ImageType::Primary, 120);
            if let Some(texture) = self.images.texture(&key) {
                Some(texture.id())
            } else {
                if let Some(tag) = card.image_tag.clone() {
                    crate::images::ImageStore::want(ctx, [(key, Some(tag))]);
                }
                None
            }
        });
        let members = self
            .group_view
            .group
            .as_ref()
            .map_or_default(|(_, members)| members.clone());
        Some(crate::together_bar::Away {
            title: card
                .as_ref()
                .map_or_else(|| "The group's film".to_owned(), |card| card.title.clone()),
            group: status.name.clone(),
            position: status.position,
            length: card
                .as_ref()
                .and_then(|card| card.runtime_minutes)
                .map(|minutes| i64::from(minutes) * 60_000),
            playing: status.state == api::syncplay::GroupState::Playing,
            poster,
            members,
        })
    }

    /// Starts loading the pictures of `names` not loaded yet: the server's
    /// users are looked up once, for their ids and picture tags.
    fn want_faces(&mut self, names: &[String]) {
        let missing: Vec<&String> = names
            .iter()
            .filter(|n| !self.faces.contains_key(*n))
            .collect();
        if missing.is_empty() {
            return;
        }
        if self.people.is_empty() {
            if !self.people_asked
                && let Some(client) = self.client.clone()
            {
                self.people_asked = true;
                let sink = crate::session::Sink {
                    events: self.events_tx.clone(),
                    ctx: self.egui_ctx.clone(),
                };
                drop(self.runtime.spawn(async move {
                    match client.users().await {
                        Ok(users) => sink.send(AppEvent::People(users)),
                        Err(error) => {
                            tracing::warn!(%error, "together: couldn't look the users up");
                        }
                    }
                }));
            }
            return;
        }
        for name in missing {
            let face = match self.people.get(name) {
                Some((id, tag)) => crate::splash::avatar::Avatar::load(
                    &self.runtime,
                    &self.paths.shared_cache_dir,
                    self.client.as_ref(),
                    id,
                    tag.as_deref(),
                    &self.egui_ctx,
                ),
                None => crate::splash::avatar::Avatar::default(),
            };
            self.faces.insert(name.clone(), face);
        }
    }
}
