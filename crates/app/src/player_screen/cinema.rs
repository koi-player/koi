//! The player's controls: the bar takes the window's width, over a dark fade
//! at the foot, the way Netflix and Infuse do it — the longest bar gives
//! the finest seeking, and the chapters get a strip of their own.
//!
//! The title is at the top left beside Back. At the foot: the bar (a short
//! mark per chapter) on a glass capsule with the times at its ends, the
//! chapter playing over it; under it two glass pills, play, skips and
//! volume on the left, the choices on the right. The chapters button opens a strip of every chapter's still
//! over the bar, to jump to one by picture.

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Id, Layout, Mesh, Rect, Sense, Stroke, StrokeKind,
    UiBuilder, pos2, vec2,
};

use super::{Act, Shown};
use super::{episodes, parts};
use crate::images::ImageStore;
use crate::ui::components::IconButton;
use crate::ui::components::toolbar::GlassGroup;
use crate::ui::material::Glass;
use crate::ui::tokens::{Size, color, text};
use crate::widgets::icon::lucide;

pub(super) const MARGIN: f32 = 44.0;
/// From the window's foot to the middle of the pills.
const PILLS: f32 = 44.0;
/// From the pills' middle up to the bar's.
const BAR_ABOVE: f32 = 56.0;
/// The bar's glass capsule: its height, the room at its ends before the
/// times, and the room each time is given beside the track.
const BAR_PILL_H: f32 = 40.0;
const BAR_PILL_PAD: f32 = 18.0;
const TIME_W: f32 = 76.0;
/// Room after the volume slider, so its knob — which grows past the
/// slider's end at full volume — stays clear of the pill's edge.
const VOLUME_END: f32 = 18.0;
/// The dark fade at the foot and at the top.
const FOOT_FADE: f32 = 340.0;
const TOP_FADE: f32 = 160.0;
const SPACING: f32 = 2.0;
const PILL_PAD: f32 = 8.0;
const VOLUME_W: f32 = 84.0;
/// The chapter strip: a still's size, and the strip's room around them.
const STILL: egui::Vec2 = egui::vec2(184.0, 104.0);
const STRIP_PAD: f32 = 14.0;
const STRIP_WORDS: f32 = 38.0;
/// How far inside the glass's sides the stills are cut off while scrolling.
const STRIP_EDGE: f32 = 8.0;
/// The room for the strip's scroll bar, under the words.
const STRIP_BAR: f32 = 10.0;
const SINK: f32 = 18.0;

fn strip_id() -> Id {
    Id::unique("player-chapter-strip")
}

/// Where the button over the video (skip, next episode) rests its foot
/// while the controls show: clear above the bar and the chapter's name
/// over it.
pub(super) fn above_bar(rect: Rect, seen: f32) -> f32 {
    let sink = (1.0 - seen) * SINK;
    rect.bottom() - PILLS + sink - BAR_ABOVE - BAR_PILL_H * 0.5 - 34.0
}

/// How far up from the window's foot the controls reach — the chapter
/// playing over the bar, or the top of the chapter strip while it is open:
/// the subtitles are lifted above it.
pub(super) fn covered(ctx: &egui::Context) -> f32 {
    let bar = PILLS + BAR_ABOVE + BAR_PILL_H * 0.5 + 28.0;
    // The strip's open or shut, not its slide: the subtitles move in one
    // step (see `player_screen::show`).
    let open = ctx.data(|d| d.get_temp::<bool>(strip_id()).unwrap_or(false));
    let strip_h = STILL.y + STRIP_WORDS + STRIP_BAR + 2.0 * STRIP_PAD;
    if open { bar + strip_h + 4.0 } else { bar }
}

/// Draws the controls. Returns the floor of the column of floating things
/// (`column.rs`): above the bar, or above what is open over it.
pub(super) fn show(ui: &mut egui::Ui, rect: Rect, shown: &Shown<'_>, acts: &mut Vec<Act>) -> f32 {
    let sink = (1.0 - shown.seen) * SINK;
    fades(ui, rect, shown.seen);
    parts::begin_menus(ui.ctx());
    title(ui, rect, shown, sink, acts);
    let pills_mid = rect.bottom() - PILLS + sink;
    let (bar, words_y) = bar_row(ui, rect, shown, pills_mid - BAR_ABOVE);
    left_pill(ui, rect, shown, pills_mid, acts);
    let (strip_open, list_open) = right_pill(ui, rect, shown, pills_mid, acts);
    super::facts::show(ui, rect, shown, pills_mid);
    let strip = ui
        .ctx()
        .animate_bool_with_time(strip_id().with("seen"), strip_open, 0.2);
    let list = ui
        .ctx()
        .animate_bool_with_time(episodes::open_id().with("seen"), list_open, 0.2);
    // The strip goes to the chapter playing each time it opens.
    if strip == 0.0 {
        ui.ctx()
            .data_mut(|d| d.insert_temp(strip_id().with("placed"), false));
    }
    if list > 0.0 {
        let room = Rect::from_min_max(
            pos2(
                rect.left() + MARGIN,
                rect.top() + MARGIN + Size::Large.height() + 16.0,
            ),
            pos2(rect.right() - MARGIN, words_y - 18.0),
        );
        episodes::show(ui, room, shown, list, acts);
        ui.ctx()
            .data_mut(|d| d.insert_temp(parts::menu_open_id(), true));
    }
    // Drawn last but one: the bar's preview goes over it.
    if strip > 0.0 {
        chapter_strip(ui, rect, words_y - 18.0, shown, strip, acts);
        // The strip keeps the controls up while it is open.
        ui.ctx()
            .data_mut(|d| d.insert_temp(parts::menu_open_id(), true));
    }
    let hovered = parts::bar(ui, bar, shown, acts);
    if let Some(t) = hovered
        && strip == 0.0
    {
        let x = parts::track_x(bar, shown, t);
        parts::preview(ui, shown, t, x, words_y - 10.0);
    }
    // The column starts above whatever is open over the bar: nothing at
    // all beside the episode list, above the chapter strip while it is up.
    let strip_top = words_y - 18.0 - (STILL.y + STRIP_WORDS + STRIP_BAR + 2.0 * STRIP_PAD) - 8.0;
    if list > 0.0 {
        rect.top()
    } else {
        egui::lerp(floor(rect, shown.seen)..=strip_top, strip.clamp(0.0, 1.0))
    }
}

/// The column's floor with nothing open over the bar: just above it while
/// the controls show, at the window's foot while they are hidden.
pub(super) fn floor(rect: Rect, seen: f32) -> f32 {
    egui::lerp(rect.bottom() - MARGIN..=above_bar(rect, seen), seen)
}

/// Back and the title (with its subtitle line), top left.
fn title(ui: &mut egui::Ui, rect: Rect, shown: &Shown<'_>, sink: f32, acts: &mut Vec<Act>) {
    let back = Rect::from_min_size(
        rect.min + vec2(MARGIN - 8.0, MARGIN - 16.0 - sink),
        egui::Vec2::splat(Size::Large.height()),
    );
    let mut back_ui = ui.new_child(UiBuilder::new().max_rect(back));
    parts::close(&mut back_ui, Size::Large, true, acts);
    corner(ui, rect, back, shown, acts);
    let title_x = back.right() + 14.0;
    let room = rect.width() * 0.5;
    let title = crate::ui::label::fit(ui, shown.title, &text::heading(), room);
    parts::words(
        ui,
        pos2(title_x, back.center().y - 9.0),
        Align2::LEFT_CENTER,
        &title,
        text::heading(),
        color::on_picture::PRIMARY,
    );
    if let Some(subtitle) = shown.subtitle {
        parts::words(
            ui,
            pos2(title_x, back.center().y + 12.0),
            Align2::LEFT_CENTER,
            subtitle,
            text::caption(),
            color::on_picture::SECONDARY,
        );
    }
}

/// Over the credits view (features/0024), where the controls give way:
/// Watch together at the top right, as the controls have it, so the group
/// stays in reach.
pub(super) fn credits_corner(
    ui: &mut egui::Ui,
    rect: Rect,
    shown: &Shown<'_>,
    acts: &mut Vec<Act>,
) {
    let back = Rect::from_min_size(
        rect.min + vec2(MARGIN - 8.0, MARGIN - 16.0),
        egui::Vec2::splat(Size::Large.height()),
    );
    corner(ui, rect, back, shown, acts);
}

/// The top right, mirroring Back at the left: Cast (a placeholder for
/// now) at the edge, and Watch together beside it, lit in a group and
/// opening the group's popover (features/0010).
fn corner(ui: &mut egui::Ui, rect: Rect, back: Rect, shown: &Shown<'_>, acts: &mut Vec<Act>) {
    // One glass capsule holding both, like the play controls' pill.
    let side = back.width();
    let edge = rect.right() - (back.left() - rect.left());
    let pill = Rect::from_min_size(
        pos2(
            edge - (2.0 * side + SPACING + 2.0 * PILL_PAD),
            back.top() - CORNER_PILL_V,
        ),
        vec2(
            2.0 * side + SPACING + 2.0 * PILL_PAD,
            side + 2.0 * CORNER_PILL_V,
        ),
    );
    let light = ui.scope_id().with("cinema-corner-light");
    parts::panel(
        ui,
        ui.scope_id().with("cinema-corner"),
        (pill, Glass::Clear),
        pill.height() * 0.5,
        shown.seen,
        &GlassGroup::glass_interaction(ui.ctx(), light, pill),
    );
    let mut inside = ui.new_child(
        UiBuilder::new()
            .max_rect(pill.shrink2(vec2(PILL_PAD, 0.0)))
            .layout(Layout::right_to_left(Align::Center)),
    );
    inside.spacing_mut().item_spacing.x = SPACING;
    let shared = GlassGroup::begin(&inside, light);
    parts::cast_menu(&mut inside, shown, Size::Large, acts);
    let response = parts::on_clear(|| {
        inside.add(
            IconButton::plain(lucide::USERS, crate::together_ui::LABEL)
                .size(Size::Large)
                .selected(shown.group.group.is_some()),
        )
    });
    parts::tip(&inside, &response, crate::together_ui::LABEL);
    if let Some(ask) = crate::together_ui::popover(&inside, &response, pill, shown.group) {
        acts.push(Act::Group(ask));
    }
    shared.end(&inside);
}

/// How far the top right capsule reaches above and below its buttons.
const CORNER_PILL_V: f32 = 4.0;

/// The bar on a glass capsule of its own, the window's width, with the time
/// played and the time left at its ends — as Apple's player has it — and
/// the chapter playing over it. Returns the bar's own rect and the height
/// of the chapter's line.
fn bar_row(ui: &mut egui::Ui, rect: Rect, shown: &Shown<'_>, bar_mid: f32) -> (Rect, f32) {
    let bar_pill = Rect::from_min_max(
        pos2(rect.left() + MARGIN - PILL_PAD, bar_mid - BAR_PILL_H * 0.5),
        pos2(rect.right() - MARGIN + PILL_PAD, bar_mid + BAR_PILL_H * 0.5),
    );
    parts::panel(
        ui,
        ui.scope_id().with("cinema-bar"),
        (bar_pill, Glass::Clear),
        BAR_PILL_H * 0.5,
        shown.seen,
        &crate::ui::state::Interaction::rest(),
    );
    parts::words(
        ui,
        pos2(bar_pill.left() + BAR_PILL_PAD, bar_mid),
        Align2::LEFT_CENTER,
        &parts::clock(shown.now.position),
        text::headline(),
        color::on_picture::PRIMARY,
    );
    parts::end_time(ui, pos2(bar_pill.right() - BAR_PILL_PAD, bar_mid), shown);
    // Where the welcome tour points (features/0023).
    crate::welcome::spot(ui.ctx(), crate::welcome::Spot::PlayerBar, bar_pill);
    let bar = Rect::from_min_max(
        pos2(bar_pill.left() + BAR_PILL_PAD + TIME_W, bar_mid - 10.0),
        pos2(bar_pill.right() - BAR_PILL_PAD - TIME_W, bar_mid + 10.0),
    );
    // The chapter playing, over the capsule's middle.
    let words_y = bar_pill.top() - 14.0;
    if let Some((n, scene)) = shown.scene_at(shown.now.position) {
        let words = format!("{}  ·  {}", n + 1, parts::chapter_name(n, scene));
        let words = crate::ui::label::fit(ui, &words, &text::caption(), rect.width() * 0.4);
        parts::words(
            ui,
            pos2(bar_pill.center().x, words_y),
            Align2::CENTER_CENTER,
            &words,
            text::caption(),
            color::on_picture::SECONDARY,
        );
    }
    (bar, words_y)
}

/// The pills' height.
pub(super) fn pill_h() -> f32 {
    Size::Large.height() + 8.0
}

/// The left pill: play, the skips, the volume.
fn left_pill(
    ui: &mut egui::Ui,
    rect: Rect,
    shown: &Shown<'_>,
    pills_mid: f32,
    acts: &mut Vec<Act>,
) {
    let pill_h = pill_h();
    // Previous and next episode, for a series, make it wider.
    #[allow(clippy::cast_precision_loss, reason = "two buttons at most")]
    let steps = parts::episode_buttons(shown) as f32;
    let left_w = Size::Large.height()
        + (3.0 + steps) * Size::Medium.height()
        + VOLUME_W
        + (4.0 + steps) * SPACING
        + 2.0 * PILL_PAD
        + 6.0
        + VOLUME_END;
    let left_pill = Rect::from_min_size(
        pos2(rect.left() + MARGIN - PILL_PAD, pills_mid - pill_h * 0.5),
        vec2(left_w, pill_h),
    );
    crate::welcome::spot(ui.ctx(), crate::welcome::Spot::PlayerControls, left_pill);
    let light = ui.scope_id().with("cinema-left-light");
    parts::panel(
        ui,
        ui.scope_id().with("cinema-left"),
        (left_pill, Glass::Clear),
        pill_h * 0.5,
        shown.seen,
        &GlassGroup::glass_interaction(ui.ctx(), light, left_pill),
    );
    let mut left = ui.new_child(
        UiBuilder::new()
            .max_rect(left_pill.shrink2(vec2(PILL_PAD, 0.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    left.spacing_mut().item_spacing.x = SPACING;
    // One highlight that flows between the pill's controls (toolbar.rs).
    let shared = GlassGroup::begin(&left, light);
    parts::play_pause(&mut left, shown, Size::Large, acts);
    parts::episode_steps(&mut left, shown, Size::Medium, acts);
    parts::skips(&mut left, shown, Size::Medium, acts);
    left.add_space(6.0);
    parts::volume(&mut left, shown, VOLUME_W, acts);
    shared.end(&left);
}

/// The right pill: episodes, chapters, subtitles, audio, quality, speed,
/// full screen. Returns whether the chapter strip, and the episode list,
/// are open (at most one is).
fn right_pill(
    ui: &mut egui::Ui,
    rect: Rect,
    shown: &Shown<'_>,
    pills_mid: f32,
    acts: &mut Vec<Act>,
) -> (bool, bool) {
    let pill_h = pill_h();
    let has_audio = shown.streams.is_some_and(|s| !s.audio.is_empty());
    let has_chapters = !shown.scenes.is_empty();
    let has_episodes = shown.episode.is_some();
    // The square buttons, and the quality badge, whose width follows its
    // words ("4K", "1080p").
    #[allow(clippy::cast_precision_loss, reason = "a handful of buttons")]
    let buttons =
        (3 + usize::from(has_audio) + usize::from(has_chapters) + usize::from(has_episodes)) as f32;
    let right_w = buttons * Size::Medium.height()
        + super::quality::button_width(ui, shown)
        + buttons * SPACING
        + 2.0 * PILL_PAD;
    let right_pill = Rect::from_min_size(
        pos2(
            rect.right() - MARGIN + PILL_PAD - right_w,
            pills_mid - pill_h * 0.5,
        ),
        vec2(right_w, pill_h),
    );
    crate::welcome::spot(ui.ctx(), crate::welcome::Spot::PlayerTracks, right_pill);
    let light = ui.scope_id().with("cinema-right-light");
    parts::panel(
        ui,
        ui.scope_id().with("cinema-right"),
        (right_pill, Glass::Clear),
        pill_h * 0.5,
        shown.seen,
        &GlassGroup::glass_interaction(ui.ctx(), light, right_pill),
    );
    let mut right = ui.new_child(
        UiBuilder::new()
            .max_rect(right_pill.shrink2(vec2(PILL_PAD, 0.0)))
            .layout(Layout::right_to_left(Align::Center)),
    );
    right.spacing_mut().item_spacing.x = SPACING;
    let shared = GlassGroup::begin(&right, light);
    parts::fullscreen(&mut right, shown, Size::Medium, acts);
    super::extras::button(&mut right, shown, right_pill, acts);
    super::quality::button(&mut right, shown, right_pill, acts);
    parts::audio_menu(&mut right, shown, acts);
    parts::subtitles_menu(&mut right, shown, acts);
    let mut strip_open = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(strip_id()).unwrap_or(false));
    if has_chapters {
        let response = parts::on_clear(|| {
            right.add(IconButton::plain(lucide::LIST_VIDEO, "Chapters").selected(strip_open))
        });
        parts::tip(&right, &response, "Chapters");
        if response.clicked() {
            strip_open = !strip_open;
            ui.ctx().data_mut(|d| d.insert_temp(strip_id(), strip_open));
            if strip_open {
                episodes::set_open(ui.ctx(), false);
            }
        }
    }
    let mut list_open = episodes::is_open(ui.ctx());
    if has_episodes {
        let response = parts::on_clear(|| {
            right.add(
                IconButton::plain(lucide::GALLERY_VERTICAL_END, episodes::LABEL)
                    .selected(list_open),
            )
        });
        parts::tip(&right, &response, episodes::LABEL);
        let hovered = response.contains_pointer();
        ui.ctx()
            .data_mut(|d| d.insert_temp(episodes::button_hovered_id(), hovered));
        if response.clicked() {
            list_open = !list_open;
            episodes::set_open(ui.ctx(), list_open);
            if list_open {
                strip_open = false;
                ui.ctx().data_mut(|d| d.insert_temp(strip_id(), false));
            }
        }
    }
    shared.end(&right);
    (strip_open && has_chapters, list_open && has_episodes)
}

/// The dark fades that keep the words and the bar readable over any
/// picture.
fn fades(ui: &egui::Ui, rect: Rect, seen: f32) {
    let dark = |alpha: f32| Color32::from_black_alpha(parts::byte(alpha * seen * 255.0));
    let mut mesh = Mesh::default();
    let foot = Rect::from_min_max(pos2(rect.left(), rect.bottom() - FOOT_FADE), rect.max);
    gradient(&mut mesh, foot, dark(0.0), dark(0.78));
    let top = Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + TOP_FADE));
    gradient(&mut mesh, top, dark(0.55), dark(0.0));
    ui.painter().add(mesh);
}

/// A vertical gradient over all of `rect`, `top` to `bottom`.
fn gradient(mesh: &mut Mesh, rect: Rect, top: Color32, bottom: Color32) {
    let base = u32::try_from(mesh.vertices.len()).unwrap_or(0);
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.add_triangle(base, base + 1, base + 2);
    mesh.add_triangle(base + 1, base + 2, base + 3);
}

/// Every chapter's still in a row on glass, over the bar; the one playing
/// outlined. Pressing one plays from it.
fn chapter_strip(
    ui: &mut egui::Ui,
    rect: Rect,
    foot: f32,
    shown: &Shown<'_>,
    seen: f32,
    acts: &mut Vec<Act>,
) {
    let height = STILL.y + STRIP_WORDS + STRIP_BAR + 2.0 * STRIP_PAD;
    let rise = (1.0 - seen) * 16.0;
    let place = Rect::from_min_max(
        pos2(rect.left() + MARGIN - STRIP_PAD, foot - height + rise),
        pos2(rect.right() - MARGIN + STRIP_PAD, foot + rise),
    );
    parts::panel(
        ui,
        Id::unique("player-strip-glass"),
        (place, Glass::Regular),
        22.0,
        seen * shown.seen,
        &crate::ui::state::Interaction::rest(),
    );
    let current = shown.scene_at(shown.now.position).map(|(n, _)| n);
    // The stills scroll right up to the glass's rounded sides (clipped just
    // inside them), and rest a padding in from them at either end: clipped
    // at the padding, the first and last were cut off on their outer side.
    let inner_rect = Rect::from_min_max(
        pos2(place.left() + STRIP_EDGE, place.top() + STRIP_PAD),
        pos2(
            place.right() - STRIP_EDGE,
            place.bottom() - STRIP_PAD + STRIP_BAR,
        ),
    );
    let mut inner = ui.new_child(UiBuilder::new().max_rect(inner_rect));
    inner.set_opacity(seen);
    crate::ui::layout::scroll_bar(&mut inner);
    // Opened, it shows the chapter playing in the middle;
    // from then on it stays where the user scrolls it.
    let placed_id = strip_id().with("placed");
    let placed = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(placed_id))
        .unwrap_or(false);
    let mut area = egui::ScrollArea::horizontal().id_salt("player-strip");
    if !placed && let Some(n) = current {
        ui.ctx().data_mut(|d| d.insert_temp(placed_id, true));
        #[allow(clippy::cast_precision_loss, reason = "a chapter's number")]
        let at = n as f32 * (STILL.x + 12.0) - (inner_rect.width() - STILL.x) * 0.5;
        area = area.horizontal_scroll_offset(at.max(0.0));
    }
    area.scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
        .show(&mut inner, |ui| {
            #[allow(clippy::cast_possible_truncation, reason = "a few points")]
            let edge = (STRIP_PAD - STRIP_EDGE) as i8;
            egui::Frame::NONE
                .inner_margin(egui::Margin::symmetric(edge, 0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        for (n, scene) in shown.scenes.iter().enumerate() {
                            if chapter_card(ui, shown, n, scene, current == Some(n)) {
                                acts.push(Act::Seek {
                                    to: scene.start,
                                    exact: true,
                                });
                            }
                        }
                    });
                });
        });
}

/// One chapter in the strip. Returns whether it was pressed.
fn chapter_card(
    ui: &mut egui::Ui,
    shown: &Shown<'_>,
    n: usize,
    scene: &crate::about::Scene,
    current: bool,
) -> bool {
    let (rect, response) =
        ui.allocate_exact_size(vec2(STILL.x, STILL.y + STRIP_WORDS), Sense::click());
    let name = parts::chapter_name(n, scene);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
    if !ui.is_rect_visible(rect) {
        return response.clicked();
    }
    let hot = ui
        .ctx()
        .animate_bool_with_time(response.id.with("hot"), response.hovered(), 0.15);
    let still = Rect::from_min_size(rect.min, STILL);
    let painter = ui.painter();
    let key = scene.image(shown.item_id);
    if let Some(texture) = shown.images.texture(&key) {
        painter.add(
            egui::epaint::RectShape::filled(still, CornerRadius::same(10), Color32::WHITE)
                .with_texture(
                    texture.id(),
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                ),
        );
    } else {
        if let Some(tag) = scene.image_tag.clone() {
            ImageStore::want(ui.ctx(), [(key, Some(tag))]);
        }
        painter.rect_filled(still, 10.0, color::track());
    }
    if hot > 0.0 {
        painter.rect_filled(still, 10.0, color::wash(parts::byte(hot * 30.0)));
    }
    if current {
        painter.rect_stroke(
            still,
            10.0,
            Stroke::new(2.0, color::primary()),
            StrokeKind::Inside,
        );
    }
    let name = crate::ui::label::fit(ui, &name, &text::caption(), STILL.x - 44.0);
    parts::words(
        ui,
        pos2(rect.left() + 2.0, still.bottom() + 14.0),
        Align2::LEFT_CENTER,
        &name,
        text::caption(),
        color::primary(),
    );
    parts::words(
        ui,
        pos2(rect.right() - 2.0, still.bottom() + 14.0),
        Align2::RIGHT_CENTER,
        &scene.at(),
        text::caption(),
        color::secondary(),
    );
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response.clicked()
}
