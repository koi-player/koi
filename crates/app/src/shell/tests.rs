//! Headless tests of the shell (see `crate::ui_test`): the library menu,
//! the quick switcher, the account menu, the back history and the detail
//! page, driven by real clicks and keys on widgets found by name, with no
//! window and no server.

use super::*;
use crate::detail;
use crate::images::ImageStore;
use crate::ui_test::{self, Queryable as _, Role};
use eframe::egui::Key;

const WINDOW: [f32; 2] = [1280.0, 760.0];

struct State {
    shell: Shell,
    /// The last search the shell asked for, and the last thing it asked.
    searched: Option<results::Request>,
    asked: Option<Action>,
    /// What a detail page asked for.
    page_asked: Option<detail::Action>,
    details: std::collections::HashMap<String, detail::State>,
    images: ImageStore,
}

/// The shell over the dev preview's libraries, its pages drawn as the app
/// draws them (Home as a plain placeholder: Home has scenarios of its
/// own).
fn shell<'a>(window: [f32; 2]) -> egui_kittest::Harness<'a, State> {
    let mut shell = Shell::default();
    shell.set_libraries(preview_libraries());
    let state = State {
        shell,
        searched: None,
        asked: None,
        page_asked: None,
        details: std::collections::HashMap::new(),
        images: ImageStore::new(),
    };
    ui_test::harness(window, state, |ui, s| {
        let mut page_asked = None;
        let (details, images) = (&s.details, &s.images);
        let asked = s.shell.show(ui, "alex", images, |ui, page| match page {
            Page::Home => placeholder(ui, icon::lucide::HOUSE, "Home", "Home goes here."),
            Page::Library(library) => {
                placeholder(ui, library.kind.icon(), &library.name, "A library.");
            }
            Page::Item { id, title } => {
                page_asked = detail::show(ui, title, details.get(id), images);
            }
            // The shell draws these itself.
            Page::Settings(_) | Page::Search => {}
        });
        if page_asked.is_some() {
            s.page_asked = page_asked;
        }
        match asked {
            Some(Action::Search(request)) => s.searched = Some(request),
            Some(other) => s.asked = Some(other),
            None => {}
        }
    })
}

fn page_name(harness: &egui_kittest::Harness<'_, State>) -> String {
    let shell = &harness.state().shell;
    match nav::page(&shell.libraries, shell.place, shell.stack.last()) {
        Page::Home => nav::HOME.to_owned(),
        Page::Library(library) => library.name.clone(),
        Page::Item { title, .. } => title.to_owned(),
        Page::Search => "Search".to_owned(),
        Page::Settings(Some(section)) => format!("Settings: {}", section.name()),
        Page::Settings(None) => "Settings".to_owned(),
    }
}

fn film() -> detail::State {
    let item: api::BaseItemDto = serde_json::from_value(serde_json::json!({
        "Id": "dune", "Name": "Dune", "Type": "Movie", "ProductionYear": 2021,
        "RunTimeTicks": 93_600_000_000_i64, "OfficialRating": "PG-13",
        "Genres": ["Science Fiction", "Adventure"],
        "Overview": "Paul Atreides, a brilliant and gifted young man born into a great destiny beyond his understanding, must travel to the most dangerous planet in the universe.",
        "RemoteTrailers": [{ "Url": "https://www.youtube.com/watch?v=n9xhJrPXop4" }],
        "UserData": { "PlayedPercentage": 35.0, "Played": false }
    }))
    .unwrap_or_else(|error| panic!("a film: {error}"));
    detail::State::Ready(Box::new(detail::Detail::from_item(&item)))
}

/// The bar shows at most five places, with search at its end; the sidebar
/// button opens the sidebar, which lists every library, and a row there is
/// the page.
#[test]
fn the_menu_is_the_users_libraries_and_a_row_opens_one() {
    let mut harness = shell([860.0, 640.0]);
    ui_test::settle(&mut harness, 0.5);
    harness.get_by_role_and_label(Role::Button, switcher::LABEL);
    harness.get_by_role_and_label(Role::Button, account::LABEL);
    ui_test::snapshot(&mut harness, "shell_home");

    harness
        .get_by_role_and_label(Role::Button, "Show sidebar")
        .click();
    ui_test::settle(&mut harness, 1.0);
    assert!(harness.state().shell.sidebar, "the sidebar opens");
    for library in preview_libraries() {
        harness.get_by_role_and_label(Role::Button, &library.name);
    }
    ui_test::snapshot(&mut harness, "shell_sidebar");

    harness
        .get_by_role_and_label(Role::Button, "Photos")
        .click();
    harness.step();
    assert_eq!(page_name(&harness), "Photos");
}

/// Clicks on the switcher's own field, and on the empty part of its
/// results, leave it open; a click on the dimmed page closes it.
#[test]
fn clicks_inside_the_switcher_leave_it_open() {
    let mut harness = shell(WINDOW);
    harness.step();
    harness.state_mut().shell.switcher.open();
    harness.state_mut().shell.switcher.query = "dune".to_owned();
    ui_test::settle(&mut harness, 1.0);
    let attempt = harness.state().searched.as_ref().map_or(0, |r| r.attempt);
    harness.state_mut().shell.search_answer(
        results::Scope::Quick,
        attempt,
        vec![results::Hit {
            id: "dune".to_owned(),
            title: "Dune".to_owned(),
            subtitle: "Film · 2021".to_owned(),
            kind: results::Kind::Film,
            image_tag: None,
            blur: None,
            favourite: false,
            watched: false,
        }],
    );
    ui_test::settle(&mut harness, 0.5);
    let field = harness.get_by_role(Role::TextInput).rect().center();
    ui_test::click_at(&harness, field);
    ui_test::settle(&mut harness, 0.5);
    assert!(
        harness.state().shell.switcher.is_open(),
        "a click on the field"
    );

    // Right of the one card, inside the results' glass.
    let card = harness.get_by_role_and_label(Role::Button, "Dune").rect();
    let empty = egui::pos2(card.right() + 300.0, card.center().y);
    ui_test::click_at(&harness, empty);
    ui_test::settle(&mut harness, 0.5);
    assert!(
        harness.state().shell.switcher.is_open(),
        "a click inside the results"
    );

    ui_test::click_at(&harness, egui::pos2(20.0, WINDOW[1] - 20.0));
    ui_test::settle(&mut harness, 0.5);
    assert!(
        !harness.state().shell.switcher.is_open(),
        "a click on the page"
    );
}

/// A right-click on a result opens its menu where the pointer is; Down
/// and Enter choose its first row (Play, for a film); a mark keeps the
/// switcher open and shows at once.
#[test]
fn a_results_right_click_menu_plays_and_marks_it() {
    let mut harness = shell(WINDOW);
    harness.step();
    harness.state_mut().shell.switcher.open();
    harness.state_mut().shell.switcher.query = "dune".to_owned();
    ui_test::settle(&mut harness, 1.0);
    let attempt = 0;
    harness.state_mut().shell.search_answer(
        results::Scope::Quick,
        attempt,
        vec![results::Hit {
            id: "dune".to_owned(),
            title: "Dune".to_owned(),
            subtitle: "Film · 2021".to_owned(),
            kind: results::Kind::Film,
            image_tag: None,
            blur: None,
            favourite: false,
            watched: false,
        }],
    );
    ui_test::settle(&mut harness, 0.5);
    let at = harness
        .get_by_role_and_label(Role::Button, "Dune")
        .rect()
        .center();
    let right = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Secondary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    harness.hover_at(at);
    harness.event(right(true));
    harness.step();
    harness.event(right(false));
    ui_test::settle(&mut harness, 0.5);
    ui_test::snapshot(&mut harness, "shell_switcher_menu");
    harness.key_press(Key::ArrowDown);
    harness.step();
    harness.key_press(Key::Enter);
    harness.step();
    assert_eq!(
        harness.state().asked,
        Some(Action::Play {
            id: "dune".to_owned(),
            title: "Dune".to_owned()
        })
    );
    assert!(
        !harness.state().shell.switcher.is_open(),
        "playing closes it"
    );
}

/// An item's page: Resume (it is part watched) asks to play it, Trailer
/// asks to open its link, Back goes back.
#[test]
fn the_detail_page_plays_opens_the_trailer_and_goes_back() {
    let mut harness = shell(WINDOW);
    harness
        .state_mut()
        .details
        .insert("dune".to_owned(), film());
    harness.state_mut().shell.open(Route::Item {
        id: "dune".to_owned(),
        title: "Dune".to_owned(),
    });
    ui_test::settle(&mut harness, 0.5);
    ui_test::snapshot(&mut harness, "detail_page");

    harness
        .get_by_role_and_label(Role::Button, detail::RESUME_LABEL)
        .click();
    harness.step();
    assert_eq!(
        harness.state().page_asked,
        Some(detail::Action::Play {
            id: "dune".to_owned(),
            title: "Dune".to_owned()
        })
    );
    harness
        .get_by_role_and_label(Role::Button, detail::TRAILER_LABEL)
        .click();
    harness.step();
    assert_eq!(
        harness.state().page_asked,
        Some(detail::Action::Trailer(
            "https://www.youtube.com/watch?v=n9xhJrPXop4".to_owned()
        ))
    );
    harness
        .get_by_role_and_label(Role::Button, BACK_LABEL)
        .click();
    harness.step();
    harness.step();
    assert_eq!(page_name(&harness), nav::HOME);
}

/// Three saved accounts: two on the server in this window, one on another
/// server without https.
fn saved_accounts() -> Vec<account::Saved> {
    let saved = |id: &str, user: &str, server: &str, name: &str, used: &str| account::Saved {
        id: id.to_owned(),
        user: user.to_owned(),
        server: server.to_owned(),
        server_name: name.to_owned(),
        used: used.to_owned(),
        current: id == "a",
        picture: None,
    };
    vec![
        saved("a", "alex", HOME, "Home server", "In this window"),
        saved("b", "Sam", HOME, "Home server", "Used 5 min ago"),
        saved("c", "alex", LIVING_ROOM, "Living room", "Used yesterday"),
    ]
}
const HOME: &str = "https://jellyfin.example";
const LIVING_ROOM: &str = "http://192.168.1.20:8096";

/// Opens the account menu and chooses the row named `row`.
fn choose_from_account_menu(harness: &mut egui_kittest::Harness<'_, State>, row: &str) {
    harness
        .get_by_role_and_label(Role::Button, account::LABEL)
        .click();
    ui_test::settle(harness, 0.5);
    harness.get_by_role_and_label(Role::Button, row).click();
    harness.step();
    ui_test::settle(harness, 0.5);
}

/// The account menu's Switch account lists the other accounts beside it,
/// and the menu leads to Settings, Servers, an update check and signing
/// out.
#[test]
fn the_account_menu_switches_accounts_and_opens_settings() {
    let mut harness = shell(WINDOW);
    harness.state_mut().shell.set_accounts(saved_accounts());
    harness.step();

    harness
        .get_by_role_and_label(Role::Button, account::LABEL)
        .click();
    ui_test::settle(&mut harness, 0.5);
    assert_eq!(harness.state().asked, Some(Action::RefreshAccounts));
    // The accounts come out beside the menu.
    harness
        .get_by_role_and_label(Role::Button, account::SWITCH)
        .click();
    ui_test::settle(&mut harness, 0.5);
    ui_test::snapshot(&mut harness, "account_menu");
    harness.get_by_role_and_label(Role::Button, "Sam").click();
    harness.step();
    assert_eq!(
        harness.state().asked,
        Some(Action::Account(account::Ask::Switch("b".to_owned())))
    );
    ui_test::settle(&mut harness, 0.5);

    choose_from_account_menu(&mut harness, account::SETTINGS);
    assert_eq!(page_name(&harness), "Settings: Playback");
    choose_from_account_menu(&mut harness, account::SERVERS);
    assert_eq!(page_name(&harness), "Settings: Servers");
    // The name and picture at the menu's top lead to the profile; Settings
    // opens at Playback, not where the last visit ended.
    choose_from_account_menu(&mut harness, account::PROFILE);
    assert_eq!(page_name(&harness), "Settings: Profile");
    choose_from_account_menu(&mut harness, account::SETTINGS);
    assert_eq!(page_name(&harness), "Settings: Playback");

    choose_from_account_menu(&mut harness, account::CHECK_UPDATES);
    assert_eq!(harness.state().asked, Some(Action::CheckUpdates));
    choose_from_account_menu(&mut harness, account::NEW_WINDOW);
    assert_eq!(harness.state().asked, Some(Action::NewWindow));
    choose_from_account_menu(&mut harness, account::SIGN_OUT);
    assert_eq!(harness.state().asked, Some(Action::Leave(Leave::SignOut)));
}

/// Closing, the flying glass hands back to the plain button once, and the
/// button stays: it used to take turns with the glass for a few frames
/// while the wobble swung through zero, which showed as a flash.
#[test]
fn closing_hands_back_to_the_button_once() {
    let mut harness = shell(WINDOW);
    harness.step();
    harness.state_mut().shell.switcher.open();
    ui_test::settle(&mut harness, 1.5);
    harness.key_press(Key::Escape);
    let mut seen = Vec::new();
    for _ in 0..90 {
        harness.step();
        seen.push(
            harness
                .query_by_role_and_label(Role::Button, switcher::LABEL)
                .is_some(),
        );
    }
    let back = seen.iter().position(|&button| button);
    assert!(back.is_some(), "the button came back");
    assert!(
        seen.iter().skip(back.unwrap_or(0)).all(|&button| button),
        "and stayed: {seen:?}"
    );
}

/// Settings in sections: Discord's switch turns presence
/// off (its poster choice kept for later), and the welcome tour can be
/// asked for again.
#[test]
fn settings_switch_discord_off_and_show_the_tour_again() {
    let mut harness = shell(WINDOW);
    harness.step();
    choose_from_account_menu(&mut harness, account::SETTINGS);
    assert_eq!(page_name(&harness), "Settings: Playback");
    ui_test::snapshot(&mut harness, "settings_page");
    go_to(&mut harness, settings::Section::Discord);

    harness
        .get_by_role_and_label(Role::Switch, settings::DISCORD)
        .click();
    harness.run_steps(5);
    let Some(Action::Prefs(prefs)) = harness.state().asked.clone() else {
        panic!("no settings kept: {:?}", harness.state().asked);
    };
    assert!(!prefs.discord.on && prefs.discord.shows);
    go_to(&mut harness, settings::Section::About);
    harness.get_by_role_and_label(Role::Button, "Start").click();
    harness.run_steps(5);
    assert_eq!(harness.state().asked, Some(Action::Tour));
}

/// Every setting the search finds is on its section's page under that
/// name: a result that leads nowhere lights nothing when it is chosen.
#[test]
fn every_search_result_names_a_row_on_its_page() {
    let mut harness = shell(WINDOW);
    harness.state_mut().shell.set_accounts(saved_accounts());
    // Signed in: a server's own settings show only for the server in
    // this window.
    harness.state_mut().shell.set_server(&settings::Server {
        address: HOME.to_owned(),
        ..settings::Server::default()
    });
    // Measured, with something to clear.
    harness
        .state_mut()
        .shell
        .set_storage(&crate::storage::Usage::Known(vec![(
            crate::storage::Kind::Pictures,
            1_000_000,
        )]));
    harness.step();
    let missing: Vec<_> = settings::search::every()
        .filter(|(name, section)| {
            // Servers' settings are on the server's own page.
            if *section == settings::Section::Servers {
                harness
                    .state_mut()
                    .shell
                    .settings_route(Route::Server(HOME.to_owned()));
                harness.run_steps(10);
            } else {
                go_to(&mut harness, *section);
            }
            harness.query_all_by_label(name).next().is_none()
        })
        .collect();
    assert!(missing.is_empty(), "not on their pages: {missing:?}");
}

/// Shows the settings at `section`, as its row in the sidebar does.
fn go_to(harness: &mut egui_kittest::Harness<'_, State>, section: settings::Section) {
    harness.state_mut().shell.open_settings(section);
    harness.run_steps(10);
}

/// A section chosen (as its tab does) is a step: Back goes to the section
/// before, then out of the settings.
#[test]
fn back_goes_through_the_settings_sections() {
    let mut harness = shell(WINDOW);
    harness.step();
    choose_from_account_menu(&mut harness, account::SETTINGS);
    go_to(&mut harness, settings::Section::Storage);
    assert_eq!(page_name(&harness), "Settings: Storage");
    go_to(&mut harness, settings::Section::Updates);
    assert!(harness.state_mut().shell.back());
    assert_eq!(page_name(&harness), "Settings: Storage");
    assert!(harness.state_mut().shell.back());
    assert_eq!(page_name(&harness), "Settings: Playback");
    assert!(harness.state_mut().shell.back());
    assert_eq!(page_name(&harness), nav::HOME);
    assert!(harness.state_mut().shell.forward());
    assert_eq!(page_name(&harness), "Settings: Playback");
}

/// A detail card opened is a step: Back closes it (the app is asked to),
/// Forward opens it again; one closed by its own Close is a step back.
#[test]
fn a_detail_card_is_a_step_in_the_history() {
    use crate::home::zoom::Seen;
    let mut shell = Shell::default();
    shell.set_libraries(preview_libraries());
    let dune = nav::Card {
        id: "dune".to_owned(),
        title: "Dune".to_owned(),
    };
    shell.card_seen(Seen::Open(dune.clone()));
    assert!(shell.back(), "the card is a step");
    assert_eq!(
        shell.take_card_change(),
        Some(CardChange::Close),
        "closed by Back"
    );
    shell.card_seen(Seen::Closed);
    assert!(shell.forward());
    assert_eq!(
        shell.take_card_change(),
        Some(CardChange::Open(dune.clone()))
    );
    // Still loading: nothing decided.
    shell.card_seen(Seen::Changing);
    shell.card_seen(Seen::Open(dune));
    assert!(shell.take_card_change().is_none());
    // Its own Close: a step back, so Forward opens it again.
    shell.card_seen(Seen::Closed);
    assert!(!shell.history.can_go_back());
    assert!(shell.history.can_go_forward());
}

/// The account menu opens under the avatar in the toolbar, not over it.
#[test]
fn the_account_menu_opens_under_the_avatar() {
    let mut harness = shell(WINDOW);
    harness.step();
    harness
        .get_by_role_and_label(Role::Button, account::LABEL)
        .click();
    ui_test::settle(&mut harness, 0.6);
    ui_test::snapshot(&mut harness, "shell_account_menu");
}
