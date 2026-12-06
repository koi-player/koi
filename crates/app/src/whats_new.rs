//! What's new: the card a new version opens with. One step per highlight
//! (at most five), each an example to try at the top — a small mock-up from
//! the design system's own components — its title and one line; the
//! setup's step dots, Back and Next under them. It shows once for each set
//! of notes, and again from Settings → About. How to write one:
//! `.claude/skills/whats-new/SKILL.md`.

mod demos;
pub(crate) mod releases;
#[cfg(test)]
mod tests;

use eframe::egui::{
    self, Align, Align2, Id, Key, Layout, Order, Rect, Sense, UiBuilder, Vec2, pos2,
};

use crate::ui::components::{Button, StepDots};
use crate::ui::label;
use crate::ui::material::{Glass, Liquid};
use crate::ui::motion::{self, Preset};
use crate::ui::popup;
use crate::ui::state::Interaction;
use crate::ui::tokens::{Size, color, space, text, whats_new as tokens};
use crate::widgets::icon;

pub(crate) const NEXT: &str = "Next";
pub(crate) const BACK: &str = "Back";
pub(crate) const DONE: &str = "Done";
/// Closes the card from any step, as seen.
pub(crate) const SKIP: &str = "Skip";
/// What Skip is called, for tests and screen readers.
pub(crate) const SKIP_NAME: &str = "Skip What's new";
/// What the step dots are called, for tests and screen readers.
pub(crate) const STEPS: &str = "What's new";

/// The card's state.
#[derive(Debug, Default)]
pub(crate) struct WhatsNew {
    open: bool,
    step: usize,
    /// Counts the steps entered, so each comes in afresh.
    entered: u32,
    /// Counts the times it opened, so it pops in afresh.
    run: u32,
    demo: demos::State,
}

impl WhatsNew {
    /// Opens the newest notes from their first step.
    pub(crate) fn open(&mut self) {
        if releases::latest().is_none() {
            return;
        }
        self.open = true;
        self.step = 0;
        self.entered = 0;
        self.run = self.run.wrapping_add(1);
        self.demo = demos::State::default();
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    /// Draws the card over the app; true on the frame it closes.
    #[allow(clippy::too_many_lines, reason = "the card, top to bottom")]
    pub(crate) fn show(&mut self, ctx: &egui::Context) -> bool {
        let Some(release) = releases::latest() else {
            return false;
        };
        if !self.open {
            return false;
        }
        let count = release.highlights.len();
        self.step = self.step.min(count - 1);
        let screen = ctx.content_rect();
        let id = Id::unique("koi.whats-new");
        let moving = id.with(("run", self.run));
        let arrival = popup::presence(ctx, moving.with("arrival"), true);

        let width = tokens::WIDTH.min(screen.width() - 2.0 * space::XL);
        let measured = id.with("height");
        let height = ctx
            .data(|d| d.get_temp::<f32>(measured))
            .unwrap_or(tokens::DEMO + 160.0);
        let rect = Rect::from_center_size(screen.center(), Vec2::new(width, height));
        let mut asked = Asked::default();
        // One area for the dim and the card: two, and the dim could rise
        // over the card and take its clicks.
        let _ = popup::area(id.with("area"))
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                // The app dims behind the card, and takes no clicks.
                let _ = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(
                    screen,
                    0.0,
                    egui::Color32::from_black_alpha(crate::ui::material::to_u8(
                        255.0 * tokens::SCRIM * arrival.opacity,
                    )),
                );
                let ui = &mut ui.new_child(UiBuilder::new().max_rect(rect));
                let _ = Liquid::new(Glass::Regular)
                    .radius(tokens::RADIUS)
                    .appear(arrival.progress)
                    .opacity(arrival.opacity)
                    .shadow(crate::ui::tokens::menu::SHADOW)
                    // A dialog over the app: its words must win over the
                    // page's, as every dialog's do.
                    .min_frost(crate::ui::tokens::dialog::MIN_FROST)
                    .paint(ui, id.with("glass"), rect, &Interaction::rest());
                ui.set_opacity(popup::fade_of(arrival));
                let inner = rect.shrink(tokens::PAD);
                let mut content = ui.new_child(
                    UiBuilder::new()
                        .id_salt(("whats-new-card", self.step))
                        .max_rect(Rect::from_min_size(
                            inner.min,
                            Vec2::new(inner.width(), f32::INFINITY),
                        ))
                        .layout(Layout::top_down(Align::Min)),
                );
                content.spacing_mut().item_spacing.y = space::S;
                masthead(&mut content, self.step, count);
                content.add_space(space::XS);

                // The step's example, then its words: they come in afresh
                // at each step.
                let entering = motion::animate_from(
                    ctx,
                    moving.with(("enter", self.entered)),
                    0.0,
                    1.0,
                    Preset::Smooth,
                )
                .clamp(0.0, 1.0);
                let highlight = &release.highlights[self.step];
                let (stage, _) = content
                    .allocate_exact_size(Vec2::new(inner.width(), tokens::DEMO), Sense::hover());
                content
                    .painter()
                    .rect_filled(stage, tokens::DEMO_RADIUS, color::group());
                content.scope(|ui| {
                    ui.set_opacity(entering);
                    demos::show(ui, stage, highlight.demo, &mut self.demo);
                });
                content.add_space(space::XS);
                content.scope(|ui| {
                    ui.set_opacity(entering);
                    heading(ui, highlight.icon, highlight.title);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(highlight.line)
                                .font(text::body())
                                .color(color::secondary()),
                        )
                        .wrap(),
                    );
                });
                content.add_space(space::XS);
                asked = footer(&mut content, moving.with("dots"), self.step, count);
                let used = content.min_rect().height() + 2.0 * tokens::PAD;
                if (used - height).abs() > 0.5 {
                    ctx.data_mut(|d| d.insert_temp(measured, used));
                    ctx.request_repaint();
                }
            });

        let escape = ctx.input(|i| i.key_pressed(Key::Escape));
        let right = ctx.input(|i| i.key_pressed(Key::ArrowRight));
        let left = ctx.input(|i| i.key_pressed(Key::ArrowLeft));
        if asked.close || escape || (asked.next && self.step + 1 == count) {
            self.open = false;
            return true;
        }
        if (asked.next || right) && self.step + 1 < count {
            self.go(self.step + 1);
        } else if (asked.back || left) && self.step > 0 {
            self.go(self.step - 1);
        }
        false
    }

    fn go(&mut self, step: usize) {
        self.step = step;
        self.entered = self.entered.wrapping_add(1);
    }
}

/// What the card's buttons asked on this frame.
#[derive(Debug, Default, Clone, Copy)]
struct Asked {
    next: bool,
    back: bool,
    close: bool,
}

/// The card's own heading, as a Settings row's: the sparkles on an accent
/// tile, "What's new in Koi", and how far along the steps are at the right.
fn masthead(ui: &mut egui::Ui, step: usize, count: usize) {
    let font = text::headline();
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), tokens::TILE),
        Sense::hover(),
    );
    let painter = ui.painter();
    let tile = Rect::from_min_size(rect.min, Vec2::splat(tokens::TILE));
    painter.rect_filled(tile, tokens::TILE_RADIUS, color::TILE);
    label::draw_centred_ink(
        painter,
        tile.center(),
        &icon::lucide::SPARKLES.to_string(),
        icon::font(tokens::TILE_ICON),
        egui::Color32::WHITE,
    );
    label::draw(
        painter,
        pos2(tile.right() + space::M, rect.center().y),
        Align2::LEFT_CENTER,
        "What's new in Koi",
        font,
        color::primary(),
    );
    label::draw(
        painter,
        rect.right_center(),
        Align2::RIGHT_CENTER,
        &format!("{} of {count}", step + 1),
        text::caption(),
        color::tertiary(),
    );
}

/// The highlight's icon, in the accent on a faint accent disc, and its
/// title.
fn heading(ui: &mut egui::Ui, glyph: char, title: &str) {
    let font = text::heading();
    let line = text::line_height(font.size).max(tokens::BADGE);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), line), Sense::hover());
    let disc = Rect::from_min_size(
        pos2(rect.left(), rect.center().y - tokens::BADGE * 0.5),
        Vec2::splat(tokens::BADGE),
    );
    ui.painter().circle_filled(
        disc.center(),
        tokens::BADGE * 0.5,
        color::ACCENT.gamma_multiply(0.18),
    );
    label::draw_centred_ink(
        ui.painter(),
        disc.center(),
        &glyph.to_string(),
        icon::font(tokens::BADGE_ICON),
        color::ACCENT,
    );
    label::draw(
        ui.painter(),
        pos2(disc.right() + space::M, rect.center().y),
        Align2::LEFT_CENTER,
        title,
        font,
        color::primary(),
    );
}

/// The step dots at the left; Skip, Back and Next (Done on the last) at
/// the right.
///
/// The dots get `dots_id`, which stays from step to step: under the card's
/// content, whose id changes with the step, they would start afresh at each
/// one and never glide.
fn footer(ui: &mut egui::Ui, dots_id: Id, step: usize, count: usize) -> Asked {
    let mut asked = Asked::default();
    let (row, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), Size::Small.height()),
        Sense::hover(),
    );
    let mut dots = ui.new_child(
        UiBuilder::new()
            .scope_id(dots_id)
            .max_rect(row)
            .layout(Layout::left_to_right(Align::Center)),
    );
    dots.add(StepDots::new(step, count, STEPS));
    let last = step + 1 == count;
    let mut buttons = ui.new_child(
        UiBuilder::new()
            .max_rect(row)
            .layout(Layout::right_to_left(Align::Center)),
    );
    buttons.spacing_mut().item_spacing.x = space::XS;
    asked.next = buttons
        .add(Button::prominent(if last { DONE } else { NEXT }).size(Size::Small))
        .clicked();
    if step > 0 {
        asked.back = buttons.add(Button::plain(BACK)).clicked();
    }
    // Leaves the rest unread; on the last step Done does the same.
    if !last {
        asked.close = buttons.add(Button::plain(SKIP).named(SKIP_NAME)).clicked();
    }
    asked
}
