//! The app shell (features/0012, 0013): the frame the browsable pages live
//! in.
//!
//! - **The menu** — the tab bar that opens into a sidebar
//!   ([`TabBar`]), built from the user's own libraries (`GET /UserViews`):
//!   Home, then every library. The bar shows as many as fit; the sidebar
//!   lists them all.
//! - **Search** — a button at the top right that grows into the quick
//!   switcher in the middle of the window ([`switcher`]).
//! - **The account menu** — the user's avatar beside it ([`account`]):
//!   settings, switching server or user, signing out.
//! - **A back history** — an item's page, or the settings, opened on top
//!   of a tab's page ([`nav::Route`]). Back is the page's button, Escape,
//!   Alt+Left or the mouse's back button; choosing a tab clears it.
//!
//! The caller draws the page, in the area the shell leaves free, through
//! [`Shell::show`]'s closure, and acts on the [`Action`] it returns.

pub(crate) mod account;
pub(crate) mod nav;
pub(crate) mod refine;
pub(crate) mod results;
pub(crate) mod search_page;
pub(crate) mod settings;
pub(crate) mod switcher;

use eframe::egui::{self, Align2, Key, Modifiers, PointerButton, UiBuilder, Vec2, pos2};

use crate::config::{Prefs, SearchButton};
use crate::splash::avatar::Avatar;
use crate::ui::components::tab_bar as bar;
use crate::ui::components::toolbar::GlassGroup;
use crate::ui::components::{IconButton, TabBar};
use crate::ui::label;
use crate::ui::material::{CAPSULE, Glass, Liquid};
use crate::ui::tokens::{color, space, tab_bar, text, toolbar};
use crate::widgets::icon;

pub(crate) use nav::{Library, Page, Route};

/// The menu's name, for accessibility and tests.
pub(crate) const MENU_LABEL: &str = "Main";

/// Leaving the signed-in account, as the account menu asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Leave {
    /// Signing out of this account only (features/0021).
    SignOut,
}

/// A mark the user can put on an item, or take off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mark {
    Watched,
    Favourite,
}

/// What the shell asks the app to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Leave(Leave),
    /// Open the accounts dialog (features/0021).
    Accounts,
    /// Something asked of watch together, from its popover
    /// (features/0010).
    Group(crate::together_ui::Ask),
    /// Open another Koi window, as another account (dev builds).
    NewWindow,
    /// Run this search and hand the answer to [`Shell::search_answer`].
    Search(results::Request),
    /// The settings were changed: keep them.
    Prefs(Prefs),
    /// The libraries in the top navigation were reordered: keep the order.
    NavOrder(Vec<String>),
    /// Measure or clear what Koi keeps on the disk (Settings → Storage).
    Storage(crate::storage::Ask),
    /// The libraries left out of the top navigation changed: keep them.
    HiddenLibraries(Vec<String>),
    /// Show the welcome tour again (Settings → About, features/0023).
    Tour,
    /// Run the first-run setup again (Settings → About).
    Setup,
    /// Look for an update now (Settings → Updates).
    CheckUpdates,
    /// Download and install the update that was found (Settings →
    /// Updates).
    InstallUpdate,
    /// Open the release's page in the browser: its notes, or the portable
    /// zip.
    OpenLink(String),
    /// Open the folder of Koi's log (Settings → About).
    OpenLogs,
    /// Ask the server what this kind can be filtered by, and hand the
    /// answer to [`Shell::search_options`].
    SearchOptions(results::Filter),
    /// Open this item's detail card, over the page (a search result, with
    /// the setting at the card).
    OpenCard {
        id: String,
        title: String,
    },
    /// Play this item (from a result's right-click menu).
    Play {
        id: String,
        title: String,
    },
    /// Put `mark` on the item `id` (`on`), or take it off — on the server.
    Mark {
        id: String,
        mark: Mark,
        on: bool,
    },
}

/// What the back history did to the detail card, for the app to carry out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CardChange {
    /// Open this card again (Forward, or Back to where it was open).
    Open(nav::Card),
    /// Close the card that is open (Back from it).
    Close,
}

/// The shell's state: where the user is, and what its controls are doing.
#[derive(Debug, Default)]
pub(crate) struct Shell {
    /// The current place in the menu: 0 is Home, `n` is library `n - 1`.
    place: usize,
    sidebar: bool,
    /// Pages gone to on top of the place's page, the last one showing.
    stack: Vec<Route>,
    /// Back and forward, through tabs and pages alike.
    history: nav::History,
    /// The detail card open over the page, as far as the history knows.
    card: Option<nav::Card>,
    /// A card the history went to or away from, for the app to open or
    /// close.
    card_change: Option<CardChange>,
    /// The settings' section last shown: Settings opens there again.
    settings_section: settings::Section,
    /// Settings → Storage was just gone to: measure again, as files come
    /// and go while Koi runs.
    measure_storage: bool,
    /// The libraries the navigation lists (those not hidden).
    libraries: Vec<Library>,
    /// Every library of the server, and the ids the user hid from the
    /// navigation (Settings → Browsing).
    all_libraries: Vec<Library>,
    hidden: Vec<String>,
    /// The order the user put them in (ids); the rest follow.
    order: Vec<String>,
    switcher: switcher::Switcher,
    /// The search page's state, kept while the app runs.
    search_page: search_page::SearchPage,
    avatar: Avatar,
    /// Keys and the mouse's back button are left alone: a dialog of the
    /// app's is open over the shell.
    quiet: bool,
    /// The user's choices: what the search button opens, and the rest the
    /// settings page shows.
    prefs: Prefs,
    /// What the updater knows now (Settings → Updates, the account menu).
    update: crate::update::View,
    /// The server and the user signed in to it (Settings → Server).
    server: settings::Server,
    /// Koi Enhanced on this server (Settings → Koi Enhanced).
    enhanced: crate::enhanced::Enhanced,
    /// What Koi keeps on the disk (Settings → Storage).
    storage: crate::storage::Usage,
    /// Watch together, as the popover shows it (features/0010).
    group: crate::together_ui::GroupView,
}

impl Shell {
    /// The libraries the menu lists, from the server. The current place
    /// stays on its library if that is still there.
    pub(crate) fn set_libraries(&mut self, libraries: Vec<Library>) {
        self.all_libraries = libraries;
        self.refilter();
    }

    /// The libraries the user left out of the navigation, by id.
    pub(crate) fn set_hidden(&mut self, hidden: Vec<String>) {
        if self.hidden != hidden {
            self.hidden = hidden;
            self.refilter();
        }
    }

    /// The order of the navigation's libraries, by id.
    pub(crate) fn set_order(&mut self, order: Vec<String>) {
        if self.order != order {
            self.order = order;
            self.refilter();
        }
    }

    /// Every library, in the order the user chose: the listed ones first,
    /// then the others as the server has them.
    fn ordered_all(&self) -> Vec<Library> {
        let mut all = self.all_libraries.clone();
        // A stable sort: those not listed keep the server's order, last.
        all.sort_by_key(|library| {
            self.order
                .iter()
                .position(|id| *id == library.id)
                .unwrap_or(usize::MAX)
        });
        all
    }

    /// The navigation's libraries: all but the hidden. The place stays on
    /// its library if that is still listed.
    fn refilter(&mut self) {
        let shown: Vec<Library> = self
            .ordered_all()
            .into_iter()
            .filter(|library| !self.hidden.contains(&library.id))
            .collect();
        self.place = nav::keep_place(&self.libraries, &shown, self.place);
        self.libraries = shown;
    }

    /// The signed-in user's picture, handed over — to the splash, when
    /// switching accounts, so it can show the face being left
    /// (features/0021).
    pub(crate) fn take_avatar(&mut self) -> Avatar {
        std::mem::take(&mut self.avatar)
    }

    /// The signed-in user's picture, on its way.
    pub(crate) fn set_avatar(&mut self, avatar: Avatar) {
        self.avatar = avatar;
    }

    /// Back to Home, everything closed and forgotten — on signing out.
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    /// While a dialog of the app's is open, the shell leaves the keyboard
    /// to it.
    /// The user's choices, from the config.
    /// What the settings page asked on this frame, if it was showing.
    fn settings_answer(&mut self, shown: Option<settings::Shown>) -> Option<Action> {
        let shown = shown?;
        if let Some(section) = shown.section {
            self.open_settings(section);
        }
        if std::mem::take(&mut self.measure_storage) {
            return Some(Action::Storage(crate::storage::Ask::Measure));
        }
        if let Some(url) = shown.link {
            return Some(Action::OpenLink(url));
        }
        if shown.accounts {
            return Some(Action::Accounts);
        }
        if let Some(ask) = shown.storage {
            return Some(Action::Storage(ask));
        }
        if let Some(order) = shown.order {
            self.set_order(order.clone());
            return Some(Action::NavOrder(order));
        }
        if let Some(hidden) = shown.hidden {
            self.set_hidden(hidden.clone());
            return Some(Action::HiddenLibraries(hidden));
        }
        if let Some(prefs) = shown.prefs {
            self.prefs = prefs;
            return Some(Action::Prefs(prefs));
        }
        [
            (shown.tour, Action::Tour),
            (shown.setup, Action::Setup),
            (shown.check_updates, Action::CheckUpdates),
            (shown.install_update, Action::InstallUpdate),
            (shown.open_logs, Action::OpenLogs),
        ]
        .into_iter()
        .find_map(|(asked, action)| asked.then_some(action))
    }

    /// What the updater knows now.
    pub(crate) fn set_update(&mut self, update: crate::update::View) {
        if self.update != update {
            self.update = update;
        }
    }

    /// The settings, at `section`. From another page it is a page on top;
    /// from another section of the settings it takes that one's place —
    /// a step in the history either way.
    pub(crate) fn open_settings(&mut self, section: settings::Section) {
        self.settings_section = section;
        self.measure_storage |= section == settings::Section::Storage;
        match self.stack.last_mut() {
            Some(Route::Settings(now)) if *now == section => {}
            Some(Route::Settings(_)) => {
                self.history.left(self.here());
                if let Some(top) = self.stack.last_mut() {
                    *top = Route::Settings(section);
                }
            }
            _ => self.open(Route::Settings(section)),
        }
    }

    /// The detail card showing over the page now (`home::zoom::seen`), for
    /// the history: a card opened is a step, a card closed by its own
    /// Close, Escape or a click outside is a step back (so Forward opens it
    /// again). While a card the app was asked to open is still loading, or
    /// one is on its way to the player or a page (`Seen::Changing`),
    /// nothing is decided.
    pub(crate) fn card_seen(&mut self, seen: crate::home::zoom::Seen) {
        use crate::home::zoom::Seen;
        if self.card_change.is_some() {
            return;
        }
        match seen {
            Seen::Changing => {}
            Seen::Open(card) if self.card.as_ref() == Some(&card) => {}
            Seen::Open(card) => {
                self.history.left(self.here());
                self.card = Some(card);
            }
            Seen::Closed if self.card.is_none() => {}
            Seen::Closed => {
                let without = nav::Location {
                    card: None,
                    ..self.here()
                };
                if self.history.behind() == Some(&without) {
                    let _ = self.history.back(self.here());
                }
                self.card = None;
            }
        }
    }

    /// A card the history went to (open it) or away from (close it), for
    /// the app to do.
    pub(crate) fn take_card_change(&mut self) -> Option<CardChange> {
        self.card_change.take()
    }

    /// What Koi keeps on the disk, as last measured.
    pub(crate) fn set_storage(&mut self, usage: &crate::storage::Usage) {
        if self.storage != *usage {
            self.storage = usage.clone();
        }
    }

    /// The server and who is signed in to it, for Settings → Server.
    pub(crate) fn set_server(&mut self, server: &settings::Server) {
        if self.server != *server {
            self.server = server.clone();
        }
    }

    /// What the server has said about Koi Enhanced.
    pub(crate) fn set_enhanced(&mut self, enhanced: &crate::enhanced::Enhanced) {
        if self.enhanced != *enhanced {
            self.enhanced = enhanced.clone();
        }
    }

    pub(crate) fn set_prefs(&mut self, prefs: Prefs) {
        self.prefs = prefs;
    }

    pub(crate) fn set_quiet(&mut self, quiet: bool) {
        self.quiet = quiet;
    }

    /// Goes to `route`, on top of the page showing. Going again to the page
    /// that is showing does nothing.
    pub(crate) fn open(&mut self, route: Route) {
        if self.stack.last() != Some(&route) {
            self.history.left(self.here());
            self.stack.push(route);
        }
    }

    /// Goes to the library `id`'s page — a step in the history, as choosing
    /// its tab is.
    pub(crate) fn go_to_library(&mut self, id: &str) {
        let Some(index) = self.libraries.iter().position(|library| library.id == id) else {
            // Left out of the navigation: its page, on top of the one
            // showing.
            if self.all_libraries.iter().any(|library| library.id == id) {
                self.open(Route::Library(id.to_owned()));
            }
            return;
        };
        let to = nav::Location {
            place: index + 1,
            stack: Vec::new(),
            card: None,
        };
        if to != self.here() {
            self.history.left(self.here());
            self.go(to);
        }
    }

    /// To Home, from wherever the user is — a step in the history (the
    /// welcome tour starts there, features/0023).
    pub(crate) fn go_home(&mut self) {
        let to = nav::Location {
            place: 0,
            stack: Vec::new(),
            card: None,
        };
        if to != self.here() {
            self.history.left(self.here());
            self.go(to);
        }
    }

    /// Back to where the user was before — a page, or another tab. Returns
    /// whether there was anywhere.
    pub(crate) fn back(&mut self) -> bool {
        let to = self.history.back(self.here());
        to.map(|to| self.go(to)).is_some()
    }

    /// Forward again, after going back. Returns whether there was anywhere.
    pub(crate) fn forward(&mut self) -> bool {
        let to = self.history.forward(self.here());
        to.map(|to| self.go(to)).is_some()
    }

    fn here(&self) -> nav::Location {
        nav::Location {
            place: self.place,
            stack: self.stack.clone(),
            card: self.card.clone(),
        }
    }

    /// Shows `to` — a place that has since gone from the menu is Home. A
    /// card it has, or doesn't, is opened or closed by the app
    /// ([`Self::take_card_change`]).
    fn go(&mut self, to: nav::Location) {
        self.place = if to.place <= self.libraries.len() {
            to.place
        } else {
            0
        };
        if let Some(Route::Settings(section)) = to.stack.last() {
            self.settings_section = *section;
            self.measure_storage |= *section == settings::Section::Storage;
        }
        self.stack = to.stack;
        if to.card != self.card {
            self.card_change = Some(to.card.clone().map_or(CardChange::Close, CardChange::Open));
            self.card = to.card;
        }
    }

    /// The item whose page is showing, if one is.
    pub(crate) fn item_showing(&self) -> Option<&str> {
        match self.stack.last() {
            Some(Route::Item { id, .. }) => Some(id),
            _ => None,
        }
    }

    /// What the server has to filter `filter`'s kind by, for the search
    /// page's filters.
    pub(crate) fn search_options(&mut self, filter: results::Filter, options: refine::Options) {
        self.search_page.set_options(filter, options);
    }

    /// The server's answer to a search the shell asked for — the switcher's
    /// or the search page's, as `scope` says.
    pub(crate) fn search_answer(
        &mut self,
        scope: results::Scope,
        attempt: u32,
        hits: Vec<results::Hit>,
    ) {
        match scope {
            results::Scope::Quick => self.switcher.answer(attempt, hits),
            results::Scope::Page(filter) => self.search_page.answer(filter, attempt, hits),
        }
    }

    /// Goes to the search page, for `query` (or the words it had).
    pub(crate) fn open_search(&mut self, query: Option<&str>) {
        self.search_page.start(query);
        self.open(Route::Search);
    }

    /// What a result asked for — from the switcher or the search page:
    /// opened here, or passed on to the app.
    fn acted(&mut self, chosen: results::Chosen, act: results::Act) -> Option<Action> {
        let results::Chosen { id, title } = chosen;
        match act {
            // As the setting says: the detail card over the page, or the
            // item's own page.
            results::Act::Open if self.prefs.item_view == crate::config::ItemView::Card => {
                Some(Action::OpenCard { id, title })
            }
            results::Act::Open => {
                self.open(Route::Item { id, title });
                None
            }
            results::Act::Play => Some(Action::Play { id, title }),
            results::Act::Watched(on) => Some(Action::Mark {
                id,
                mark: Mark::Watched,
                on,
            }),
            results::Act::Favourite(on) => Some(Action::Mark {
                id,
                mark: Mark::Favourite,
                on,
            }),
        }
    }

    /// What the search page asked for on this frame.
    fn search_page_asked(&mut self, shown: search_page::Shown) -> Option<Action> {
        if shown.back {
            self.back();
        }
        if let Some(request) = shown.request {
            return Some(Action::Search(request));
        }
        if let Some((chosen, act)) = shown.chosen
            && let Some(action) = self.acted(chosen, act)
        {
            return Some(action);
        }
        // Asked on a frame with nothing else to ask.
        let filter = shown.options?;
        self.search_page.options_asked(filter);
        Some(Action::SearchOptions(filter))
    }

    /// The toolbar at the top right, as the player's pills are: one piece
    /// of glass with watch together and the account plain on it, lit as
    /// one group. What each of them asked.
    fn toolbar(
        &mut self,
        ui: &mut egui::Ui,
        area: egui::Rect,
        user_name: &str,
        picture: Option<(egui::TextureId, Vec2)>,
    ) -> (account::Shown, Option<crate::together_ui::Ask>) {
        let ctx = ui.ctx().clone();
        let line = area.top() + tab_bar::MARGIN + tab_bar::HEIGHT * 0.5;
        let bar = egui::Rect::from_min_size(
            pos2(
                area.right() - tab_bar::MARGIN - Self::controls_width(),
                line - tab_bar::HEIGHT * 0.5,
            ),
            Vec2::new(Self::controls_width(), tab_bar::HEIGHT),
        );
        let light = ui.scope_id().with("shell-toolbar-light");
        let _ = Liquid::new(Glass::Regular)
            .radius(CAPSULE)
            .shadow(tab_bar::SHADOW)
            .paint(
                ui,
                ui.scope_id().with("shell-toolbar"),
                bar,
                &GlassGroup::glass_interaction(&ctx, light, bar),
            );
        let mut on = ui.new_child(UiBuilder::new().id_salt("shell-toolbar-on").max_rect(bar));
        on.multiply_opacity(bar::window_dim(&ctx));
        let group = GlassGroup::begin(&on, light);
        let step = TOOLBAR_BUTTON.height() + toolbar::GAP;
        let right = pos2(bar.right() - toolbar::PAD, line);
        let account = account::show(&mut on, right, user_name, picture, self.update.nudge());
        let together_right = right - Vec2::new(step, 0.0);
        tour_spots(&ctx, bar, [together_right, right]);
        let together = together_button(&mut on, together_right, &self.group);
        group.end(&on);
        (account, together)
    }

    /// The search button, plain and white on its own round glass just after
    /// the tab bar (or in the sidebar's trailing top corner), where the bar
    /// kept room for it (features/0034). The switcher draws the glass too,
    /// so it is the one piece that grows into the field. What it asked.
    fn search_button(
        &mut self,
        ui: &mut egui::Ui,
        images: &crate::images::ImageStore,
    ) -> switcher::Shown {
        let ctx = ui.ctx().clone();
        let Some(action) = bar::action_rect(&ctx, MENU_LABEL) else {
            return switcher::Shown::default();
        };
        crate::welcome::spot(&ctx, crate::welcome::Spot::Search, action.glass);
        // The glass is the bar's kind and is not dimmed; the magnifier on it
        // fades while it moves to the sidebar and dims with the window.
        let place = switcher::Place {
            button: action.button,
            glass: action.glass,
            fade: action.shown * bar::window_dim(&ctx),
        };
        self.switcher.show(ui, place, images)
    }

    /// How wide the toolbar at the top right is: watch together and the
    /// account, plain on one piece of glass. The bar keeps that clear at
    /// both ends.
    fn controls_width() -> f32 {
        2.0 * TOOLBAR_BUTTON.height() + toolbar::GAP + 2.0 * toolbar::PAD
    }

    /// Watch together as it is now, for the bar's button and its popover
    /// (features/0010).
    pub(crate) fn set_group(&mut self, group: crate::together_ui::GroupView) {
        self.group = group;
    }

    /// Back on Alt+Left or the mouse's back button, and on Escape (with
    /// nothing being typed into) from a page opened on a tab's; forward on
    /// Alt+Right or the mouse's forward button — when nothing else wants
    /// those keys.
    fn history_keys(&mut self, ui: &egui::Ui, menu_open: bool) {
        if self.quiet || menu_open || self.switcher.is_open() {
            return;
        }
        // A detail card open over the page takes its own Escape; the
        // mouse's buttons and Alt+arrows still step through the history,
        // which has the card in it.
        let card = crate::home::zoom::showing(ui.ctx());
        let typing = ui.ctx().memory(|m| m.focused().is_some());
        let on_a_page = !self.stack.is_empty() && !card;
        let (back, forward) = ui.input_mut(|i| {
            (
                i.pointer.button_pressed(PointerButton::Extra1)
                    || i.consume_key(Modifiers::ALT, Key::ArrowLeft)
                    || (on_a_page && !typing && i.consume_key(Modifiers::NONE, Key::Escape)),
                i.pointer.button_pressed(PointerButton::Extra2)
                    || i.consume_key(Modifiers::ALT, Key::ArrowRight),
            )
        });
        if back {
            self.back();
        } else if forward {
            self.forward();
        }
    }

    /// Draws the shell over the whole of `ui`, and the page through `page`,
    /// in the area it leaves free. `user_name` gives the avatar its initial
    /// until the picture arrives.
    #[allow(clippy::too_many_lines, reason = "one frame's chrome and its answers")]
    pub(crate) fn show(
        &mut self,
        ui: &mut egui::Ui,
        user_name: &str,
        images: &crate::images::ImageStore,
        page: impl FnOnce(&mut egui::Ui, Page<'_>),
    ) -> Option<Action> {
        let area = ui.max_rect();
        let ctx = ui.ctx().clone();
        let picture = self.avatar.take_in(&ctx);
        // Read before the page is drawn: a list it closes on Escape this
        // frame has still taken that Escape.
        let page_had_keys = self.search_page.holds_keys();
        // Nothing goes under the row of controls at the top, sidebar open
        // or not.
        let top = area.top() + 2.0 * tab_bar::MARGIN + tab_bar::HEIGHT;

        // Ctrl+Shift+F: the search page. Before the switcher looks for
        // Ctrl+F, which would match it too.
        if !self.quiet
            && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::F))
        {
            self.switcher.close();
            self.open_search(None);
        }

        let before = self.here();
        let (can_back, can_forward) = (self.history.can_go_back(), self.history.can_go_forward());
        let current = match self.stack.last() {
            Some(Route::Library(id)) => self
                .all_libraries
                .iter()
                .find(|library| &library.id == id)
                .map_or(Page::Home, Page::Library),
            top => nav::page(&self.libraries, self.place, top),
        };
        let entries = nav::entries(&self.libraries);
        // Only the settings page lists them all, in the user's order.
        let all_libraries = if matches!(current, Page::Settings(_)) {
            self.ordered_all()
        } else {
            Vec::new()
        };
        let search_page = &mut self.search_page;
        let seen = settings::Seen {
            prefs: self.prefs,
            update: &self.update,
            enhanced: &self.enhanced,
            libraries: &all_libraries,
            hidden: &self.hidden,
            storage: &self.storage,
            server: &self.server,
            images,
        };
        let mut page_shown = None;
        let mut settings_shown = None;
        let mut moved = None;
        let mut again = false;
        let changed = TabBar::new(&mut self.place, &mut self.sidebar, &entries, MENU_LABEL)
            .reserve(Self::controls_width() + space::S)
            .reselected(&mut again)
            // Search's round glass, gone while the button is the search
            // field or on its way there or back: that capsule is this
            // glass, flying.
            .action()
            // Only a page that belongs to no place marks no tab; an item
            // opened from a library keeps its library marked (features/0034).
            .away(matches!(current, Page::Settings(_) | Page::Search))
            .show(ui, area, |ui| {
                let mut free = ui.max_rect();
                let corner = pos2(free.left(), area.top());
                free.min.y = free.min.y.max(top);
                let mut child = ui.new_child(
                    UiBuilder::new()
                        .id_salt("shell-page")
                        .max_rect(free.shrink2(Vec2::new(space::L, 0.0))),
                );
                // The search and settings pages are the shell's own; every
                // other page is the app's.
                match current {
                    Page::Search => page_shown = Some(search_page.show(&mut child, images)),
                    Page::Settings(section) => {
                        settings_shown = Some(settings::show(&mut child, section, &seen));
                    }
                    _ => page(&mut child, current),
                }
                // Back and forward at the top left — of the window, or of
                // the page beside the open sidebar — on the bar's line.
                // After the page, so a page's backdrop doesn't cover them.
                moved = history_buttons(ui, corner, can_back, can_forward);
            });
        // A tab chosen is a step in the history too — and so is the current
        // tab chosen again from a page shown over its own (an item's, the
        // settings): back to the tab's page.
        if changed || (again && !self.stack.is_empty()) {
            self.history.left(before);
            self.stack.clear();
        }
        // Search, in the room the bar left at its end; then the controls at
        // the top right, centred on the bar's line. Before a page's answer
        // can end the frame early, or they blink out for that frame.
        let found = self.search_button(ui, images);
        let (account, together) = self.toolbar(ui, area, user_name, picture);
        if let Some(asked) = self.settings_answer(settings_shown) {
            return Some(asked);
        }
        self.history_keys(ui, account.open || page_had_keys);
        match moved {
            Some(Move::Back) => {
                self.back();
            }
            Some(Move::Forward) => {
                self.forward();
            }
            None => {}
        }

        if let Some(query) = found.see_all {
            self.open_search(Some(&query));
        }
        if let Some(press) = found.pressed {
            // What the setting says — or, right-clicked, the other.
            let page = (self.prefs.search_button == SearchButton::Page)
                != (press == switcher::Press::Other);
            if page {
                self.open_search(None);
            } else {
                self.switcher.open();
            }
        }
        if let Some(request) = found.request {
            return Some(Action::Search(request));
        }
        if let Some((chosen, act)) = found.chosen
            && let Some(action) = self.acted(chosen, act)
        {
            return Some(action);
        }
        if let Some(action) = page_shown.and_then(|shown| self.search_page_asked(shown)) {
            return Some(action);
        }
        if let Some(ask) = together {
            return Some(Action::Group(ask));
        }
        self.account_action(account.choice?)
    }

    /// What a choice from the account menu does.
    fn account_action(&mut self, choice: account::Choice) -> Option<Action> {
        match choice {
            account::Choice::Settings => {
                self.open_settings(self.settings_section);
                None
            }
            account::Choice::Update => {
                self.open_settings(settings::Section::Updates);
                None
            }
            account::Choice::Accounts => Some(Action::Accounts),
            account::Choice::NewWindow => Some(Action::NewWindow),
            account::Choice::SignOut => Some(Action::Leave(Leave::SignOut)),
        }
    }
}

/// The Watch together button's name (features/0010).
pub(crate) const TOGETHER_LABEL: &str = crate::together_ui::LABEL;

/// The Watch together button, beside search, its right edge at `right`;
/// lit while in a group, and opening the group's popover. What was asked
/// in it.
fn together_button(
    ui: &mut egui::Ui,
    right: egui::Pos2,
    group: &crate::together_ui::GroupView,
) -> Option<crate::together_ui::Ask> {
    let rect = toolbar_button(right);
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("shell-together")
            .max_rect(rect),
    );
    let response = child.add(
        crate::ui::components::IconButton::plain(
            crate::widgets::icon::lucide::USERS,
            TOGETHER_LABEL,
        )
        .size(TOOLBAR_BUTTON)
        .selected(group.group.is_some()),
    );
    crate::together_ui::popover(&child, &response, on_toolbar(response.rect), group)
}

/// A toolbar button's `button` stretched to the toolbar's full height, and
/// by the glass's end padding at each side: what its menu or popover opens
/// below, so the panel clears the toolbar's glass instead of sitting a
/// couple of points under its edge, and the avatar's menu lines up with
/// the glass's end rather than falling short of it.
pub(crate) fn on_toolbar(button: egui::Rect) -> egui::Rect {
    let half = crate::ui::tokens::tab_bar::HEIGHT * 0.5;
    egui::Rect::from_x_y_ranges(
        button.x_range().expand(toolbar::PAD),
        egui::Rangef::new(button.center().y - half, button.center().y + half),
    )
}

/// The size of a button on the toolbar at the top right.
pub(crate) const TOOLBAR_BUTTON: crate::ui::tokens::Size = crate::ui::tokens::Size::Medium;

/// Where a toolbar button is, its right edge's middle at `right`.
pub(crate) fn toolbar_button(right: egui::Pos2) -> egui::Rect {
    let side = TOOLBAR_BUTTON.height();
    egui::Rect::from_min_size(right - Vec2::new(side, side * 0.5), Vec2::splat(side))
}

/// Where the welcome tour points (features/0023): the library bar, and the
/// toolbar's buttons — watch together, the account — whose right edges'
/// middles are `rights`, each a little taller than the button so the ring
/// sits on the toolbar's glass. Search is pointed at where it is drawn
/// (`search_button`).
fn tour_spots(ctx: &egui::Context, toolbar: egui::Rect, rights: [egui::Pos2; 2]) {
    use crate::welcome::{Spot, spot};
    if let Some(bar) = bar::last_rect(ctx, MENU_LABEL) {
        spot(ctx, Spot::Libraries, bar);
    }
    for (right, which) in rights.into_iter().zip([Spot::Together, Spot::Account]) {
        let button = toolbar_button(right);
        spot(
            ctx,
            which,
            egui::Rect::from_x_y_ranges(button.x_range(), toolbar.y_range()),
        );
    }
}

/// The names of the ways back and forward.
pub(crate) const BACK_LABEL: &str = "Back";
pub(crate) const FORWARD_LABEL: &str = "Forward";

/// A step through the history, from the bar's buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Move {
    Back,
    Forward,
}

/// The back and forward buttons from `corner` (the top left of the area
/// beside the sidebar), on the bar's line; each greyed when there is
/// nowhere to go. One piece of glass with both plain on it, lit as one
/// group, as the toolbar is: Apple groups a bar's buttons on shared glass,
/// navigation in its own group at the leading edge (WWDC25 310; HIG
/// Toolbars).
fn history_buttons(
    ui: &mut egui::Ui,
    corner: egui::Pos2,
    back: bool,
    forward: bool,
) -> Option<Move> {
    let ctx = ui.ctx().clone();
    let side = TOOLBAR_BUTTON.height();
    let glass = egui::Rect::from_min_size(
        pos2(corner.x + tab_bar::MARGIN, corner.y + tab_bar::MARGIN),
        Vec2::new(
            2.0 * side + toolbar::GAP + 2.0 * toolbar::PAD,
            tab_bar::HEIGHT,
        ),
    );
    let light = ui.scope_id().with("shell-history-light");
    let _ = Liquid::new(Glass::Regular)
        .radius(CAPSULE)
        .shadow(tab_bar::SHADOW)
        .paint(
            ui,
            ui.scope_id().with("shell-history-glass"),
            glass,
            &GlassGroup::glass_interaction(&ctx, light, glass),
        );
    let row = glass.shrink2(Vec2::new(toolbar::PAD, (tab_bar::HEIGHT - side) * 0.5));
    crate::welcome::spot(
        &ctx,
        crate::welcome::Spot::Back,
        egui::Rect::from_min_size(glass.min, Vec2::new(side + toolbar::PAD, tab_bar::HEIGHT)),
    );
    let mut buttons = ui.new_child(
        UiBuilder::new()
            .id_salt("shell-history")
            .max_rect(row)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    buttons.spacing_mut().item_spacing.x = toolbar::GAP;
    buttons.multiply_opacity(bar::window_dim(&ctx));
    let group = GlassGroup::begin(&buttons, light);
    let mut moved = None;
    let button = |glyph, label| IconButton::plain(glyph, label).size(TOOLBAR_BUTTON);
    if buttons
        .add_enabled(back, button(icon::lucide::CHEVRON_LEFT, BACK_LABEL))
        .clicked()
    {
        moved = Some(Move::Back);
    }
    if buttons
        .add_enabled(forward, button(icon::lucide::CHEVRON_RIGHT, FORWARD_LABEL))
        .clicked()
    {
        moved = Some(Move::Forward);
    }
    group.end(&buttons);
    moved
}

/// A page that has nothing on it yet: its icon, its name and a line under
/// it, in the middle of `ui`. For the library and settings pages until
/// they are built.
pub(crate) fn placeholder(ui: &mut egui::Ui, glyph: char, title: &str, line: &str) {
    let rect = ui.max_rect();
    let middle = pos2(rect.center().x, rect.top() + rect.height() * 0.4);
    let painter = ui.painter();
    label::draw(
        painter,
        middle - Vec2::new(0.0, 44.0),
        Align2::CENTER_CENTER,
        &glyph.to_string(),
        icon::font(40.0),
        color::secondary(),
    );
    label::draw(
        painter,
        middle,
        Align2::CENTER_CENTER,
        title,
        text::title(),
        color::primary(),
    );
    label::draw(
        painter,
        middle + Vec2::new(0.0, 34.0),
        Align2::CENTER_CENTER,
        line,
        text::body(),
        color::secondary(),
    );
}

/// Libraries to show in the dev preview (no server): one of each common
/// kind, enough to overflow the bar in a narrow window.
#[cfg(debug_assertions)]
pub(crate) fn preview_libraries() -> Vec<Library> {
    use nav::Kind;
    [
        ("Films", Kind::Movies),
        ("Shows", Kind::Shows),
        ("Music", Kind::Music),
        ("Anime", Kind::Shows),
        ("Collections", Kind::Collections),
        ("Concerts", Kind::MusicVideos),
        ("Photos", Kind::Photos),
    ]
    .into_iter()
    .enumerate()
    .map(|(n, (name, kind))| Library {
        id: format!("preview-library-{n}"),
        name: name.to_owned(),
        kind,
        image_tag: None,
    })
    .collect()
}

#[cfg(test)]
mod tests;
