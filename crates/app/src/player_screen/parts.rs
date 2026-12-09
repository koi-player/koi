//! The pieces the player's controls are built from: the bar
//! (with its chapters), the picture over it while the pointer moves along
//! it (trickplay, else the chapter's still), the menus, the volume.

use eframe::egui::{self, Align2, Color32, CornerRadius, Id, Pos2, Rect, Sense, Vec2, pos2, vec2};

use super::{Act, Shown};
use crate::images::ImageStore;
use crate::ui::components::IconButton;
use crate::ui::label;
use crate::ui::material::{self, Glass, Liquid};
use crate::ui::motion::{self, Preset};
use crate::ui::popup::{self, Item, List, Rows};
use crate::ui::state::Interaction;
use crate::ui::tokens::{Size, color, liquid, text};
use crate::widgets::icon::lucide;

/// The bar's track: thin at rest, thicker under the pointer.
const TRACK_THIN: f32 = 4.0;
const TRACK_THICK: f32 = 8.0;
/// A chapter start on the bar: its width and colour.
const CHAPTER_MARK: f32 = 2.0;
const CHAPTER_MARK_COLOR: Color32 = Color32::from_gray(130);
/// The knob under the pointer, before it lifts into glass: the bar's, and
/// the volume's.
const BAR_KNOB: Vec2 = Vec2::new(30.0, 18.0);
const VOLUME_KNOB: Vec2 = Vec2::new(24.0, 15.0);
/// The mark at 100 on a volume that can be boosted past it: a short
/// upright line, a little taller than the track.
const VOLUME_MARK: Vec2 = Vec2::new(2.0, 10.0);
/// The preview's picture width, and the room under it for its words.
const PREVIEW_W: f32 = 232.0;
const PREVIEW_WORDS: f32 = 40.0;
/// Between the preview and the bar.
const PREVIEW_GAP: f32 = 16.0;
/// How far a drag must move (seconds) before mpv is sent there again.
const DRAG_STEP: f64 = 0.4;
/// The speeds offered.
/// As many steps below Normal as above it, so Normal is in the middle of
/// the speed slider.
const SPEEDS: [f64; 7] = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0];

pub(super) fn menu_open_id() -> Id {
    Id::unique("player-menu-open")
}

/// Notes that a menu of the player is open on this frame: the controls
/// don't fade while one is.
pub(super) fn note_menu_open(ctx: &egui::Context, open: bool) {
    if open {
        ctx.data_mut(|d| d.insert_temp(menu_open_id(), true));
    }
}

/// Whether a menu of the player (or the chapter strip) was
/// open on the last frame drawn.
pub(super) fn menu_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(menu_open_id()).unwrap_or(false))
}

/// Clears the note of [`note_menu_open`] — once a frame, before the menus.
pub(super) fn begin_menus(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(menu_open_id(), false));
}

/// An alpha of 0–255 from `value`, clamped: for a colour's opacity.
pub(super) fn byte(value: f32) -> u8 {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to 0–255 first"
    )]
    let byte = value.round().clamp(0.0, 255.0) as u8;
    byte
}

/// "1:02:03" or "2:03".
pub(super) fn clock(seconds: f64) -> String {
    crate::about::clock(seconds)
}

/// "-1:12:00", the time left.
fn left(shown: &Shown<'_>) -> String {
    format!(
        "-{}",
        clock((shown.now.duration - shown.now.position).max(0.0))
    )
}

fn total_id() -> Id {
    Id::unique("player-end-shows-total")
}

/// The time at the bar's end, right-aligned at `at`: the time left, or —
/// once clicked — the film's whole length; a click switches back. The
/// choice stays for the session.
pub(super) fn end_time(ui: &mut egui::Ui, at: Pos2, shown: &Shown<'_>) {
    let ctx = ui.ctx().clone();
    let total = ctx.data(|d| d.get_temp::<bool>(total_id()).unwrap_or(false));
    let words = if total {
        clock(shown.now.duration)
    } else {
        left(shown)
    };
    let rect = label::draw(
        ui.painter(),
        at,
        Align2::RIGHT_CENTER,
        &words,
        text::headline(),
        color::on_picture::SECONDARY,
    );
    let label = if total {
        "Show time left"
    } else {
        "Show total length"
    };
    let response = ui.interact(
        rect.expand(6.0),
        Id::unique("player-end-time"),
        Sense::click(),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    tip(ui, &response, label);
    if response.hovered() {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if response.clicked() {
        ctx.data_mut(|d| d.insert_temp(total_id(), !total));
    }
}

/// What a control's tooltip says: its name, and its key where it has one.
fn hint(label: &str) -> String {
    let key = match label {
        "Play" | "Pause" => Some("Space"),
        "Back 10 seconds" => Some("←"),
        "Forward 10 seconds" => Some("→"),
        "Full screen" | "Leave full screen" => Some("F"),
        "Mute" | "Unmute" => Some("M"),
        "Volume" => Some("↑ ↓"),
        "Chapters" => Some("Page Up / Page Down"),
        _ => None,
    };
    let name = if label == super::CLOSE_LABEL {
        "Back"
    } else {
        label
    };
    match key {
        Some(key) => format!("{name}  ({key})"),
        None => name.to_owned(),
    }
}

/// Shows the tooltip of the control that gave `response` — not while its
/// own list is open over it.
pub(super) fn tip(ui: &egui::Ui, response: &egui::Response, label: &str) {
    if popup::is_open(ui.ctx(), response.id) {
        return;
    }
    crate::ui::components::Tooltip::new(&hint(label)).show(ui, response);
}

/// Runs `add` drawn as dark mode (`color::drawn_as`): for a widget that sits
/// on Clear glass over the film or on the dark credits, whose symbols and
/// words stay white in both modes. A popup it opens still follows the app
/// (`color::as_the_app`).
pub(super) fn on_clear<R>(add: impl FnOnce() -> R) -> R {
    color::drawn_as(color::Appearance::Dark, add)
}

/// A plain icon button (it sits on glass). Returns whether it was pressed.
pub(super) fn button(ui: &mut egui::Ui, icon: char, label: &str, size: Size) -> bool {
    let response = on_clear(|| ui.add(IconButton::plain(icon, label).size(size)));
    tip(ui, &response, label);
    response.clicked()
}

/// A glass icon button of its own: Clear glass, as it floats over the
/// video with a symbol on it.
pub(super) fn glass_button(ui: &mut egui::Ui, icon: char, label: &str, size: Size) -> bool {
    let response = ui.add(IconButton::clear(icon, label).size(size));
    tip(ui, &response, label);
    response.clicked()
}

/// A glass panel controls sit on, over the video: [`Glass::Clear`] for
/// symbols (the transport, the choices, the bar), [`Glass::Regular`] for
/// words (the facts, the chapters' names). It takes the clicks that miss
/// its controls, so they don't reach the video (which would pause). `ix`:
/// how it answers the pointer — one piece of glass with its controls
/// (`SharedHighlight::glass_interaction`).
pub(super) fn panel(
    ui: &mut egui::Ui,
    id: Id,
    (rect, glass): (Rect, Glass),
    radius: f32,
    seen: f32,
    ix: &Interaction,
) {
    let _ = ui.interact(rect, id.with("absorb"), Sense::click_and_drag());
    let _ = Liquid::new(glass)
        .radius(radius)
        .opacity(seen)
        .shadow(0.6)
        .paint(ui, id, rect, ix);
}

/// A panel over the picture with words on it, for Extras and Quality:
/// Regular glass, which dims as much as the film under it needs.
pub(super) fn frosted(ui: &mut egui::Ui, id: Id, rect: Rect, radius: f32, opacity: f32) {
    let _ = ui.interact(rect, id.with("absorb"), Sense::click_and_drag());
    let _ = Liquid::new(Glass::Regular)
        .radius(radius)
        .opacity(opacity)
        .shadow(0.6)
        .paint(ui, id, rect, &Interaction::rest());
}

/// Play or pause.
pub(super) fn play_pause(ui: &mut egui::Ui, shown: &Shown<'_>, size: Size, acts: &mut Vec<Act>) {
    let (icon, label) = if shown.now.paused {
        (lucide::PLAY, "Play")
    } else {
        (lucide::PAUSE, "Pause")
    };
    if button(ui, icon, label, size) {
        acts.push(Act::Pause);
    }
}

/// Back and forward ten seconds.
pub(super) fn skips(ui: &mut egui::Ui, shown: &Shown<'_>, size: Size, acts: &mut Vec<Act>) {
    let now = shown.now;
    if button(ui, lucide::ROTATE_CCW, "Back 10 seconds", size) {
        acts.push(Act::Seek {
            to: now.position - super::SKIP,
            exact: true,
        });
    }
    if button(ui, lucide::ROTATE_CW, "Forward 10 seconds", size) {
        acts.push(Act::Seek {
            to: (now.position + super::SKIP).min(now.duration),
            exact: true,
        });
    }
}

/// The episode before and the one after, for a series: how many buttons
/// there are ([`episode_buttons`]) is how wide the pill must be.
pub(super) fn episode_steps(ui: &mut egui::Ui, shown: &Shown<'_>, size: Size, acts: &mut Vec<Act>) {
    if let Some(n) = shown.previous
        && button(ui, lucide::SKIP_BACK, "Previous episode", size)
    {
        acts.push(Act::Episode(n));
    }
    if let Some(n) = shown.next
        && button(ui, lucide::SKIP_FORWARD, "Next episode", size)
    {
        acts.push(Act::Episode(n));
    }
}

/// How many buttons [`episode_steps`] draws.
pub(super) fn episode_buttons(shown: &Shown<'_>) -> usize {
    usize::from(shown.previous.is_some()) + usize::from(shown.next.is_some())
}

pub(super) fn fullscreen(ui: &mut egui::Ui, shown: &Shown<'_>, size: Size, acts: &mut Vec<Act>) {
    let (icon, label) = if shown.fullscreen {
        (lucide::MINIMIZE, "Leave full screen")
    } else {
        (lucide::MAXIMIZE, "Full screen")
    };
    if button(ui, icon, label, size) {
        acts.push(Act::Fullscreen(!shown.fullscreen));
    }
}

/// The close button: back to where the film was started from.
pub(super) fn close(ui: &mut egui::Ui, size: Size, glass: bool, acts: &mut Vec<Act>) {
    let pressed = if glass {
        glass_button(ui, lucide::ARROW_LEFT, super::CLOSE_LABEL, size)
    } else {
        button(ui, lucide::ARROW_LEFT, super::CLOSE_LABEL, size)
    };
    if pressed {
        acts.push(Act::Close);
    }
}

/// The volume: a mute button, and a slider `width` wide beside it. With a
/// boost allowed (`shown.max_volume` past 100) the track goes on past a
/// mark at 100, in orange; a drag that starts below 100 stops there, and
/// only a new one from 100 goes on, so a boost is never reached by chance.
pub(super) fn volume(ui: &mut egui::Ui, shown: &Shown<'_>, width: f32, acts: &mut Vec<Act>) {
    let now = shown.now;
    let max = shown.max_volume;
    let level = if now.muted { 0.0 } else { now.volume };
    let icon = match level {
        l if l <= 0.0 => lucide::VOLUME_X,
        l if l < 50.0 => lucide::VOLUME_1,
        _ => lucide::VOLUME_2,
    };
    let label = if now.muted { "Unmute" } else { "Mute" };
    if button(ui, icon, label, Size::Medium) {
        acts.push(Act::Mute(!now.muted));
    }
    let (rect, response) =
        ui.allocate_exact_size(vec2(width, Size::Medium.height()), Sense::click_and_drag());
    response.widget_info(|| egui::WidgetInfo::slider(true, level, "Volume"));
    let boosted = level > 100.0;
    if boosted {
        tip(ui, &response, &format!("Volume boosted to {level:.0}%"));
    } else {
        tip(ui, &response, "Volume");
    }
    // Whether this press may go past 100: it started at 100 or above.
    let may_boost_id = response.id.with("may-boost");
    if response.drag_started() || (response.clicked() && !response.dragged()) {
        let from_full = level >= 100.0 - 0.5;
        ui.data_mut(|d| d.insert_temp(may_boost_id, from_full));
    }
    if (response.dragged() || response.clicked())
        && let Some(at) = response.interact_pointer_pos()
    {
        let to = f64::from(((at.x - rect.left()) / rect.width()).clamp(0.0, 1.0)) * max;
        let may_boost = ui.data(|d| d.get_temp::<bool>(may_boost_id).unwrap_or(false));
        acts.push(Act::Volume(if may_boost { to } else { to.min(100.0) }));
    }
    let hot = ui.ctx().animate_bool_with_time(
        response.id.with("hot"),
        response.hovered() || response.dragged(),
        0.15,
    );
    if response.hovered() || response.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let painter = ui.painter();
    let height = egui::lerp(TRACK_THIN..=TRACK_THICK * 0.75, hot);
    let track = Rect::from_center_size(rect.center(), vec2(rect.width(), height));
    painter.rect_filled(track, height * 0.5, color::on_picture::TRACK);
    #[allow(clippy::cast_possible_truncation, reason = "a fraction of a point")]
    let x_of = |volume: f64| track.left() + track.width() * (volume / max) as f32;
    let at_full = x_of(100.0);
    if max > 100.0 {
        let zone = Rect::from_x_y_ranges(at_full..=track.right(), track.y_range());
        painter.rect_filled(zone, height * 0.5, color::on_picture::BOOST_TRACK);
    }
    let full = Rect::from_x_y_ranges(track.left()..=x_of(level.min(100.0)), track.y_range());
    painter.rect_filled(full, height * 0.5, color::on_picture::PRIMARY);
    if boosted {
        let boost = Rect::from_x_y_ranges(at_full..=x_of(level), track.y_range());
        painter.rect_filled(boost, height * 0.5, color::on_picture::BOOST);
    }
    if max > 100.0 {
        let mark = Rect::from_center_size(
            pos2(at_full, track.center().y),
            vec2(VOLUME_MARK.x, VOLUME_MARK.y.max(height + 4.0)),
        );
        painter.rect_filled(mark, VOLUME_MARK.x * 0.5, color::on_picture::FULL_MARK);
    }
    let full = Rect::from_x_y_ranges(track.left()..=x_of(level), track.y_range());
    glass_knob(
        ui,
        response.id.with("knob"),
        pos2(full.right(), track.center().y),
        VOLUME_KNOB,
        hot,
        &response,
    );
}

/// The knob of the bar and the volume, after Apple's liquid-glass
/// scrubber: under the pointer a small solid capsule; while held it lifts
/// into a clear glass lens — the track showing through it, magnified —
/// that stretches with the speed of the drag and settles when it stops.
/// `hot` (0–1) is how far the pointer has come onto the control.
fn glass_knob(
    ui: &mut egui::Ui,
    id: Id,
    centre: Pos2,
    size: Vec2,
    hot: f32,
    response: &egui::Response,
) {
    let ctx = ui.ctx().clone();
    let held = response.is_pointer_button_down_on();
    let speed = if held {
        ui.input(|i| i.pointer.velocity().x).abs()
    } else {
        0.0
    };
    let wobble = motion::animate(
        &ctx,
        id.with("wobble"),
        (speed / liquid::KNOB_STRETCH_SPEED).min(1.0),
        Preset::Wobble,
    )
    .clamp(-1.0, 1.0);
    if hot <= 0.01 {
        return;
    }
    let place = Rect::from_center_size(centre, size);
    let ix = Interaction::track(ui, id, place, response);
    let lifted = ix.press.clamp(0.0, 1.0);
    let elasticity = motion::elasticity(&ctx);
    // It grows out of the track as the pointer arrives, and again as it
    // turns to glass.
    let grow = (0.5 + 0.5 * hot) * (1.0 + (liquid::SLIDER_GROW - 1.0) * lifted * elasticity);
    let stretch = wobble * liquid::KNOB_STRETCH * elasticity;
    let knob = Rect::from_center_size(
        centre,
        vec2(size.x * (1.0 + stretch), size.y * (1.0 - 0.5 * stretch)) * grow,
    );
    material::knob_fill(
        ui.painter(),
        knob,
        material::CAPSULE,
        lifted,
        color::KNOB,
        &ix,
    );
    let _ = material::knob_lens(ui, id.with("lens"), knob, material::CAPSULE, lifted, &ix);
}

/// The bar: where playback is, how much is downloaded, the chapters; a
/// click or a drag along it seeks. `rect` is where it answers the pointer;
/// the track runs across its middle. Returns the time under the pointer
/// (or being dragged to), for a preview.
pub(super) fn bar(
    ui: &mut egui::Ui,
    rect: Rect,
    shown: &Shown<'_>,
    acts: &mut Vec<Act>,
) -> Option<f64> {
    let id = ui.scope_id().with("player-bar");
    let now = shown.now;
    let duration = now.duration.max(0.0);
    let response = ui.interact(rect, id, Sense::click_and_drag());
    response.widget_info(|| egui::WidgetInfo::slider(true, now.position, "Position"));
    let at = |x: f32| -> f64 {
        f64::from(((x - rect.left()) / rect.width()).clamp(0.0, 1.0)) * duration
    };
    let x_of = |t: f64| -> f32 {
        #[allow(clippy::cast_possible_truncation, reason = "a point on the screen")]
        let part = (t / duration.max(f64::EPSILON)).clamp(0.0, 1.0) as f32;
        rect.left() + part * rect.width()
    };

    // A drag shows where it is going at once; mpv follows at keyframes.
    let drag_id = id.with("dragging-to");
    let under = response.interact_pointer_pos().or(response.hover_pos());
    let mut dragging_to = ui.ctx().data(|d| d.get_temp::<f64>(drag_id));
    if duration > 0.0 {
        if response.dragged()
            && let Some(p) = under
        {
            let to = at(p.x);
            if dragging_to.is_none_or(|was| (was - to).abs() >= DRAG_STEP) {
                acts.push(Act::Seek { to, exact: false });
                dragging_to = Some(to);
                ui.ctx().data_mut(|d| d.insert_temp(drag_id, to));
            }
        }
        if (response.drag_stopped() || response.clicked())
            && let Some(p) = under
        {
            acts.push(Act::Seek {
                to: at(p.x),
                exact: true,
            });
            ui.ctx().data_mut(|d| d.remove::<f64>(drag_id));
            dragging_to = None;
        }
    }
    let position = dragging_to.unwrap_or(now.position);
    let hot = ui.ctx().animate_bool_with_time(
        id.with("hot"),
        response.hovered() || response.dragged(),
        0.15,
    );
    if response.hovered() || response.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let mid = rect.center().y;
    let hover_x = under
        .filter(|_| response.hovered() || response.dragged())
        .map(|p| p.x);
    let played_to = x_of(position);
    // Chapter starts inside the film, as x positions.
    let cuts: Vec<f32> = shown
        .scenes
        .iter()
        .filter(|s| s.start > 0.5 && s.start < duration - 0.5)
        .map(|s| x_of(s.start))
        .collect();
    paint_track(
        ui.painter(),
        rect,
        egui::lerp(TRACK_THIN..=TRACK_THICK, hot),
        (x_of(now.position + now.buffered), played_to),
        &cuts,
    );
    if duration > 0.0 {
        glass_knob(
            ui,
            id.with("knob"),
            pos2(played_to, mid),
            BAR_KNOB,
            hot,
            &response,
        );
    }
    if duration <= 0.0 {
        return None;
    }
    if response.dragged() {
        return Some(position);
    }
    hover_x.map(at)
}

/// The bar's track across the middle of `rect`, `height` thick: downloaded
/// up to `buffered_to`, played up to `played_to` (both x positions), and a
/// short mark across it at each chapter start in `cuts`.
fn paint_track(
    painter: &egui::Painter,
    rect: Rect,
    height: f32,
    (buffered_to, played_to): (f32, f32),
    cuts: &[f32],
) {
    let r = height * 0.5;
    let mid = rect.center().y;
    let span = Rect::from_min_max(pos2(rect.left(), mid - r), pos2(rect.right(), mid + r));
    painter.rect_filled(span, r, color::on_picture::TRACK);
    let buffered = span.intersect(Rect::everything_left_of(buffered_to));
    if buffered.width() > 0.0 {
        painter.rect_filled(buffered, r, Color32::from_white_alpha(70));
    }
    let played = span.intersect(Rect::everything_left_of(played_to));
    if played.width() > 0.0 {
        painter.rect_filled(played, r, color::on_picture::PRIMARY);
    }
    // Exactly the track's height, never past it; a mid grey reads on both
    // the dim unplayed track and the white played part.
    for x in cuts {
        let mark = Rect::from_center_size(pos2(*x, mid), vec2(CHAPTER_MARK, height));
        painter.rect_filled(mark, 0.0, CHAPTER_MARK_COLOR);
    }
}

/// The track's own rectangle within a bar's `rect`, for placing things
/// on it.
pub(super) fn track_x(rect: Rect, shown: &Shown<'_>, seconds: f64) -> f32 {
    #[allow(clippy::cast_possible_truncation, reason = "a point on the screen")]
    let part = (seconds / shown.now.duration.max(f64::EPSILON)).clamp(0.0, 1.0) as f32;
    rect.left() + part * rect.width()
}

/// The picture for `seconds`: a trickplay thumbnail, else its chapter's
/// still — its texture and the part of it to show. Asks for what isn't
/// here yet.
pub(super) fn picture_at(
    ctx: &egui::Context,
    shown: &Shown<'_>,
    seconds: f64,
) -> Option<(egui::TextureId, Rect, f32)> {
    let images: &ImageStore = shown.images;
    if let Some(trickplay) = shown.trickplay {
        ImageStore::want(ctx, trickplay.wanted_near(seconds));
        let (key, place) = trickplay.at(seconds);
        if let Some(texture) = images.texture(&key) {
            let size = texture.size_vec2();
            let uv = Rect::from_min_max(
                (place.min.to_vec2() / size).to_pos2(),
                (place.max.to_vec2() / size).to_pos2(),
            );
            return Some((texture.id(), uv, trickplay.size.x / trickplay.size.y));
        }
    }
    let (_, scene) = shown.scene_at(seconds)?;
    let tag = scene.image_tag.clone()?;
    let key = scene.image(shown.item_id);
    let Some(texture) = images.texture(&key) else {
        ImageStore::want(ctx, [(key, Some(tag))]);
        return None;
    };
    let size = texture.size_vec2();
    Some((
        texture.id(),
        Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
        size.x / size.y.max(1.0),
    ))
}

/// The preview over the bar while the pointer is on it: the picture at
/// `seconds` on glass, with its chapter and time under it. `x` is where on
/// the bar; `bar_top` the top of the bar's track.
pub(super) fn preview(ui: &egui::Ui, shown: &Shown<'_>, seconds: f64, x: f32, bar_top: f32) {
    let ctx = ui.ctx().clone();
    let picture = picture_at(&ctx, shown, seconds);
    let chapter = shown.scene_at(seconds).map(|(n, scene)| {
        if scene.name.is_empty() {
            format!("Chapter {}", n + 1)
        } else {
            scene.name.clone()
        }
    });
    let time = clock(seconds);
    let screen = ctx.content_rect();
    // Without a picture: the chapter and the time on one line.
    let line = chapter
        .as_deref()
        .map_or_else(|| time.clone(), |c| format!("{c}  {time}"));
    let size = if let Some((_, _, aspect)) = picture {
        vec2(PREVIEW_W, PREVIEW_W / aspect.max(0.5) + PREVIEW_WORDS)
    } else {
        let w = label::measure(ui, &line, text::caption()).x + 28.0;
        vec2(w.max(72.0), 34.0)
    };
    let left = (x - size.x * 0.5).clamp(screen.left() + 12.0, screen.right() - 12.0 - size.x);
    let place = Rect::from_min_size(pos2(left, bar_top - PREVIEW_GAP - size.y), size);
    popup::area(Id::unique("player-preview"))
        .order(egui::Order::Tooltip)
        .fixed_pos(place.min)
        .interactable(false)
        .show(&ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let radius = if picture.is_some() {
                14.0
            } else {
                size.y * 0.5
            };
            let _ = Liquid::new(Glass::Regular)
                .radius(radius)
                .shadow(0.8)
                .paint(
                    ui,
                    Id::unique("player-preview-glass"),
                    rect,
                    &Interaction::rest(),
                );
            if let Some((texture, uv)) = picture.map(|(texture, uv, _)| (texture, uv)) {
                preview_picture(ui, rect, (texture, uv), &time, chapter.as_deref());
            } else {
                label::draw(
                    ui.painter(),
                    rect.center(),
                    Align2::CENTER_CENTER,
                    &line,
                    text::caption(),
                    color::primary(),
                );
            }
        });
}

/// The preview's picture in `rect`, with its chapter and its time under it.
fn preview_picture(
    ui: &egui::Ui,
    rect: Rect,
    (texture, uv): (egui::TextureId, Rect),
    time: &str,
    chapter: Option<&str>,
) {
    let painter = ui.painter();
    let inset = 4.0;
    let pic = Rect::from_min_max(
        rect.min + Vec2::splat(inset),
        pos2(rect.right() - inset, rect.bottom() - PREVIEW_WORDS),
    );
    painter.add(
        egui::epaint::RectShape::filled(pic, CornerRadius::same(10), Color32::WHITE)
            .with_texture(texture, uv),
    );
    let words_y = pic.bottom() + (rect.bottom() - pic.bottom()) * 0.5;
    let time_rect = label::draw(
        painter,
        pos2(rect.right() - 12.0, words_y),
        Align2::RIGHT_CENTER,
        time,
        text::headline(),
        color::primary(),
    );
    if let Some(chapter) = chapter {
        let room = time_rect.left() - rect.left() - 24.0;
        let fitted = label::fit(ui, chapter, &text::caption(), room);
        label::draw(
            painter,
            pos2(rect.left() + 12.0, words_y),
            Align2::LEFT_CENTER,
            &fitted,
            text::caption(),
            color::secondary(),
        );
    }
}

/// A button that drops a list to choose from; `rows` with `checked` ticked.
/// Rows from `disabled_from` on can't be chosen. Returns the row chosen.
fn choose(
    ui: &mut egui::Ui,
    icon: char,
    label: &str,
    rows: &[String],
    checked: Option<usize>,
    disabled_from: Option<usize>,
) -> Option<usize> {
    choose_at(
        ui,
        icon,
        label,
        rows,
        (checked, disabled_from),
        Size::Medium,
    )
    .0
}

/// [`choose`], and the button too (for something to open beside it). The
/// list opens over the controls, from the button.
pub(super) fn choose_at(
    ui: &mut egui::Ui,
    icon: char,
    label: &str,
    rows: &[String],
    (checked, disabled_from): (Option<usize>, Option<usize>),
    size: Size,
) -> (Option<usize>, egui::Response) {
    let response = on_clear(|| ui.add(IconButton::plain(icon, label).size(size)));
    tip(ui, &response, label);
    let id = response.id;
    let items: Vec<Item<'_>> = rows
        .iter()
        .enumerate()
        .map(|(n, row)| {
            let item = Item::new(row);
            if disabled_from.is_some_and(|from| n >= from) {
                item.disabled()
            } else {
                item
            }
        })
        .collect();
    let list = List {
        rows: Rows::Items(&items),
        checked,
        // Beside its button, not over it: nothing to line up with.
        lead: None,
    };
    let was_open = popup::is_open(ui.ctx(), id);
    let chosen = popup::show_beside(ui, id, response.rect, &list);
    if response.clicked() {
        popup::set_open(ui.ctx(), id, !was_open, None);
    }
    note_menu_open(ui.ctx(), was_open || popup::is_open(ui.ctx(), id));
    (chosen, response)
}

/// The rows of each choice, for the menus.
pub(super) fn subtitle_rows(shown: &Shown<'_>) -> Vec<String> {
    let mut rows = vec![crate::tracks::OFF.to_owned()];
    if let Some(streams) = shown.streams {
        rows.extend(streams.subtitles.iter().map(|t| t.label.clone()));
    }
    rows
}

pub(super) fn audio_rows(shown: &Shown<'_>) -> Vec<String> {
    shown.streams.map_or_else(Vec::new, |s| {
        s.audio.iter().map(|t| t.label.clone()).collect()
    })
}

pub(super) fn speed_rows() -> Vec<String> {
    SPEEDS
        .iter()
        .map(|s| {
            if (*s - 1.0).abs() < 0.01 {
                "Normal".to_owned()
            } else {
                format!("{s}×")
            }
        })
        .collect()
}

pub(super) fn speed_at(shown: &Shown<'_>) -> usize {
    SPEEDS
        .iter()
        .position(|s| (*s - shown.now.speed).abs() < 0.01)
        .unwrap_or(3)
}

pub(super) fn speed(n: usize) -> Option<Act> {
    SPEEDS.get(n).map(|s| Act::Speed(*s))
}

/// The chapters as rows: "Name" with the time it starts.
pub(super) fn chapter_name(n: usize, scene: &crate::about::Scene) -> String {
    if scene.name.is_empty() {
        format!("Chapter {}", n + 1)
    } else {
        scene.name.clone()
    }
}

/// The name of the Cast button.
pub(super) const CAST_LABEL: &str = "Play on another device";

/// The Cast button: the other devices this film can be sent to, and, once
/// it has been, pausing, resuming or stopping it there. With nowhere to
/// send to it says so, rather than doing nothing.
pub(super) fn cast_menu(ui: &mut egui::Ui, shown: &Shown<'_>, size: Size, acts: &mut Vec<Act>) {
    let mut rows: Vec<String> = shown.devices.iter().map(|(_, name)| name.clone()).collect();
    let devices = rows.len();
    if let Some(name) = shown.casting {
        rows.push(format!("Pause on {name}"));
        rows.push(format!("Resume on {name}"));
        rows.push(format!("Stop on {name}"));
    }
    let none = rows.is_empty();
    if none {
        rows.push("No other devices are signed in".to_owned());
    }
    let (picked, _) = choose_at(
        ui,
        lucide::CAST,
        CAST_LABEL,
        &rows,
        (None, none.then_some(0)),
        size,
    );
    let Some(n) = picked else {
        return;
    };
    let cast = match n.checked_sub(devices) {
        None => shown
            .devices
            .get(n)
            .map(|(id, _)| super::Cast::To(id.clone())),
        Some(0) => Some(super::Cast::Command(api::remote::PlaystateCommand::Pause)),
        Some(1) => Some(super::Cast::Command(api::remote::PlaystateCommand::Unpause)),
        Some(_) => Some(super::Cast::Command(api::remote::PlaystateCommand::Stop)),
    };
    acts.extend(cast.map(Act::Cast));
}

pub(super) fn subtitles_menu(ui: &mut egui::Ui, shown: &Shown<'_>, acts: &mut Vec<Act>) {
    let icon = if shown.choice.subtitle == 0 {
        lucide::CAPTIONS_OFF
    } else {
        lucide::CAPTIONS
    };
    let rows = subtitle_rows(shown);
    if let Some(n) = choose(
        ui,
        icon,
        "Subtitles",
        &rows,
        Some(shown.choice.subtitle),
        None,
    ) {
        acts.push(Act::Tracks(crate::tracks::Choice {
            subtitle: n,
            ..shown.choice
        }));
    }
}

/// How far one press of Z or X moves the subtitles, in seconds. (The
/// Extras panel has the slider.)
pub(super) const SUB_STEP: f64 = 0.1;

/// "+0.3 s", "−1.2 s" or "in step": how far the subtitles are moved.
pub(super) fn delay_words(delay: f64) -> String {
    if delay.abs() < 0.05 {
        "in step".to_owned()
    } else if delay > 0.0 {
        format!("+{delay:.1} s")
    } else {
        format!("\u{2212}{:.1} s", -delay)
    }
}

pub(super) fn audio_menu(ui: &mut egui::Ui, shown: &Shown<'_>, acts: &mut Vec<Act>) {
    let rows = audio_rows(shown);
    if rows.is_empty() {
        return;
    }
    if let Some(n) = choose(
        ui,
        lucide::MUSIC_2,
        "Audio",
        &rows,
        Some(shown.choice.audio),
        None,
    ) {
        acts.push(Act::Tracks(crate::tracks::Choice {
            audio: n,
            ..shown.choice
        }));
    }
}

/// A line of text on the controls, in `font`, `color`.
pub(super) fn words(
    ui: &egui::Ui,
    at: Pos2,
    anchor: Align2,
    words: &str,
    font: egui::FontId,
    ink: Color32,
) -> Rect {
    label::draw(ui.painter(), at, anchor, words, font, ink)
}
