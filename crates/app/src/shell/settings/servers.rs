//! Settings → Servers: every server Koi has an account on, and a page for
//! each: its accounts and, for the account in this window, what it set for
//! that server alone (the top bar's libraries, Discord's posters, the
//! ratings), each set in its own section. Those are each account's own:
//! two people on one server see different libraries.

use eframe::egui;

use super::rows::toggle;
use super::{POSTERS, Seen, Shown, group, separator};
use crate::shell::account::{Ask, Saved};
use crate::ui::components::{Badge, Button, IconButton, ListRow};
use crate::ui::tokens::{Size, color, list, settings as tokens, text};
use crate::widgets::icon::lucide;

/// The way from a server's page back to the list of servers.
pub(crate) const ALL_SERVERS: &str = "All servers";
pub(crate) const ADD_SERVER: &str = "Add a server";
pub(crate) const ADD_ACCOUNT: &str = "Add an account";

/// A server and its accounts, as the list shows it.
struct Server<'a> {
    address: &'a str,
    name: &'a str,
    accounts: Vec<&'a Saved>,
}

/// The servers of `accounts`, in the order their first account comes:
/// the one in this window first, then the most recently used.
fn servers(accounts: &[Saved]) -> Vec<Server<'_>> {
    let mut servers: Vec<Server<'_>> = Vec::new();
    for account in accounts {
        if let Some(server) = servers.iter_mut().find(|s| s.address == account.server) {
            server.accounts.push(account);
        } else {
            servers.push(Server {
                address: &account.server,
                name: &account.server_name,
                accounts: vec![account],
            });
        }
    }
    servers
}

/// The list of servers, each leading to its page.
pub(super) fn list(ui: &mut egui::Ui, seen: &Seen<'_>, shown: &mut Shown) {
    let servers = servers(seen.accounts);
    group(ui, None, |ui| {
        for (n, server) in servers.iter().enumerate() {
            if n > 0 {
                separator(ui);
            }
            let names: Vec<&str> = server.accounts.iter().map(|a| a.user.as_str()).collect();
            let names = names.join(", ");
            let current = server.accounts.iter().any(|a| a.current);
            let mut row = super::row(server.name)
                .subtitle(&names)
                .icon(lucide::SERVER)
                .chevron(true);
            if current {
                row = row.value("Current");
            }
            if ui.add(row).clicked() {
                shown.server = Some(server.address.to_owned());
            }
        }
        if !servers.is_empty() {
            separator(ui);
        }
        let add = super::row(ADD_SERVER)
            .subtitle("Sign in on another server")
            .icon(lucide::PLUS)
            .chevron(true);
        if ui.add(add).clicked() {
            shown.account = Some(Ask::Add);
        }
    });
}

/// The page of the server at `address`: its name, its accounts, and (for
/// the server in this window) what is set for it alone.
pub(super) fn page(ui: &mut egui::Ui, address: &str, seen: &Seen<'_>, shown: &mut Shown) {
    let accounts: Vec<&Saved> = seen
        .accounts
        .iter()
        .filter(|account| account.server == address)
        .collect();
    let current = accounts.iter().any(|account| account.current);
    let name = accounts
        .first()
        .map_or(address, |account| &account.server_name);

    if ui
        .add(Button::plain(ALL_SERVERS).icon(lucide::CHEVRON_LEFT))
        .clicked()
    {
        shown.section = Some(super::Section::Servers);
    }
    ui.add_space(tokens::BACK_GAP);
    // What the server is, as a card to read rather than rows to set: its
    // name, its address and its Jellyfin version.
    card(ui, name, address, current.then_some(&seen.server.version));

    group(ui, Some("Accounts"), |ui| {
        for account in &accounts {
            account_row(ui, account, shown);
            separator(ui);
        }
        let add = super::row(ADD_ACCOUNT)
            .subtitle("Another user on this server")
            .icon(lucide::USER_PLUS)
            .chevron(true);
        if ui.add(add).clicked() {
            // The sign-in starts on this server: it is the one meant.
            shown.account = Some(Ask::AddTo(address.to_owned()));
        }
    });

    // What the account in this window chose for this server alone, each
    // set in its own section; Koi knows only the signed-in server's.
    if current {
        super::scoped::overview(ui, seen, shown);
    }
}

/// Whether Discord shows posters, for the account in this window on the
/// server at `address`.
pub(super) fn discord(ui: &mut egui::Ui, address: &str, seen: &Seen<'_>, shown: &mut Shown) {
    // Discord fetches the poster from the server itself, so its address
    // goes to Discord, and only a server on the internet over https can be
    // fetched.
    let https = address.starts_with("https://");
    let mut posters = seen.posters;
    super::scoped::group_for(ui, POSTERS, seen, |ui| {
        ui.add_enabled_ui(seen.prefs.discord.on && https, |ui| {
            let _ = toggle(
                ui,
                POSTERS,
                "Show posters instead of Koi's logo",
                lucide::IMAGE,
                &mut posters,
            );
        });
    });
    let warning = if !https {
        "This server doesn't use https, so Discord can't load its posters."
    } else if seen.prefs.discord.on {
        "Discord loads posters from this server, so it sees the server's address."
    } else {
        "Turn on Rich Presence to show posters."
    };
    warn(ui, warning);
    if posters != seen.posters {
        shown.posters = Some(posters);
    }
}

/// One account on the server: its picture, its name and when it was last
/// used; Switch (or Current), and Sign out, which the app asks about in a
/// dialog.
fn account_row(ui: &mut egui::Ui, account: &Saved, shown: &mut Shown) {
    let switch = format!("Switch to {}", account.user);
    let sign_out = format!("Sign out {}", account.user);
    let _ = ListRow::new(&account.user)
        .avatar(&account.user, account.picture)
        .subtitle(&account.used)
        .show_with(ui, |ui| {
            if ui
                .add(IconButton::plain(lucide::LOG_OUT, &sign_out).size(Size::Small))
                .clicked()
            {
                shown.account = Some(Ask::SignOut(account.id.clone()));
            }
            if account.current {
                ui.add(Badge::new("Current"));
            } else {
                let pressed = ui.add(Button::plain("Switch").size(Size::Medium));
                crate::ui::components::Tooltip::new(&switch).show(ui, &pressed);
                if pressed.clicked() {
                    shown.account = Some(Ask::Switch(account.id.clone()));
                }
            }
        });
}

/// Which libraries the top bar lists, in which order, for the account in
/// this window (Koi knows a server's libraries only once signed in).
pub(super) fn libraries(ui: &mut egui::Ui, seen: &Seen<'_>, shown: &mut Shown) {
    let (libraries, hidden) = (seen.libraries, seen.hidden);
    if libraries.is_empty() {
        return;
    }
    let mut now: Vec<String> = hidden.to_vec();
    let rows: Vec<super::reorder::Row<'_>> = libraries
        .iter()
        .map(|library| super::reorder::Row {
            id: &library.id,
            name: &library.name,
            icon: super::reorder::Icon::Glyph(library.kind.icon()),
            on: !hidden.contains(&library.id),
            open: true,
            enabled: true,
        })
        .collect();
    let mut done = super::reorder::Done::default();
    super::scoped::group_for(ui, super::NAV_LIBRARIES, seen, |ui| {
        done = super::reorder::show(ui, &rows);
    });
    super::note(
        ui,
        "Libraries that are off stay a click away: behind the Libraries button at the top bar's end, and in the sidebar.",
    );
    if let Some((id, on)) = done.switched {
        now.retain(|hidden_id| *hidden_id != id);
        if !on {
            now.push(id);
        }
    }
    if now != hidden {
        shown.hidden = Some(now);
    }
    shown.order = done.order;
}

/// The server as a card: a large server tile, its name as the page's title,
/// its address, and — for the server in this window, the one Koi has asked
/// — its Jellyfin version with a green check when Koi supports it, or what
/// to do when it doesn't.
fn card(ui: &mut egui::Ui, name: &str, address: &str, version: Option<&super::Jellyfin>) {
    use eframe::egui::{Align2, Rect, Sense, Vec2, pos2};
    let (heading, caption) = (text::title(), text::caption());
    let lines = text::line_height(heading.size)
        + tokens::CARD_LINE_GAP
        + text::line_height(caption.size)
        + version.map_or(0.0, |_| {
            tokens::CARD_LINE_GAP + text::line_height(caption.size)
        });
    let height = lines.max(tokens::CARD_TILE) + 2.0 * tokens::CARD_PAD;
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, name));
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter();
    painter.rect_filled(rect, crate::ui::tokens::radius::PANEL, color::group());
    let tile = Rect::from_min_size(
        pos2(
            rect.left() + tokens::CARD_PAD,
            rect.center().y - tokens::CARD_TILE * 0.5,
        ),
        Vec2::splat(tokens::CARD_TILE),
    );
    painter.rect_filled(tile, tokens::CARD_TILE * 0.25, color::TILE);
    crate::ui::label::draw(
        painter,
        tile.center(),
        Align2::CENTER_CENTER,
        &lucide::SERVER.to_string(),
        crate::widgets::icon::font(tokens::CARD_TILE * 0.5),
        color::ON_TILE,
    );
    let x = tile.right() + tokens::CARD_PAD;
    let room = rect.right() - tokens::CARD_PAD - x;
    let mut y = rect.center().y - lines * 0.5;
    let line = |words: &str, font: egui::FontId, ink: egui::Color32, y: &mut f32| {
        let size = font.size;
        let fitted = crate::ui::label::fit(ui, words, &font, room);
        let drawn =
            crate::ui::label::draw(painter, pos2(x, *y), Align2::LEFT_TOP, &fitted, font, ink);
        *y += text::line_height(size) + tokens::CARD_LINE_GAP;
        drawn
    };
    line(name, heading, color::primary(), &mut y);
    line(address, caption.clone(), color::secondary(), &mut y);
    let Some(version) = version else {
        return;
    };
    let (mark, words) = jellyfin(version);
    let mut at = x;
    if let Some((glyph, ink)) = mark {
        let drawn = crate::ui::label::draw(
            painter,
            pos2(at, y),
            Align2::LEFT_TOP,
            &glyph.to_string(),
            crate::widgets::icon::font(text::symbol(caption.size)),
            ink,
        );
        at = drawn.right() + tokens::CARD_LINE_GAP * 1.5;
    }
    crate::ui::label::draw(
        painter,
        pos2(at, y),
        Align2::LEFT_TOP,
        &words,
        caption,
        color::secondary(),
    );
}

/// The server's Jellyfin version in words, and the mark before them: a
/// green check when Koi supports it, a warning when it is too old.
fn jellyfin(version: &super::Jellyfin) -> (Option<(char, egui::Color32)>, String) {
    use super::{Jellyfin, Support};
    let named = match version {
        Jellyfin::Said(version) => format!("Jellyfin {version}"),
        Jellyfin::Asking => return (None, "Jellyfin …".to_owned()),
        Jellyfin::Unknown => "Jellyfin".to_owned(),
    };
    match (version, version.support()) {
        (_, Support::Supported) => (
            Some((lucide::BADGE_CHECK, color::POSITIVE)),
            format!("{named} · Supported"),
        ),
        (_, Support::Older) => (
            Some((lucide::TRIANGLE_ALERT, color::DESTRUCTIVE)),
            format!("{named} · Update to 10.11 or newer"),
        ),
        (Jellyfin::Said(_), Support::Unknown) => (
            Some((lucide::CIRCLE_HELP, color::secondary())),
            format!("{named} · Not tested with Koi yet"),
        ),
        (_, Support::Unknown) => (None, "Jellyfin version unknown".to_owned()),
    }
}

/// A warning under a group: small words after a warning sign, lined up
/// with a note's.
fn warn(ui: &mut egui::Ui, words: &str) {
    ui.add_space(tokens::HEADING_GAP);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = list::GAP * 0.5;
        ui.add_space(list::PAD_X);
        let font = text::caption();
        ui.label(
            egui::RichText::new(lucide::TRIANGLE_ALERT.to_string())
                .font(crate::widgets::icon::font(text::symbol(font.size)))
                .color(color::secondary()),
        );
        ui.add(
            egui::Label::new(
                egui::RichText::new(words)
                    .font(font)
                    .color(color::tertiary()),
            )
            .wrap(),
        );
    });
}

#[cfg(test)]
mod tests {
    use super::{Saved, servers};

    fn saved(id: &str, server: &str) -> Saved {
        Saved {
            id: id.to_owned(),
            user: id.to_owned(),
            server: server.to_owned(),
            server_name: server.to_owned(),
            used: String::new(),
            current: false,
            picture: None,
        }
    }

    /// Accounts on one server are listed under it, once, in the order the
    /// server's first account came.
    #[test]
    fn accounts_are_grouped_by_their_server() {
        let accounts = [saved("a", "home"), saved("b", "away"), saved("c", "home")];
        let listed: Vec<(&str, Vec<&str>)> = servers(&accounts)
            .iter()
            .map(|s| {
                (
                    s.address,
                    s.accounts.iter().map(|a| a.id.as_str()).collect(),
                )
            })
            .collect();
        assert_eq!(listed, [("home", vec!["a", "c"]), ("away", vec!["b"])]);
    }
}
