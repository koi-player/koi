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
            Page::Settings | Page::Search => {}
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
        Page::Settings => "Settings".to_owned(),
    }
}

/// The search page: reached with Ctrl+Shift+F, it asks for everything;
/// the answer shows a section per kind; "Show all" on one picks that
/// kind's filter and asks again for it; Escape from the field goes back.
#[test]
fn the_search_page_shows_everything_in_sections_and_filters_by_kind() {
    let mut harness = shell(WINDOW);
    harness.step();
    harness.state_mut().shell.search_page.query = "con".to_owned();
    harness.event(egui::Event::Key {
        key: Key::F,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
    });
    harness.step();
    harness.step();
    assert_eq!(page_name(&harness), "Search");
    assert!(
        !harness.state().shell.switcher.is_open(),
        "the page, not the switcher"
    );
    let request = harness.state().searched.clone();
    assert_eq!(
        request.as_ref().map(|r| (r.term.as_str(), r.scope)),
        Some(("con", results::Scope::Page(results::Filter::All)))
    );

    let hit = |id: &str, kind| results::Hit {
        id: id.to_owned(),
        title: id.to_owned(),
        subtitle: String::new(),
        kind,
        image_tag: None,
        blur: None,
        favourite: false,
        watched: false,
    };
    let mut hits: Vec<results::Hit> = (1..=10)
        .map(|n| hit(&format!("Contact {n}"), results::Kind::Film))
        .collect();
    hits.push(hit("Constantine", results::Kind::Series));
    hits.push(hit("Confessions", results::Kind::Album));
    hits.push(hit("The Confession", results::Kind::Episode));
    hits.push(hit("Connected", results::Kind::Song));
    let attempt = request.map_or(0, |r| r.attempt);
    harness.state_mut().shell.search_answer(
        results::Scope::Page(results::Filter::All),
        attempt,
        hits,
    );
    ui_test::settle(&mut harness, 1.0);
    for title in [
        "Constantine",
        "Contact 1",
        "Confessions",
        "The Confession",
        "Connected",
    ] {
        harness.get_by_role_and_label(Role::Button, title);
    }
    ui_test::snapshot(&mut harness, "search_page");

    // Films has more than a row: its "Show all" picks Films and asks again.
    harness.state_mut().searched = None;
    harness
        .get_all_by_role_and_label(Role::Button, results::SHOW_ALL)
        .next()
        .unwrap_or_else(|| panic!("a Show all"))
        .click();
    harness.step();
    harness.step();
    assert_eq!(
        harness.state().searched.as_ref().map(|r| r.scope),
        Some(results::Scope::Page(results::Filter::Films))
    );

    // Escape from the field: back where it came from.
    harness.key_press(Key::Escape);
    harness.step();
    assert_eq!(page_name(&harness), nav::HOME);
}

/// The filters under the kinds: the page asks what it can filter by;
/// Favourites alone is enough to search (no words); a genre from the
/// popover narrows it further; Clear takes it all off.
#[test]
fn the_search_pages_filters_ask_the_server_to_narrow_it() {
    let mut harness = shell(WINDOW);
    harness.step();
    harness.state_mut().shell.open_search(None);
    harness.step();
    harness.step();
    assert_eq!(
        harness.state().asked,
        Some(Action::SearchOptions(results::Filter::All)),
        "it asks what it can filter by"
    );
    harness.state_mut().shell.search_options(
        results::Filter::All,
        refine::Options::from_server(api::FilterOptions {
            genres: ["Action", "Comedy", "Drama", "Science Fiction", "Thriller"]
                .map(str::to_owned)
                .to_vec(),
            years: vec![1985, 1997, 2004, 2021],
        }),
    );
    ui_test::settle(&mut harness, 0.5);

    harness
        .get_by_role_and_label(Role::Button, refine::FAVOURITES)
        .click();
    harness.step();
    harness.step();
    let request = harness.state().searched.clone();
    assert_eq!(
        request
            .as_ref()
            .map(|r| (r.term.as_str(), r.refine.favourites)),
        Some(("", true)),
        "Favourites alone searches"
    );

    harness
        .get_by_role_and_label(Role::Button, refine::GENRE)
        .click();
    ui_test::settle(&mut harness, 0.5);
    ui_test::snapshot(&mut harness, "search_page_genres");
    harness.get_by_role_and_label(Role::Button, "Drama").click();
    harness.step();
    harness.step();
    assert_eq!(
        harness
            .state()
            .searched
            .as_ref()
            .map(|r| r.refine.genres.clone()),
        Some(vec!["Drama".to_owned()])
    );
    assert!(
        harness.state().shell.search_page.holds_keys(),
        "the genres stay open after choosing one"
    );
    harness.key_press(Key::Escape);
    ui_test::settle(&mut harness, 0.5);
    assert_eq!(
        page_name(&harness),
        "Search",
        "Escape closed the popover only"
    );

    harness
        .get_by_role_and_label(Role::Button, refine::CLEAR)
        .click();
    harness.step();
    harness.step();
    assert!(!harness.state().shell.search_page.refined());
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

/// The search button grows into the switcher; typing asks the server once
/// typing pauses; the answer is listed in rows (series, films, music);
/// Down and Enter open a result; opened again, the search is still there;
/// Escape closes it.
#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one walk through the switcher, step by step"
)]
fn the_switcher_lists_series_films_and_music_and_opens_them() {
    let mut harness = shell(WINDOW);
    harness.step();
    harness
        .get_by_role_and_label(Role::Button, switcher::LABEL)
        .click();
    ui_test::settle(&mut harness, 1.0);
    assert!(harness.state().shell.switcher.is_open());
    harness.event(egui::Event::Text("con".to_owned()));
    ui_test::settle(&mut harness, 0.5);
    let request = harness.state().searched.clone();
    assert_eq!(
        request.as_ref().map(|r| r.term.as_str()),
        Some("con"),
        "asked once typing paused"
    );

    // The server's answer arrives.
    let attempt = request.map_or(0, |r| r.attempt);
    harness.state_mut().shell.search_answer(
        results::Scope::Quick,
        attempt,
        vec![
            results::Hit {
                id: "contact".to_owned(),
                title: "Contact".to_owned(),
                subtitle: "Film · 1997".to_owned(),
                kind: results::Kind::Film,
                image_tag: None,
                blur: None,
                favourite: false,
                watched: false,
            },
            results::Hit {
                id: "constantine".to_owned(),
                title: "Constantine".to_owned(),
                subtitle: "Series · 2014".to_owned(),
                kind: results::Kind::Series,
                image_tag: None,
                blur: None,
                favourite: false,
                watched: false,
            },
            results::Hit {
                id: "confessions".to_owned(),
                title: "Confessions on a Dance Floor".to_owned(),
                subtitle: "Album · 2005".to_owned(),
                kind: results::Kind::Album,
                image_tag: None,
                blur: None,
                favourite: false,
                watched: false,
            },
        ],
    );
    harness.step();
    harness.get_by_role_and_label(Role::Button, "Contact");
    harness.get_by_role_and_label(Role::Button, "Constantine");
    harness.get_by_role_and_label(Role::Button, "Confessions on a Dance Floor");
    // The results arrive on a bouncy spring: let it settle.
    ui_test::settle(&mut harness, 1.5);
    ui_test::snapshot(&mut harness, "shell_switcher");

    // Rows: Series (Constantine), Films (Contact), Music (Confessions).
    // Down from the field: the first result; Down again: the Films row;
    // Up: back up; Tab: the next in order; Shift+Tab: back. Then Down to
    // the film and Enter: its page.
    let press = |harness: &mut egui_kittest::Harness<'_, State>, key, modifiers| {
        harness.event(egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        });
        harness.step();
    };
    let none = egui::Modifiers::NONE;
    press(&mut harness, Key::ArrowDown, none);
    press(&mut harness, Key::ArrowDown, none);
    press(&mut harness, Key::ArrowUp, none);
    press(&mut harness, Key::Tab, none);
    press(&mut harness, Key::Tab, egui::Modifiers::SHIFT);
    assert!(
        harness
            .query_by_role(Role::TextInput)
            .is_some_and(|field| field.is_focused()),
        "Tab moved through the results, not the keyboard off the field"
    );
    press(&mut harness, Key::ArrowDown, none);
    // With items set to open as their page (the default, a detail card, is
    // the app's to draw — the shell only asks for it).
    harness.state_mut().shell.prefs.item_view = crate::config::ItemView::Page;
    harness.key_press(Key::Enter);
    ui_test::settle(&mut harness, 1.0);
    assert!(!harness.state().shell.switcher.is_open());
    assert_eq!(page_name(&harness), "Contact");
    assert_eq!(harness.state().shell.item_showing(), Some("contact"));

    // Escape goes back.
    harness.key_press(Key::Escape);
    harness.step();
    assert_eq!(page_name(&harness), nav::HOME);

    // Opened again: the search is still there. Escape closes it.
    harness.event(egui::Event::Key {
        key: Key::F,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::COMMAND,
    });
    ui_test::settle(&mut harness, 1.0);
    assert!(harness.state().shell.switcher.is_open());
    assert_eq!(harness.state().shell.switcher.query, "con", "remembered");
    harness.get_by_role_and_label(Role::Button, "Contact");
    harness.key_press(Key::Escape);
    ui_test::settle(&mut harness, 1.0);
    assert!(!harness.state().shell.switcher.is_open());
    harness.get_by_role_and_label(Role::Button, switcher::LABEL);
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

/// The Watch together button beside search opens watch together
/// (features/0010).
#[test]
fn the_watch_together_button_asks_for_watch_together() {
    let mut harness = shell(WINDOW);
    harness.step();
    harness
        .get_by_role_and_label(Role::Button, super::TOGETHER_LABEL)
        .click();
    harness.step();
    // Its popover opens, and the server's groups are asked for.
    assert_eq!(
        harness.state().asked,
        Some(Action::Group(crate::together_ui::Ask::List))
    );
}

#[test]
fn the_account_menu_opens_settings_and_asks_to_sign_out_or_switch() {
    let mut harness = shell(WINDOW);
    harness.step();

    // Accounts…, New window (a dev build's), Settings, Sign out.
    choose_from_account_menu(&mut harness, SETTINGS_ROW);
    assert_eq!(page_name(&harness), "Settings");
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

/// A right-click on the search button: the search page, while a click is
/// the quick switcher.
#[test]
fn a_right_click_on_the_search_button_opens_the_page() {
    let mut harness = shell(WINDOW);
    harness.step();
    let at = harness
        .get_by_role_and_label(Role::Button, switcher::LABEL)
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
    harness.step();
    harness.step();
    assert_eq!(page_name(&harness), "Search");
    assert!(!harness.state().shell.switcher.is_open());
}

/// The glass slider (features/0016): the glass follows it at once, and the
/// amount is handed to the app to keep.
#[test]
fn the_glass_slider_frosts_the_glass_and_asks_for_it_to_be_kept() {
    let mut harness = shell(WINDOW);
    harness.step();
    choose_from_account_menu(&mut harness, SETTINGS_ROW);
    assert_eq!(page_name(&harness), "Settings");
    assert!(crate::ui::material::glassiness(&harness.ctx).abs() < f32::EPSILON);
    harness
        .get_by_role_and_label(Role::Slider, settings::GLASS)
        .focus();
    harness.step();
    harness.key_press(Key::End);
    harness.step();
    harness.step();
    assert!((crate::ui::material::glassiness(&harness.ctx) - 1.0).abs() < f32::EPSILON);
    assert_eq!(
        harness.state().asked,
        Some(Action::Prefs(crate::config::Prefs {
            glass: 100,
            ..crate::config::Prefs::default()
        }))
    );
}

/// Settings: choosing "Search page" asks the app to keep it; with it set,
/// the button opens the page, and a right-click the switcher.
#[test]
fn the_setting_swaps_what_the_search_button_opens() {
    let mut harness = shell(WINDOW);
    harness.step();
    choose_from_account_menu(&mut harness, SETTINGS_ROW);
    assert_eq!(page_name(&harness), "Settings");
    ui_test::snapshot(&mut harness, "settings_page");
    let choice = harness
        .get_by_role_and_label(
            Role::RadioGroup,
            &format!("{}: {}", settings::SEARCH_BUTTON, settings::CHOICES[0]),
        )
        .rect();
    // The second of its two halves.
    ui_test::click_at(
        &harness,
        egui::pos2(choice.right() - choice.width() * 0.25, choice.center().y),
    );
    harness.step();
    assert_eq!(
        harness.state().asked,
        Some(Action::Prefs(crate::config::Prefs {
            search_button: SearchButton::Page,
            ..crate::config::Prefs::default()
        }))
    );

    // The app keeps it, and tells the shell.
    harness.state_mut().shell.set_prefs(crate::config::Prefs {
        search_button: SearchButton::Page,
        ..crate::config::Prefs::default()
    });
    harness
        .get_by_role_and_label(Role::Button, BACK_LABEL)
        .click();
    ui_test::settle(&mut harness, 0.5);
    harness
        .get_by_role_and_label(Role::Button, switcher::LABEL)
        .click();
    harness.step();
    harness.step();
    assert_eq!(page_name(&harness), "Search");
    assert!(!harness.state().shell.switcher.is_open());
    ui_test::settle(&mut harness, 0.5);
    ui_test::snapshot(&mut harness, "search_page_empty");
}

/// In a narrow window the bar keeps clear of the controls and still holds
/// Home, the current place, and More.
#[test]
fn a_narrow_window_keeps_the_current_place_on_the_bar() {
    let mut harness = shell([760.0, 520.0]);
    harness.state_mut().shell.place = 6; // "Concerts", far down the list
    ui_test::settle(&mut harness, 0.5);
    harness.get_by_role_and_label(Role::Button, crate::ui::components::tab_bar::MORE_LABEL);
    assert!(
        harness
            .query_by_role_and_label(Role::RadioGroup, "Main: Concerts")
            .is_some(),
        "the bar names Concerts as the current place"
    );
}

/// While a result's picture is on its way, its `BlurHash` shows: a blurred
/// likeness, not grey. (No picture ever arrives here: there is no server.)
#[test]
fn a_result_shows_its_blurred_likeness_while_its_picture_loads() {
    let mut harness = shell(WINDOW);
    harness.step();
    harness.state_mut().shell.switcher.open();
    harness.state_mut().shell.switcher.query = "dune".to_owned();
    ui_test::settle(&mut harness, 1.0);
    let hit = |id: &str, blur: &str| results::Hit {
        id: id.to_owned(),
        title: id.to_owned(),
        subtitle: "Film · 2021".to_owned(),
        kind: results::Kind::Film,
        image_tag: Some("tag".to_owned()),
        blur: Some(blur.to_owned()),
        favourite: false,
        watched: false,
    };
    harness.state_mut().shell.search_answer(
        results::Scope::Quick,
        0,
        vec![
            hit("Dune", "LEHV6nWB2yk8pyo0adR*.7kCMdnj"),
            hit("Arrival", "LKO2:N%2Tw=w]~RBVZRi};RPxuwH"),
            hit("Sicario", "not a hash"),
        ],
    );
    ui_test::settle(&mut harness, 1.0);
    ui_test::snapshot(&mut harness, "switcher_placeholders");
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
