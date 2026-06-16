//! The connected app shell — collapsible sidebar + glass topbar + content
//! (docs/15 §15.7).
//!
//! egui panels: a left sidebar whose width springs between full and icon-only, a
//! glass topbar over the content region, and the content area rendering the active
//! [`Page`]. Full frameless window chrome remains a deferred follow-up.

use eframe::egui::load::SizedTexture;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontFamily, FontId, Frame, Id, Margin, Rect, Response,
    RichText, Sense, Stroke, pos2, vec2,
};

use crate::config::Account;
use crate::images::{ImageKey, ImageStore};
use crate::media::HomeData;
use crate::motion;
use crate::session::{ConnectedView, Page, UiAction};
use crate::theme;
use crate::widgets::icon::{self, lucide};
use crate::widgets::{Button, Input};

const SIDEBAR_FULL: f32 = 248.0;
const SIDEBAR_MIN: f32 = 72.0;
/// Horizontal centre of a sidebar icon, as an offset from the content rect's left
/// edge. Held fixed in both states (= the collapsed rail's centre: `SIDEBAR_MIN`
/// 72 − two 10px frame margins, halved) so icons never slide as the sidebar
/// springs open/closed — only the labels fade in/out beside them.
const NAV_ICON_CX: f32 = 26.0;
const TOPBAR_H: f32 = 58.0;
/// Avatar diameter in the sidebar footer.
const AVATAR_PX: f32 = 36.0;
/// Server-side avatar width to request (must match the prefetch in `crate::app`).
pub(crate) const AVATAR_REQ_W: u32 = 96;
const NAV: [(Page, char, &str); 4] = [
    (Page::Home, lucide::HOUSE, "Home"),
    (Page::Library, lucide::CLAPPERBOARD, "Library"),
    (Page::Search, lucide::SEARCH, "Search"),
    (Page::Settings, lucide::SETTINGS, "Settings"),
];

/// Draw the shell. Mutates `view` (active page, sidebar state, search) and returns
/// [`UiAction::Logout`] when the profile's log-out control is pressed. `home` /
/// `images` feed the Home page's content.
pub(crate) fn shell(
    ui: &mut egui::Ui,
    view: &mut ConnectedView,
    home: &HomeData,
    home_loading: bool,
    images: &ImageStore,
    accounts: &[Account],
) -> UiAction {
    let mut action = UiAction::None;

    // Spring the sidebar between icon-only and full width (the "jelly" collapse).
    let target = if view.sidebar_collapsed { 0.0 } else { 1.0 };
    let expand = motion::spring(ui.ctx(), Id::new("sidebar_expand"), target);
    let width = motion::lerp(SIDEBAR_MIN, SIDEBAR_FULL, expand.clamp(0.0, 1.0));

    egui::Panel::left("sidebar")
        .exact_size(width)
        .resizable(false)
        .frame(
            Frame::default()
                .fill(theme::BG_CHROME)
                .inner_margin(Margin::same(10)),
        )
        .show_inside(ui, |ui| {
            brand(ui, expand);
            egui::Panel::bottom("profile")
                .frame(Frame::default().inner_margin(Margin::same(2)))
                .show_separator_line(false)
                .show_inside(ui, |ui| {
                    if let Some(triggered) = profile(ui, view, accounts, images, expand) {
                        action = triggered;
                    }
                });
            ui.add_space(6.0);
            for (page, glyph, label) in NAV {
                if nav_item(ui, glyph, label, view.page == page, expand) {
                    view.page = page;
                }
            }
        });

    // Glass topbar across the content region.
    egui::Panel::top("topbar")
        .exact_size(TOPBAR_H)
        .frame(
            Frame::default()
                .fill(theme::GLASS_2)
                .inner_margin(Margin::symmetric(10, 8)),
        )
        .show_inside(ui, |ui| topbar(ui, view));

    // Remaining space = the content area.
    Frame::default()
        .inner_margin(Margin::same(24))
        .show(ui, |ui| content(ui, view, home, home_loading, images));

    action
}

fn brand(ui: &mut egui::Ui, expand: f32) {
    let e = expand.clamp(0.0, 1.0);
    let font = FontId::new(20.0, FontFamily::Name("display".into()));
    ui.add_space(8.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
    {
        let left = pos2(rect.left() + 6.0, rect.center().y);
        let painter = ui.painter();
        // The full "JellyRS" fades in while the collapsed "J" mark fades out — a
        // cross-fade at the same origin, so the wordmark never pops on collapse.
        if e > 0.01 {
            let jelly = painter.text(
                left,
                Align2::LEFT_CENTER,
                "Jelly",
                font.clone(),
                theme::TEXT_STRONG.gamma_multiply(e),
            );
            painter.text(
                pos2(jelly.right(), left.y),
                Align2::LEFT_CENTER,
                "RS",
                font.clone(),
                theme::BRAND.gamma_multiply(e),
            );
        }
        if e < 0.99 {
            painter.text(
                left,
                Align2::LEFT_CENTER,
                "J",
                font,
                theme::BRAND.gamma_multiply(1.0 - e),
            );
        }
    }
    ui.add_space(10.0);
}

/// A sidebar nav row. The icon recenters and the label fades as the sidebar
/// collapses (`expand`: 1 = full, 0 = icon-only).
fn nav_item(ui: &mut egui::Ui, glyph: char, label: &str, active: bool, expand: f32) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
    let hover_t = motion::ease_out(ui.ctx().animate_bool_with_time(
        ui.id().with(label),
        response.hovered(),
        motion::DUR_FAST,
    ));
    let radius = CornerRadius::same(theme::R_MD);
    let bg = if active {
        theme::BRAND_SOFT
    } else {
        theme::mix(Color32::TRANSPARENT, theme::SURFACE_1, hover_t)
    };
    let fg = if active {
        theme::VIOLET_200
    } else {
        theme::mix(theme::TEXT_SECONDARY, theme::TEXT_STRONG, hover_t)
    };
    let e = expand.clamp(0.0, 1.0);

    let painter = ui.painter();
    painter.rect_filled(rect, radius, bg);
    if active {
        let pill =
            Rect::from_center_size(pos2(rect.left() + 3.0, rect.center().y), vec2(3.0, 18.0));
        painter.rect_filled(pill, CornerRadius::same(theme::R_XS), theme::BRAND);
    }
    let icon_x = rect.left() + NAV_ICON_CX;
    painter.text(
        pos2(icon_x, rect.center().y),
        Align2::CENTER_CENTER,
        glyph,
        icon::font(19.0),
        fg,
    );
    if e > 0.05 {
        painter.text(
            pos2(rect.left() + 52.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::new(14.5, FontFamily::Name("sans-semibold".into())),
            fg.gamma_multiply(e),
        );
    }
    // When collapsed, a hover tooltip stands in for the hidden label.
    let response = if e < 0.5 {
        response.on_hover_text(label)
    } else {
        response
    };
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

/// The sidebar footer: the active account (avatar + name + server) doubling as an
/// account-switcher toggle, plus a log-out control. Returns a [`UiAction`] when one
/// is triggered. `expand`: 1 = full, 0 = icon-only.
fn profile(
    ui: &mut egui::Ui,
    view: &ConnectedView,
    accounts: &[Account],
    images: &ImageStore,
    expand: f32,
) -> Option<UiAction> {
    let mut action = None;
    ui.add_space(2.0);
    if expand > 0.5 {
        ui.separator();
        ui.add_space(4.0);
        // The full-width profile row toggles a floating account switcher (a popup,
        // so opening it never resizes the panel).
        let row = account_row(ui, &view.account, images, AVATAR_PX, false);
        if let Some(switched) = account_switcher(&row, accounts, &view.account.id, images) {
            action = Some(switched);
        }
        ui.add_space(6.0);
        if ui
            .add(
                Button::new("Log out")
                    .ghost()
                    .full_width(true)
                    .icon(lucide::LOG_OUT),
            )
            .clicked()
        {
            action = Some(UiAction::Logout);
        }
    } else {
        // Collapsed: avatar + log-out icon, pinned to the nav-icon column so they
        // don't slide as the sidebar springs; both carry hover tooltips.
        ui.horizontal(|ui| {
            ui.add_space(NAV_ICON_CX - AVATAR_PX / 2.0);
            let row = avatar(ui, AVATAR_PX, &view.account, images)
                .interact(Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(format!(
                    "{} · {}",
                    account_name(&view.account),
                    server_host(&view.account.server_url)
                ));
            if let Some(switched) = account_switcher(&row, accounts, &view.account.id, images) {
                action = Some(switched);
            }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add_space(NAV_ICON_CX - 17.0);
            let logout = ui.add(icon::IconButton::new(lucide::LOG_OUT));
            if logout.clicked() {
                action = Some(UiAction::Logout);
            }
            let _ = logout.on_hover_text("Log out");
        });
    }
    action
}

/// A floating popup (anchored above `toggle`) listing every signed-in account —
/// the active one disabled (not-allowed cursor) — plus an "Add account" action.
fn account_switcher(
    toggle: &Response,
    accounts: &[Account],
    active_id: &str,
    images: &ImageStore,
) -> Option<UiAction> {
    egui::Popup::from_toggle_button_response(toggle)
        .align(egui::RectAlign::TOP_START)
        .gap(6.0)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
        .show(|ui| {
            ui.set_min_width(208.0);
            let mut action = None;
            for account in accounts {
                let active = account.id == active_id;
                let row = account_row(ui, account, images, 28.0, active);
                if row.clicked() && !active {
                    action = Some(UiAction::SwitchAccount(account.id.clone()));
                }
                ui.add_space(2.0);
            }
            ui.separator();
            if ui
                .add(
                    Button::new("Add account")
                        .ghost()
                        .full_width(true)
                        .icon(lucide::PLUS),
                )
                .clicked()
            {
                action = Some(UiAction::AddAccount);
            }
            action
        })
        .and_then(|inner| inner.inner)
}

/// Draw `account`'s avatar (its Primary image, or initials) as a circle filling a
/// `size`×`size` box. The returned response is hover-sensed (for tooltips); add
/// `.interact(Sense::click())` to make it clickable.
fn avatar(ui: &mut egui::Ui, size: f32, account: &Account, images: &ImageStore) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    paint_avatar(ui, rect, account, images);
    response
}

/// Paint `account`'s avatar (its Primary image, or initials) as a circle filling
/// `rect`, without allocating any layout space.
fn paint_avatar(ui: &egui::Ui, rect: Rect, account: &Account, images: &ImageStore) {
    let texture = if account.user_id.is_empty() {
        None
    } else {
        images.texture(&ImageKey::user(&account.user_id, AVATAR_REQ_W))
    };
    if let Some(texture) = texture {
        // A circle via an over-large corner radius (egui clamps it to half the side).
        egui::Image::new(SizedTexture::new(texture.id(), rect.size()))
            .corner_radius(CornerRadius::same(64))
            .paint_at(ui, rect);
    } else {
        let painter = ui.painter();
        painter.circle_filled(rect.center(), rect.width() / 2.0, theme::SURFACE_2);
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            initials(&account.user_name),
            FontId::new(rect.width() * 0.4, FontFamily::Name("sans-semibold".into())),
            theme::TEXT_SECONDARY,
        );
    }
}

/// A full-width, clickable account row — avatar + a **truncated** name/server
/// column — with a hover highlight. `active` marks the current account
/// (highlighted, not-allowed cursor, no hover fill).
fn account_row(
    ui: &mut egui::Ui,
    account: &Account,
    images: &ImageStore,
    avatar_px: f32,
    active: bool,
) -> Response {
    let height = avatar_px + 12.0;
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    let response = response.on_hover_cursor(if active {
        egui::CursorIcon::NotAllowed
    } else {
        egui::CursorIcon::PointingHand
    });

    if !active {
        let hover = motion::ease_out(ui.ctx().animate_bool_with_time(
            response.id,
            response.hovered(),
            motion::DUR_FAST,
        ));
        if hover > 0.01 {
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(theme::R_MD),
                theme::mix(Color32::TRANSPARENT, theme::SURFACE_1, hover),
            );
        }
    }

    // Content overlaid in the (already-allocated) row rect: the avatar plus a
    // truncated name/server column, vertically centred by the row layout.
    let name_color = if active {
        theme::VIOLET_200
    } else {
        theme::TEXT_DEFAULT
    };
    let mut content = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(vec2(6.0, 0.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let _ = avatar(&mut content, avatar_px, account, images);
    content.add_space(8.0);
    content.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        ui.add(
            egui::Label::new(
                RichText::new(account_name(account))
                    .strong()
                    .color(name_color),
            )
            .truncate()
            .selectable(false),
        );
        ui.add(
            egui::Label::new(
                RichText::new(server_host(&account.server_url))
                    .small()
                    .color(theme::TEXT_MUTED),
            )
            .truncate()
            .selectable(false),
        );
    });
    response
}

/// Up to two uppercase initials from a display name (falls back to `?`).
fn initials(name: &str) -> String {
    let mut letters = name
        .split_whitespace()
        .filter_map(|word| word.chars().next());
    let first = letters.next().unwrap_or('?');
    match letters.next() {
        Some(second) => format!("{}{}", first.to_uppercase(), second.to_uppercase()),
        None => first.to_uppercase().to_string(),
    }
}

/// The account's display name, or a neutral fallback when empty.
fn account_name(account: &Account) -> &str {
    if account.user_name.is_empty() {
        "Account"
    } else {
        account.user_name.as_str()
    }
}

fn topbar(ui: &mut egui::Ui, view: &mut ConnectedView) {
    // Bottom hairline to delineate the glass bar from the content.
    let bottom = ui.max_rect().bottom();
    ui.painter().hline(
        ui.max_rect().x_range(),
        bottom,
        Stroke::new(1.0, theme::BORDER_SOFT),
    );

    ui.horizontal_centered(|ui| {
        if ui.add(icon::IconButton::new(lucide::PANEL_LEFT)).clicked() {
            view.sidebar_collapsed = !view.sidebar_collapsed;
        }
        ui.add(icon::IconButton::new(lucide::CHEVRON_LEFT));
        ui.add(icon::IconButton::new(lucide::CHEVRON_RIGHT));
        ui.add_space(6.0);
        let search_w = (ui.available_width() - 52.0).clamp(160.0, 520.0);
        ui.add(
            Input::new(&mut view.search)
                .pill()
                .icon(lucide::SEARCH)
                .placeholder("Search your library…")
                .desired_width(search_w),
        );
        ui.add(icon::IconButton::new(lucide::SETTINGS));
    });
}

fn content(
    ui: &mut egui::Ui,
    view: &ConnectedView,
    home: &HomeData,
    home_loading: bool,
    images: &ImageStore,
) {
    match view.page {
        Page::Home => {
            crate::home::render(ui, &view.account.user_name, home, home_loading, images);
        }
        other => {
            ui.heading(other.title());
            ui.add_space(8.0);
            ui.label(RichText::new("Coming soon.").color(theme::TEXT_MUTED));
        }
    }
}

/// A compact host label for the sidebar (drops the scheme and trailing slash).
fn server_host(url: &str) -> String {
    url.trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_owned()
}
