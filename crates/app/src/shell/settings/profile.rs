//! Settings → Profile: the signed-in person, at the top of
//! Settings as System Settings puts the account. Their picture large (a
//! press changes it; pointed at, it says so, and offers a bin on its lower
//! edge), their name, server, role and last sign-in; then signing another
//! device in, the devices signed in, the password (changed in a dialog),
//! signing out, and linked accounts. What is asked goes to the app
//! ([`Ask`]), which talks to the server off this thread.

mod crop;
mod devices;
mod logos;

use eframe::egui::{self, Align2, Color32, CursorIcon, Rect, Sense, UiBuilder, Vec2, pos2};

use super::{Seen, Shown, group, separator};
use crate::shell::account::Ask as AccountAsk;
use crate::ui::components::{
    Button, ButtonKind, Dialog, IconButton, Progress, TextField, avatar_button::face,
};
use crate::ui::tokens::{Size, color, dialog, settings as tokens, space, text};
use crate::ui::{label, material};
use crate::widgets::icon::{self, lucide};

pub(crate) use devices::{Device, Known};

/// The controls' names, for tests and screen readers.
pub(crate) const CHANGE_PICTURE: &str = "Change picture";
pub(crate) const REMOVE_PICTURE: &str = "Remove picture";
pub(crate) const CURRENT_PASSWORD: &str = "Current password";
pub(crate) const NEW_PASSWORD: &str = "New password";
pub(crate) const CONFIRM_PASSWORD: &str = "Confirm new password";
/// The row's button, which opens the dialog (an ellipsis: more is asked
/// before anything happens).
pub(crate) const CHANGE_PASSWORD_OPEN: &str = "Change password…";
/// The dialog's own title and the button that goes ahead.
pub(crate) const CHANGE_PASSWORD: &str = "Change password";
pub(crate) const SIGN_OUT: &str = "Sign out";
/// The group of accounts elsewhere, which the Koi Enhanced page leads to.
pub(crate) const LINKED_ACCOUNTS: &str = "Linked accounts";
/// The crop dialog's title, its picture, its slider and its go-ahead.
pub(crate) const CROP: &str = "Choose the picture";
pub(crate) const CROP_AREA: &str = "Picture to crop";
pub(crate) const ZOOM: &str = "Size";
pub(crate) const USE_PICTURE: &str = "Use picture";

/// What the profile asks of the app.
#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Ask {
    /// Ask the server again what [`Facts`] shows.
    Refresh,
    /// Open the system's file picker; the picture chosen comes back to be
    /// cropped (`Seen::cropping`).
    ChoosePicture,
    /// Send this square of the chosen picture, `[left, top, side]` in its
    /// pixels, as their picture.
    UsePicture([u32; 3]),
    /// The chosen picture isn't wanted after all.
    CancelPicture,
    /// Take their picture away.
    RemovePicture,
    /// Change their password from `current` to `new`.
    Password { current: String, new: String },
    /// Sign in the device showing this Quick Connect code, as them.
    Authorize(String),
    /// Sign the devices with these ids out (administrators only): one
    /// from its row, or every one unused for a while.
    SignOutDevices(Vec<String>),
}

// By hand: the passwords are never written to a log.
impl std::fmt::Debug for Ask {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Refresh => f.write_str("Refresh"),
            Self::ChoosePicture => f.write_str("ChoosePicture"),
            Self::UsePicture(square) => write!(f, "UsePicture({square:?})"),
            Self::CancelPicture => f.write_str("CancelPicture"),
            Self::RemovePicture => f.write_str("RemovePicture"),
            Self::Password { .. } => f.write_str("Password { .. }"),
            Self::Authorize(_) => f.write_str("Authorize(..)"),
            Self::SignOutDevices(ids) => write!(f, "SignOutDevices({ids:?})"),
        }
    }
}

/// What the server says about the person, for the page: asked again each
/// time the page is gone to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Facts {
    /// Not asked yet.
    #[default]
    Unknown,
    /// Asked; nothing back yet.
    Asking,
    Known(Known),
}

impl Facts {
    fn known(&self) -> Option<&Known> {
        match self {
            Self::Known(known) => Some(known),
            Self::Unknown | Self::Asking => None,
        }
    }
}

/// The password dialog: whether it is open, and what has been typed. No
/// `Debug`: it holds passwords.
#[derive(Clone, Default)]
struct Form {
    open: bool,
    current: String,
    new: String,
    confirm: String,
}

pub(super) fn show(ui: &mut egui::Ui, seen: &Seen<'_>, shown: &mut Shown) {
    if *seen.profile == Facts::Unknown {
        shown.profile = Some(Ask::Refresh);
    }
    let known = seen.profile.known();
    header(ui, seen, known, shown);
    devices::sign_in_a_device(ui, known, shown);
    devices::signed_in(ui, seen.profile, shown);

    let me = seen.accounts.iter().find(|a| a.current);
    let id = ui.scope_id().with("profile-password");
    let mut form: Form = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    group(ui, None, |ui| {
        let _ = super::row("Password")
            .subtitle("Used to sign in")
            .icon(lucide::KEY_ROUND)
            .show_with(ui, |ui| {
                if ui
                    .add(Button::glass(CHANGE_PASSWORD_OPEN).size(Size::Small))
                    .clicked()
                {
                    form.open = true;
                }
            });
        separator(ui);
        let _ = super::row(SIGN_OUT)
            .subtitle("On this device only")
            .icon(lucide::LOG_OUT)
            .show_with(ui, |ui| {
                if let Some(account) = me
                    && ui.add(Button::plain(SIGN_OUT)).clicked()
                {
                    shown.account = Some(AccountAsk::SignOut(account.id.clone()));
                }
            });
    });
    devices::linked_accounts(ui);
    password(ui, &mut form, shown);
    ui.data_mut(|d| d.insert_temp(id, form));
    if let Some(picture) = seen.cropping {
        cropper(ui, picture, shown);
    }
}

/// The square of a chosen picture to use, over the picture itself, with
/// the circle it will be seen in. While it is open: the picture last
/// chosen, and where the square is over it.
#[derive(Clone, Copy)]
struct Cropping {
    open: bool,
    picture: egui::TextureId,
    crop: crop::Crop,
}

/// The dialog that opens once a picture is chosen: drag it to move it,
/// scroll or slide to scale it, then Use picture. Cancel keeps the old one.
fn cropper(ui: &mut egui::Ui, (picture, size): (egui::TextureId, Vec2), shown: &mut Shown) {
    let id = ui.scope_id().with("profile-crop");
    let mut cropping = ui
        .data(|d| d.get_temp::<Cropping>(id))
        .filter(|kept| kept.picture == picture)
        // A new picture: the dialog opens on it, at its largest square.
        .unwrap_or(Cropping {
            open: true,
            picture,
            crop: crop::Crop::new(size),
        });
    let stage = dialog::INNER;
    let slider = Size::Medium.height();
    let buttons = [
        ("Cancel", ButtonKind::Glass),
        (USE_PICTURE, ButtonKind::Prominent),
    ];
    let was_open = cropping.open;
    let Cropping {
        open, crop: square, ..
    } = &mut cropping;
    let answer = Dialog::new(CROP)
        .message("Drag to move it. Scroll or slide to make it larger.")
        .buttons(&buttons)
        .show_with(ui, open, stage + dialog::GAP + slider, |ui| {
            let (rect, response) =
                ui.allocate_exact_size(Vec2::splat(stage), Sense::click_and_drag());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, CROP_AREA));
            if response.dragged() {
                *square = square.dragged(size, stage, response.drag_delta());
            }
            if response.hovered() {
                let scroll = ui.input(|i| i.smooth_scroll_delta.y);
                if scroll != 0.0 {
                    let zoom = square.zoom() * (scroll * tokens::CROP_SCROLL).exp();
                    *square = square.zoomed(size, zoom);
                }
                ui.ctx().set_cursor_icon(if response.dragged() {
                    CursorIcon::Grabbing
                } else {
                    CursorIcon::Grab
                });
            }
            let painter = ui.painter().with_clip_rect(rect);
            // Shows only through a picture's transparent parts: the
            // picture always covers the stage.
            painter.rect_filled(rect, 0.0, color::group());
            painter.image(
                picture,
                square.placed(size, rect),
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            // Outside the circle, dimmed: a ring from the circle to the
            // stage's corners, as a stroke can't cut a hole.
            let radius = stage * 0.5;
            let corner = radius * std::f32::consts::SQRT_2 + 1.0;
            painter.circle_stroke(
                rect.center(),
                f32::midpoint(radius, corner),
                egui::Stroke::new(
                    corner - radius,
                    Color32::from_black_alpha(material::to_u8(255.0 * tokens::CROP_DIM)),
                ),
            );
            painter.circle_stroke(
                rect.center(),
                radius - 0.5,
                egui::Stroke::new(1.0, Color32::WHITE.gamma_multiply(tokens::CROP_LINE)),
            );
            ui.add_space(dialog::GAP);
            let mut zoom = square.zoom();
            if ui
                .add(
                    crate::ui::components::Slider::new(&mut zoom, 1.0..=crop::MOST, ZOOM)
                        .width(stage),
                )
                .changed()
            {
                *square = square.zoomed(size, zoom);
            }
        });
    if answer == Some(1) {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a texture's size in pixels"
        )]
        let (width, height) = (size.x as u32, size.y as u32);
        shown.profile = Some(Ask::UsePicture(cropping.crop.square(width, height)));
    } else if was_open && !cropping.open {
        shown.profile = Some(Ask::CancelPicture);
    }
    // Closed, either way, and faded as the dialog fades (the same
    // presence): its picture can go.
    let presence = crate::ui::popup::presence(ui.ctx(), id.with("presence"), cropping.open);
    if !cropping.open && !presence.visible {
        shown.crop_gone = true;
    }
    ui.data_mut(|d| d.insert_temp(id, cropping));
}

/// The person, large: their picture in the middle, their name under it,
/// then their server (and role), and when they last signed in.
///
/// The picture is a button: pressed, it changes the picture. Pointed at,
/// it darkens under an upload symbol, and — when there is a picture — a
/// round bin sits on its lower edge to take it away.
fn header(ui: &mut egui::Ui, seen: &Seen<'_>, known: Option<&Known>, shown: &mut Shown) {
    let (name, _, picture) = super::navigation::me(seen);
    let busy = seen.picture_busy;
    let (title, caption) = (text::title(), text::caption());
    let side = tokens::PROFILE_PICTURE;
    let bin = Size::Small.height();
    let lines = text::line_height(caption.size);
    let height = side + space::M + text::line_height(title.size) + 2.0 * lines + 2.0 * space::L;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    let disc = Rect::from_center_size(
        pos2(rect.center().x, rect.top() + space::L + side * 0.5),
        Vec2::splat(side),
    );
    // The bin sits on the circle's edge at its lower right, half on it, as
    // a badge on an app icon does.
    let on_edge = side * 0.5 * std::f32::consts::FRAC_1_SQRT_2;
    let bin_rect = Rect::from_center_size(disc.center() + Vec2::splat(on_edge), Vec2::splat(bin));

    let press = ui.interact(disc, ui.scope_id().with("profile-picture"), Sense::click());
    press.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !busy, CHANGE_PICTURE));
    let pointed = ui.rect_contains_pointer(disc) || ui.rect_contains_pointer(bin_rect);
    let reveal = ui.ctx().animate_bool(
        press.id.with("reveal"),
        busy || pointed || press.has_focus(),
    );
    if press.clicked() && !busy {
        shown.profile = Some(Ask::ChoosePicture);
    }
    let _ = press.on_hover_cursor(if busy {
        CursorIcon::Wait
    } else {
        CursorIcon::PointingHand
    });

    let painter = ui.painter();
    face(painter, disc, name, picture, 1.0);
    // Found by a search: the picture lights up.
    crate::ui::components::list_row::flashed(ui, CHANGE_PICTURE, disc, side * 0.5);
    painter.circle_filled(
        disc.center(),
        side * 0.5,
        Color32::from_black_alpha(material::to_u8(255.0 * tokens::PROFILE_SCRIM * reveal)),
    );
    // While a chosen picture is sent: a spinner on the picture itself,
    // where the eye already is, instead of the upload symbol.
    if !busy {
        label::draw(
            painter,
            disc.center(),
            Align2::CENTER_CENTER,
            &lucide::UPLOAD.to_string(),
            icon::font(tokens::PROFILE_UPLOAD),
            Color32::WHITE.gamma_multiply(reveal),
        );
    }

    let below = label::draw(
        painter,
        pos2(rect.center().x, disc.bottom() + space::M),
        Align2::CENTER_TOP,
        name,
        title,
        color::primary(),
    );
    let me = seen.accounts.iter().find(|a| a.current);
    let server = me.map_or(seen.server.name.as_str(), |a| a.server_name.as_str());
    let first = if known.is_some_and(|k| k.admin) {
        format!("Administrator · {server}")
    } else {
        server.to_owned()
    };
    let first = label::draw(
        painter,
        pos2(rect.center().x, below.bottom()),
        Align2::CENTER_TOP,
        &first,
        caption.clone(),
        color::secondary(),
    );
    if let Some(at) = known.and_then(|k| k.last_sign_in) {
        label::draw(
            painter,
            pos2(rect.center().x, first.bottom()),
            Align2::CENTER_TOP,
            &format!("Last signed in {}", devices::ago(at)),
            caption,
            color::tertiary(),
        );
    }

    if busy {
        spinner(ui, disc);
    }

    // The bin, on the picture's lower edge; only with a picture to remove.
    if picture.is_some() {
        let mut on = ui.new_child(
            UiBuilder::new()
                .max_rect(bin_rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        on.set_opacity(reveal);
        if on
            .add_enabled(
                !busy,
                IconButton::glass(lucide::TRASH_2, REMOVE_PICTURE).size(Size::Small),
            )
            .clicked()
        {
            shown.profile = Some(Ask::RemovePicture);
        }
    }
}

/// The spinner over the picture while it is sent. In a child of its own:
/// `ui.put` would move the page's cursor back up to the spinner, and
/// everything under the header with it.
fn spinner(ui: &mut egui::Ui, disc: Rect) {
    let at = Rect::from_center_size(disc.center(), Vec2::splat(tokens::PROFILE_SPINNER));
    let mut on = ui.new_child(UiBuilder::new().max_rect(at).layout(
        egui::Layout::centered_and_justified(egui::Direction::TopDown),
    ));
    let _ = on.add(Progress::spinner("Updating the picture"));
}

/// The password dialog: the current one and the new one twice. Change
/// password can be pressed once all three are filled in and the new two
/// agree; what was typed is forgotten as it closes, either way.
fn password(ui: &egui::Ui, form: &mut Form, shown: &mut Shown) {
    let mismatch = !form.confirm.is_empty() && form.new != form.confirm;
    let ready = !form.current.is_empty() && !form.new.is_empty() && form.new == form.confirm;
    let buttons = [
        ("Cancel", ButtonKind::Glass),
        (CHANGE_PASSWORD, ButtonKind::Prominent),
    ];
    let width = dialog::INNER;
    let fields = 3.0 * Size::Medium.height() + 2.0 * dialog::GAP;
    let Form {
        open,
        current,
        new,
        confirm,
    } = form;
    let answer = Dialog::new(CHANGE_PASSWORD)
        .message("Enter your current password, then the new one twice.")
        .buttons(&buttons)
        .ready(ready)
        .show_with(ui, open, fields, |ui| {
            for (text, hint, error) in [
                (current, CURRENT_PASSWORD, false),
                (new, NEW_PASSWORD, false),
                (confirm, CONFIRM_PASSWORD, mismatch),
            ] {
                ui.add(
                    TextField::new(text, hint)
                        .password(true)
                        .error(error)
                        .width(width),
                );
            }
        });
    if answer == Some(1) {
        shown.profile = Some(Ask::Password {
            current: std::mem::take(&mut form.current),
            new: std::mem::take(&mut form.new),
        });
    }
    if !form.open {
        *form = Form::default();
    }
}
