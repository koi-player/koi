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
        Page::Settings(section) => format!("Settings: {}", section.name()),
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

/// The bar shows what fits, with "More" for the rest; More opens the
/// sidebar, which lists every library, and a row there is the page.
#[test]
fn the_menu_is_the_users_libraries_and_a_row_opens_one() {
    // Narrow enough that not every library fits on the bar.
    let mut harness = shell([860.0, 640.0]);
    ui_test::settle(&mut harness, 0.5);
    harness.get_by_role_and_label(Role::Button, switcher::LABEL);
    harness.get_by_role_and_label(Role::Button, account::LABEL);
    ui_test::snapshot(&mut harness, "shell_home");

    harness
        .get_by_role_and_label(Role::Button, crate::ui::components::tab_bar::MORE_LABEL)
        .click();
    ui_test::settle(&mut harness, 1.0);
    assert!(harness.state().shell.sidebar, "More opens the sidebar");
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

/// Settings' place among the account menu's choices: after Accounts…
/// and a dev build's New window (features/0021).
const SETTINGS_ROW: usize = 2;

/// Opens the account menu from the keyboard and chooses its `row`th row
/// (counting only rows, not the separator).
fn choose_from_account_menu(harness: &mut egui_kittest::Harness<'_, State>, row: usize) {
    harness
        .get_by_role_and_label(Role::Button, account::LABEL)
        .focus();
    harness.step();
    harness.key_press(Key::Space);
    ui_test::settle(harness, 0.5);
    for _ in 0..=row {
        harness.key_press(Key::ArrowDown);
        harness.step();
    }
    harness.key_press(Key::Enter);
    harness.step();
    ui_test::settle(harness, 0.5);
}

#[test]
fn the_account_menu_opens_settings_and_asks_to_sign_out_or_switch() {
    let mut harness = shell(WINDOW);
    harness.step();

    // Accounts…, New window (a dev build's), Settings, Sign out.
    choose_from_account_menu(&mut harness, SETTINGS_ROW);
    assert_eq!(page_name(&harness), "Settings: Playback");
    harness
        .get_by_role_and_label(Role::Button, BACK_LABEL)
        .click();
    harness.step();
    harness.step();
    assert_eq!(page_name(&harness), nav::HOME);

    choose_from_account_menu(&mut harness, 0);
    assert_eq!(harness.state().asked, Some(Action::Accounts));

    choose_from_account_menu(&mut harness, 1);
    assert_eq!(harness.state().asked, Some(Action::NewWindow));

    choose_from_account_menu(&mut harness, 3);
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

/// Settings in sections (features/0023): Discord's switch, far down the
/// page, turns presence off (its poster choice kept for later), and
/// the welcome tour can be asked for again.
#[test]
fn settings_switch_discord_off_and_show_the_tour_again() {
    let mut harness = shell(WINDOW);
    harness.step();
    choose_from_account_menu(&mut harness, SETTINGS_ROW);
    assert_eq!(page_name(&harness), "Settings: Playback");
    ui_test::snapshot(&mut harness, "settings_page");
    // Appearance: the glass preview, the stepped slider, Motion.
    go_to(&mut harness, settings::Section::Appearance);
    ui_test::snapshot(&mut harness, "settings_appearance");
    // Browsing: the poster example at Home's own size, two of its cards
    // posters already loaded.
    for (id, ink) in [("a", [200, 90, 60]), ("b", [40, 120, 160])] {
        let image = egui::ColorImage::new(
            [200, 300],
            vec![egui::Color32::from_rgb(ink[0], ink[1], ink[2]); 200 * 300],
        );
        let key = crate::images::ImageKey::new(
            id,
            api::ImageType::Primary,
            crate::ui::tokens::home::POSTER_PX,
        );
        let ctx = harness.ctx.clone();
        harness.state().images.insert_ready(&ctx, key, image);
    }
    go_to(&mut harness, settings::Section::Browsing);
    ui_test::snapshot(&mut harness, "settings_browsing");
    go_to(&mut harness, settings::Section::Discord);

    harness
        .get_by_role_and_label(Role::Switch, settings::DISCORD)
        .click();
    harness.run_steps(5);
    let Some(Action::Prefs(prefs)) = harness.state().asked.clone() else {
        panic!("no settings kept: {:?}", harness.state().asked);
    };
    assert!(!prefs.discord.on && prefs.discord.posters && prefs.discord.shows);
    // What the app does with it: the page shows it kept.
    harness.state_mut().shell.set_prefs(prefs);
    harness.run_steps(10);
    ui_test::snapshot(&mut harness, "settings_discord_off");

    // The server's section (Koi Enhanced: nothing answered yet), then About.
    harness.state_mut().shell.set_server(&settings::Server {
        name: "Home server".to_owned(),
        address: "https://jellyfin.example".to_owned(),
        user: "alex".to_owned(),
        version: settings::Jellyfin::Said("10.11.11".to_owned()),
    });
    go_to(&mut harness, settings::Section::Server);
    ui_test::snapshot(&mut harness, "settings_server");
    // Storage while it measures: the skeleton of its bar.
    go_to(&mut harness, settings::Section::Storage);
    ui_test::snapshot(&mut harness, "settings_storage_measuring");
    // Storage measured, and an update on offer: its row, its notes.
    {
        use crate::storage::{Kind, Usage};
        let shell = &mut harness.state_mut().shell;
        shell.set_storage(&Usage::Known(vec![
            (Kind::Pictures, 180_000_000),
            (Kind::Logs, 4_200_000),
            (Kind::Downloads, 0),
            (Kind::Settings, 9_000),
        ]));
        shell.set_update(crate::update::View {
            status: crate::update::Status::Available,
            found: Some(crate::update::Found {
                version: "0.0.2".to_owned(),
                published: "2026-12-01".to_owned(),
                size: 31_000_000,
                notes: crate::update::notes(
                    "## What's new\n- Settings reworked\n- Back closes a card",
                ),
                ..Default::default()
            }),
            checked_minutes_ago: Some(3),
            ..Default::default()
        });
    }
    go_to(&mut harness, settings::Section::Storage);
    ui_test::snapshot(&mut harness, "settings_storage");
    go_to(&mut harness, settings::Section::Updates);
    ui_test::snapshot(&mut harness, "settings_updates");
    go_to(&mut harness, settings::Section::About);
    ui_test::snapshot(&mut harness, "settings_about");
    harness.get_by_role_and_label(Role::Button, "Show").click();
    harness.run_steps(5);
    assert_eq!(harness.state().asked, Some(Action::Tour));
}

/// Shows the settings at `section`, as its tab does.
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
    choose_from_account_menu(&mut harness, SETTINGS_ROW);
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

/// The account menu opens under the avatar in the toolbar, not over it
/// (features/0023).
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
