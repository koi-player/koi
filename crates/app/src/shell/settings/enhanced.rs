//! Settings → Koi Enhanced: the companion server plugin, as this server has
//! it. Not installed, the page sells it: what it would add, each shown in a
//! small preview, and how to get it (the admin installs it; anyone else
//! asks the admin). Installed, it lists what is on here, each leading to
//! where it is used in Koi, and what isn't, saying why. Either way it says
//! when the server was last asked, and can ask again: an admin who has just
//! installed it shouldn't need to restart Koi.

use eframe::egui::{self, Align, Color32, Layout, Rect, Sense, Vec2, pos2};

use super::{Section, Seen, Shown, group, note, separator};
use crate::enhanced::{Answer, Enhanced, FEATURES, Feature, Status};
use crate::ratings::{self, Badge};
use crate::ui::components::Button;
use crate::ui::label;
use crate::ui::marks::Mark;
use crate::ui::tokens::{Size, color, radius, text};
use crate::widgets::icon::{self, lucide};

/// Koi's plugin repository: added once in Jellyfin's Dashboard, it puts
/// Koi Enhanced in the server's plugin catalog.
const REPOSITORY: &str = "https://koi-player.app/repository.json";

/// Features the plugin has that Koi doesn't use yet: offered as coming,
/// never listed as on.
const COMING: [&str; 2] = ["requests", "upcoming"];

/// The plugin's features Koi already uses. The rest are on their way: the
/// page offers them as soon, so nobody goes looking for them.
const IN_KOI: [&str; 1] = ["ratings"];

/// The tag on a feature Koi doesn't use yet.
const SOON: &str = "Soon";

/// The button that asks the server again.
pub(super) const CHECK_AGAIN: &str = "Check again";

/// How long after an answer the server can be asked again.
const COOLDOWN: std::time::Duration = std::time::Duration::from_secs(10);

pub(super) fn show(ui: &mut egui::Ui, seen: &Seen<'_>, shown: &mut Shown) {
    let enhanced = seen.enhanced;
    header(ui, seen, shown);
    match &enhanced.answer {
        Answer::Installed(_) => {
            // This Koi and the plugin don't work together: every feature
            // reads Needs update, and this says which one to update.
            if let Some(words) = enhanced.fit.explained() {
                note(ui, &words);
            }
            installed(ui, seen, shown);
        }
        Answer::NotInstalled => {
            upsell(ui);
            get_it(ui, seen, shown);
        }
        Answer::Unreachable => note(
            ui,
            "Koi couldn't ask this server. Check that it's online, then check again.",
        ),
        Answer::Asking => {}
    }
}

/// The plugin's mark, what it is, where this server stands, when it was
/// asked, and the way to ask again.
fn header(ui: &mut egui::Ui, seen: &Seen<'_>, shown: &mut Shown) {
    let enhanced = seen.enhanced;
    let server = if seen.server.name.is_empty() {
        "this server"
    } else {
        seen.server.name.as_str()
    };
    let (title, mut pill, mut tone) = match &enhanced.answer {
        Answer::Installed(info) => (
            format!("Koi Enhanced is on {server}"),
            format!("Installed · version {}", info.version),
            color::POSITIVE,
        ),
        Answer::NotInstalled => (
            "A free plugin for your Jellyfin server".to_owned(),
            format!("Not on {server}"),
            color::CAUTION,
        ),
        Answer::Unreachable => (
            "Koi Enhanced".to_owned(),
            format!("Couldn't reach {server}"),
            color::DESTRUCTIVE,
        ),
        Answer::Asking => (
            "Koi Enhanced".to_owned(),
            format!("Asking {server}…"),
            color::secondary(),
        ),
    };
    // Asked again, only the pill says so: the rest stays as it was until
    // the answer comes, so the page doesn't jump.
    if enhanced.asking {
        pill = format!("Checking {server}…");
        tone = color::secondary();
    }
    // A check just made can't be made again at once: the server's answer
    // won't have changed, and each press would reload the page.
    let resting = enhanced
        .checked
        .map(|at| COOLDOWN.saturating_sub(at.elapsed()))
        .filter(|left| !left.is_zero());
    if let Some(left) = resting {
        ui.ctx().request_repaint_after(left);
    }
    let can_check = enhanced.answer != Answer::Asking && !enhanced.asking && resting.is_none();
    group(ui, None, |ui| {
        ui.add_space(PAD);
        ui.horizontal(|ui| {
            ui.add_space(PAD);
            mark(ui);
            ui.add_space(PAD);
            // The button first, from the right, so the words wrap in the
            // room left of it instead of running under it.
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                ui.add_space(PAD);
                let button = Button::glass(CHECK_AGAIN)
                    .icon(lucide::REFRESH_CW)
                    .size(Size::Small);
                if ui.add_enabled(can_check, button).clicked() {
                    shown.check_enhanced = true;
                }
                ui.add_space(PAD);
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    label::show(ui, title, text::headline(), color::primary());
                    if enhanced.answer == Answer::NotInstalled {
                        label::show(
                            ui,
                            "It adds what Jellyfin can't do on its own. Installed once on \
                             the server, it works for everyone who uses Koi there.",
                            text::callout(),
                            color::secondary(),
                        );
                    }
                    ui.horizontal(|ui| {
                        status_pill(ui, &pill, tone);
                        if let Some(at) = enhanced.checked {
                            label::show(ui, checked(at), text::caption(), color::tertiary());
                        }
                    });
                });
            });
        });
        ui.add_space(PAD);
    });
}

/// "Checked just now", "Checked 3 minutes ago".
fn checked(at: std::time::Instant) -> String {
    let minutes = at.elapsed().as_secs() / 60;
    match minutes {
        0 => "Checked just now".to_owned(),
        1 => "Checked a minute ago".to_owned(),
        n if n < 60 => format!("Checked {n} minutes ago"),
        n => format!("Checked {} hours ago", n / 60),
    }
}

/// The plugin's mark: a plug on an accent tile.
fn mark(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(MARK), Sense::hover());
    ui.painter().rect_filled(rect, MARK * 0.25, color::ACCENT);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        lucide::PLUG,
        icon::font(MARK * 0.5),
        color::ON_TILE,
    );
}

/// A small capsule saying where this server stands, a dot in `tone`.
fn status_pill(ui: &mut egui::Ui, words: &str, tone: Color32) {
    let font = text::caption();
    let size = label::measure(ui, words, font.clone());
    let dot = 7.0;
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(PILL_X * 2.0 + dot + 6.0 + size.x, size.y + PILL_Y * 2.0),
        Sense::hover(),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
    let painter = ui.painter();
    painter.rect_filled(rect, rect.height() * 0.5, tone.gamma_multiply(0.16));
    painter.circle_filled(
        pos2(rect.left() + PILL_X + dot * 0.5, rect.center().y),
        dot * 0.5,
        tone,
    );
    let _ = label::draw(
        painter,
        pos2(rect.left() + PILL_X + dot + 6.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        words,
        font,
        tone,
    );
}

/// Draws a card's small preview into the space it is given.
type Preview = fn(&egui::Painter, Rect);

/// What it would add, two cards to a row, each with a small preview drawn
/// from the app's own pieces.
fn upsell(ui: &mut egui::Ui) {
    ui.add_space(super::tokens::GROUP_GAP);
    label::show(
        ui,
        "Do more with your server",
        text::title(),
        color::primary(),
    );
    let cards: [(&str, &str, Option<&str>, Preview); 4] = [
        (
            "More ratings",
            "Pick ratings from your favourite sites, like IMDb, Letterboxd and \
             Metacritic, and open any of them with a click.",
            None,
            preview_ratings,
        ),
        (
            "Improved watch parties",
            "Watch together and see who's ready and who's still loading, \
             so everyone starts at the same moment.",
            Some(SOON),
            preview_group,
        ),
        (
            "Control where your views sync",
            "Link Trakt and Letterboxd, and choose what gets logged where.",
            Some(SOON),
            preview_linked,
        ),
        (
            "Integration with Seerr",
            "Request what isn't on the server yet, right from Koi, and follow it \
             until it's ready to watch.",
            Some(SOON),
            preview_request,
        ),
    ];
    for pair in cards.chunks(2) {
        ui.add_space(CARD_GAP);
        ui.columns(2, |columns| {
            for (column, (name, what, tag, preview)) in columns.iter_mut().zip(pair) {
                card(column, name, what, *tag, *preview);
            }
        });
    }
}

/// One feature as a card: its preview, its name (and a tag) and a line.
fn card(
    ui: &mut egui::Ui,
    name: &str,
    what: &str,
    tag: Option<&str>,
    preview: fn(&egui::Painter, Rect),
) {
    egui::Frame::NONE
        .fill(color::group())
        .corner_radius(radius::PANEL)
        .inner_margin(egui::Margin::same(CARD_PAD))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Columns lay out justified, which stretches the gaps between
            // words of a wrapped line; a card reads ragged-right.
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                let (rect, _) = ui
                    .allocate_exact_size(Vec2::new(ui.available_width(), PREVIEW), Sense::hover());
                ui.painter()
                    .rect_filled(rect, radius::PANEL * 0.75, color::page());
                let inner = rect.shrink(14.0);
                // A narrow window would push a preview past its box.
                preview(&ui.painter().with_clip_rect(inner), inner);
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    label::show(ui, name, text::headline(), color::primary());
                    if let Some(tag) = tag {
                        status_pill(ui, tag, color::secondary());
                    }
                });
                label::show(ui, what, text::callout(), color::secondary());
            });
        });
}

/// A film's ratings, as Home and the cards show them.
fn preview_ratings(painter: &egui::Painter, rect: Rect) {
    let ctx = painter.ctx().clone();
    let _ = label::draw(
        painter,
        rect.left_top(),
        egui::Align2::LEFT_TOP,
        "Dune: Part Two · 2024",
        text::caption(),
        color::secondary(),
    );
    let y = rect.center().y + 10.0;
    let mut left = rect.left();
    // Three fit a half-width card; the line under it names the rest.
    for (mark, score) in [
        (Mark::Imdb, "8.5"),
        (Mark::Fresh, "92%"),
        (Mark::Letterboxd, "4.4"),
    ] {
        left += ratings::paint_badge(&ctx, painter, Badge::Mark(mark), left, y, 18.0) + 6.0;
        let drawn = label::draw(
            painter,
            pos2(left, y),
            egui::Align2::LEFT_CENTER,
            score,
            text::callout_medium(),
            color::primary(),
        );
        left = drawn.right() + 16.0;
    }
}

/// A watch-together group: who is ready and who isn't.
fn preview_group(painter: &egui::Painter, rect: Rect) {
    let rows = [
        ("Sam", "Ready", color::POSITIVE),
        ("Noor", "Ready", color::POSITIVE),
        ("Alex", "Still loading", color::CAUTION),
    ];
    let step = rect.height() / 3.0;
    for (n, (name, state, tone)) in rows.into_iter().enumerate() {
        #[allow(clippy::cast_precision_loss, reason = "three rows")]
        let y = rect.top() + step * (n as f32 + 0.5);
        painter.circle_filled(
            pos2(rect.left() + 11.0, y),
            11.0,
            color::ACCENT.gamma_multiply(0.6),
        );
        let _ = label::draw(
            painter,
            pos2(rect.left() + 32.0, y),
            egui::Align2::LEFT_CENTER,
            name,
            text::caption(),
            color::primary(),
        );
        let _ = label::draw(
            painter,
            pos2(rect.right(), y),
            egui::Align2::RIGHT_CENTER,
            state,
            text::caption(),
            tone,
        );
    }
}

/// What was just watched, logged on Trakt and Letterboxd.
fn preview_linked(painter: &egui::Painter, rect: Rect) {
    let ctx = painter.ctx().clone();
    for (n, (mark, name, done)) in [
        (Mark::Trakt, "Trakt", "Logged Dune: Part Two"),
        (Mark::Letterboxd, "Letterboxd", "Diary updated"),
    ]
    .into_iter()
    .enumerate()
    {
        #[allow(clippy::cast_precision_loss, reason = "two rows")]
        let y = rect.top() + rect.height() * (0.3 + 0.4 * n as f32);
        let wide = ratings::paint_badge(&ctx, painter, Badge::Mark(mark), rect.left(), y, 18.0);
        let _ = label::draw(
            painter,
            pos2(rect.left() + wide + 10.0, y),
            egui::Align2::LEFT_CENTER,
            name,
            text::caption(),
            color::primary(),
        );
        let _ = label::draw(
            painter,
            pos2(rect.right(), y),
            egui::Align2::RIGHT_CENTER,
            done,
            text::caption(),
            color::secondary(),
        );
    }
}

/// A request on its way: its name and how far it has downloaded.
fn preview_request(painter: &egui::Painter, rect: Rect) {
    let y = rect.top() + rect.height() * 0.3;
    let _ = label::draw(
        painter,
        pos2(rect.left(), y),
        egui::Align2::LEFT_CENTER,
        "Severance · Season 3",
        text::caption(),
        color::primary(),
    );
    let _ = label::draw(
        painter,
        pos2(rect.right(), y),
        egui::Align2::RIGHT_CENTER,
        "64%",
        text::caption(),
        color::secondary(),
    );
    let bar = Rect::from_min_size(
        pos2(rect.left(), rect.center().y + 2.0),
        Vec2::new(rect.width(), 6.0),
    );
    painter.rect_filled(bar, 3.0, color::separator());
    painter.rect_filled(
        Rect::from_min_size(bar.min, Vec2::new(bar.width() * 0.64, bar.height())),
        3.0,
        color::ACCENT,
    );
    let _ = label::draw(
        painter,
        pos2(rect.left(), rect.bottom() - 4.0),
        egui::Align2::LEFT_BOTTOM,
        "Requested by you · downloading",
        text::caption(),
        color::secondary(),
    );
}

/// How this server gets it: its admin installs it. An admin is told how
/// and sent to the Dashboard; anyone else gets a note to send the admin.
fn get_it(ui: &mut egui::Ui, seen: &Seen<'_>, shown: &mut Shown) {
    ui.add_space(super::tokens::GROUP_GAP);
    label::show(ui, "How to get it", text::title(), color::primary());
    ui.add_space(CARD_GAP);
    egui::Frame::NONE
        .fill(color::group())
        .corner_radius(radius::PANEL)
        .inner_margin(egui::Margin::same(CARD_PAD))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 10.0;
            if seen.enhanced.admin {
                ui.spacing_mut().item_spacing.y = STEP_GAP;
                label::show(
                    ui,
                    "You run this server, so you can install it in three steps.",
                    text::callout(),
                    color::secondary(),
                );
                step(
                    ui,
                    1,
                    "Add Koi's repository",
                    "In Jellyfin's Dashboard, under Plugins → Repositories.",
                    |ui| {
                        repository(ui);
                        if ui
                            .add(
                                Button::glass("Open Repositories")
                                    .icon(lucide::EXTERNAL_LINK)
                                    .size(Size::Small),
                            )
                            .clicked()
                        {
                            shown.link = Some(repositories(&seen.server.address));
                        }
                    },
                );
                step(
                    ui,
                    2,
                    "Install Koi Enhanced",
                    "It's in the Catalog, under Plugins.",
                    |_| {},
                );
                step(
                    ui,
                    3,
                    "Restart the server",
                    "Then press Check again at the top of this page.",
                    |_| {},
                );
            } else {
                label::show(
                    ui,
                    "Your server's admin installs it, once, for everyone. Send them a note:",
                    text::callout(),
                    color::secondary(),
                );
                let message = message();
                egui::Frame::NONE
                    .fill(color::page())
                    .corner_radius(radius::PANEL * 0.75)
                    .inner_margin(egui::Margin::same(CARD_PAD))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        label::show(ui, &message, text::callout(), color::primary());
                    });
                if ui
                    .add(Button::tinted("Copy this message").icon(lucide::COPY))
                    .clicked()
                {
                    ui.ctx().copy_text(message);
                }
            }
        });
}

/// One numbered step: its number on an accent disc, what to do, where, and
/// anything it needs under that.
fn step(ui: &mut egui::Ui, n: u8, what: &str, line: &str, more: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal_top(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(STEP_DISC), Sense::hover());
        ui.painter()
            .circle_filled(rect.center(), STEP_DISC * 0.5, color::ACCENT);
        let _ = label::draw(
            ui.painter(),
            rect.center(),
            egui::Align2::CENTER_CENTER,
            &n.to_string(),
            text::callout_medium(),
            color::ON_TILE,
        );
        ui.add_space(STEP_INDENT - STEP_DISC);
        ui.with_layout(Layout::top_down(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            label::show(ui, what, text::headline(), color::primary());
            label::show(ui, line, text::callout(), color::secondary());
            ui.spacing_mut().item_spacing.y = 8.0;
            more(ui);
        });
    });
}

/// The repository's address in a well, with a button that copies it and
/// says so for a moment after.
fn repository(ui: &mut egui::Ui) {
    let id = egui::Id::unique("settings-enhanced-copied");
    let copied = ui
        .data(|data| data.get_temp::<f64>(id))
        .map(|at| ui.input(|input| input.time) - at)
        .filter(|ago| *ago < COPIED_FOR);
    egui::Frame::NONE
        .fill(color::page())
        .corner_radius(radius::PANEL * 0.5)
        .inner_margin(egui::Margin::symmetric(CARD_PAD, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (words, mark) = if copied.is_some() {
                        ("Copied", lucide::CHECK)
                    } else {
                        ("Copy", lucide::COPY)
                    };
                    if ui
                        .add(Button::tinted(words).icon(mark).size(Size::Small))
                        .clicked()
                    {
                        ui.ctx().copy_text(REPOSITORY.to_owned());
                        let now = ui.input(|input| input.time);
                        ui.data_mut(|data| data.insert_temp(id, now));
                    }
                    if let Some(ago) = copied {
                        ui.ctx()
                            .request_repaint_after(std::time::Duration::from_secs_f64(
                                COPIED_FOR - ago,
                            ));
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        label::show(ui, REPOSITORY, text::callout(), color::primary());
                    });
                });
            });
        });
}

/// The note for an admin, with what they need to install it.
fn message() -> String {
    format!(
        "Could you add the Koi Enhanced plugin to our Jellyfin server? It's free, and \
         adds ratings from more sites, better watch parties, and Trakt and Letterboxd \
         syncing. In the Dashboard, add {REPOSITORY} under Plugins → Repositories, \
         then install Koi Enhanced from the Catalog and restart the server."
    )
}

/// The server's Dashboard, where its plugins are.
fn dashboard(address: &str) -> String {
    format!("{}/web/#/dashboard/plugins", address.trim_end_matches('/'))
}

/// Koi Enhanced's own settings page in the Dashboard, where its features
/// are turned on or off.
fn plugin_settings(address: &str) -> String {
    format!(
        "{}/web/#/configurationpage?name=Koi%20Enhanced",
        address.trim_end_matches('/')
    )
}

/// The Dashboard's list of plugin repositories, where Koi's is added.
fn repositories(address: &str) -> String {
    format!("{}/repositories", dashboard(address))
}

/// Where a feature that is on is used in Koi: the section, the heading it
/// lights there, and the line saying so.
fn place(id: &str) -> Option<(Section, &'static str, &'static str)> {
    match id {
        "ratings" => Some((
            Section::Ratings,
            super::ratings::SITES,
            "Choose which sites show, in Ratings",
        )),
        _ => None,
    }
}

/// Installed: what is on here, each leading to where it is used, then
/// what isn't and why; for an admin, the way to the plugin's own settings.
fn installed(ui: &mut egui::Ui, seen: &Seen<'_>, shown: &mut Shown) {
    let enhanced: &Enhanced = seen.enhanced;
    let (listed, soon): (Vec<&Feature>, Vec<&Feature>) = FEATURES
        .iter()
        .filter(|feature| !COMING.contains(&feature.id))
        .partition(|feature| IN_KOI.contains(&feature.id));
    let (on, off): (Vec<&Feature>, Vec<&Feature>) = listed
        .into_iter()
        .partition(|feature| enhanced.status(feature.id) == Status::On);
    if !on.is_empty() {
        group(ui, Some("On here"), |ui| {
            for (n, feature) in on.iter().enumerate() {
                if n > 0 {
                    separator(ui);
                }
                let place = place(feature.id);
                let row = super::row(feature.name)
                    .subtitle(place.map_or(feature.what, |(_, _, line)| line))
                    .icon(feature.icon)
                    .value(Status::On.short())
                    .chevron(place.is_some());
                let clicked = ui.add(row).clicked();
                if let (true, Some((section, heading, _))) = (clicked, place) {
                    shown.section = Some(section);
                    crate::ui::components::list_row::flash(ui.ctx(), heading);
                }
            }
        });
    }
    if !off.is_empty() {
        group(ui, Some("Not on here"), |ui| {
            for (n, feature) in off.iter().enumerate() {
                if n > 0 {
                    separator(ui);
                }
                let status = enhanced.status(feature.id);
                let why = match status {
                    Status::Off => "Disabled by your server's admin",
                    Status::NeedsSetup => "Your server's admin hasn't set this up yet",
                    _ => status.explained().unwrap_or(feature.what),
                };
                // An admin can do something about it: the plugin's page.
                let fixable =
                    seen.enhanced.admin && matches!(status, Status::Off | Status::NeedsSetup);
                let row = super::row(feature.name)
                    .subtitle(why)
                    .icon(feature.icon)
                    .value(status.short())
                    .chevron(fixable);
                if ui.add(row).clicked() && fixable {
                    shown.link = Some(plugin_settings(&seen.server.address));
                }
            }
        });
    }
    if !soon.is_empty() {
        group(ui, Some("Soon in Koi"), |ui| {
            for (n, feature) in soon.iter().enumerate() {
                if n > 0 {
                    separator(ui);
                }
                let row = super::row(feature.name)
                    .subtitle(feature.what)
                    .icon(feature.icon)
                    .value(SOON);
                let _ = ui.add(row);
            }
        });
    }
    if seen.enhanced.admin {
        group(ui, None, |ui| {
            let row = super::row("Manage on the server")
                .subtitle("Turn features on or off for everyone, in Jellyfin's Dashboard")
                .icon(lucide::SETTINGS)
                .chevron(true);
            if ui.add(row).clicked() {
                shown.link = Some(plugin_settings(&seen.server.address));
            }
        });
    }
}

/// Room inside the header and the cards, and between the cards.
const PAD: f32 = 18.0;
const CARD_PAD: i8 = 16;
const CARD_GAP: f32 = 12.0;
/// The plugin's mark, and a card's preview.
const MARK: f32 = 48.0;
const PREVIEW: f32 = 104.0;
/// Room inside a status pill.
const PILL_X: f32 = 10.0;
const PILL_Y: f32 = 3.0;
/// A step's number disc, where its words start, and the room between steps.
const STEP_DISC: f32 = 26.0;
const STEP_INDENT: f32 = 40.0;
const STEP_GAP: f32 = 16.0;
/// Seconds the copy button says "Copied".
const COPIED_FOR: f64 = 2.0;
