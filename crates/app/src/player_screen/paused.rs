//! The pause screen: a few seconds after the film is paused with the
//! pointer still, the picture dims and what is playing comes up at the
//! left — its name, its facts, every rating chosen for the detail card,
//! and its story. When it ends is left to the controls' own pill, which
//! has its own setting.
//!
//! Pausing is when people look a film up, so this is where the ratings get
//! room: all of them, each opening its site. Nowhere else in the player can
//! a link leave Koi without breaking into the film. Once up it stays until
//! playback goes on, so the pointer can reach a rating; moving it brings the
//! controls back over it as usual. A click anywhere else on the picture
//! plays, as it always does.

use eframe::egui::{self, Align2, Color32, Id, Mesh, Rect, Sense, Vec2, pos2};

use crate::media::MediaCard;
use crate::ratings::{self, Score};
use crate::ui::components::Button;
use crate::ui::label;
use crate::ui::tokens::{Size, color::on_picture, space, text};

/// Seconds paused, with the pointer and keys still, before it comes up: a
/// quick pause to fetch a drink stays a clean picture.
const AFTER: f64 = 5.0;
/// How long it takes to fade in and out.
const FADE: f32 = 0.4;
/// The widest the words run, and how many lines of story.
const WIDTH: f32 = 620.0;
const STORY_LINES: usize = 3;
/// How dark the whole picture gets, and the left side under the words.
const DIM: f32 = 0.35;
const SHADE: f32 = 0.82;
/// A rating's mark, a bit larger than the detail card's: read from a sofa.
const MARK: f32 = 22.0;

fn since_id(item_id: &str) -> Id {
    Id::unique(("player-paused-since", item_id))
}

fn up_id(item_id: &str) -> Id {
    Id::unique(("player-paused-up", item_id))
}

/// Whether the pause screen is up for `item_id`. `may` is whether it may
/// be at all (paused, a picture there, no credits view); `last_stir` is
/// when the pointer or a key last moved. Up once paused and still for
/// [`AFTER`] seconds, then until `may` stops.
pub(super) fn up(ctx: &egui::Context, item_id: &str, may: bool, last_stir: f64) -> bool {
    let time = ctx.input(|i| i.time);
    if !may {
        ctx.data_mut(|d| {
            d.remove::<f64>(since_id(item_id));
            d.remove::<bool>(up_id(item_id));
        });
        return false;
    }
    if ctx.data(|d| d.get_temp::<bool>(up_id(item_id)).unwrap_or(false)) {
        return true;
    }
    let since = ctx.data_mut(|d| *d.get_temp_mut_or_insert_with(since_id(item_id), || time));
    // A menu open is someone choosing, not resting.
    let still_from = since.max(last_stir);
    if super::parts::menu_open(ctx) || time - still_from < AFTER {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(
            (AFTER - (time - still_from)).max(0.05),
        ));
        return false;
    }
    ctx.data_mut(|d| d.insert_temp(up_id(item_id), true));
    true
}

/// How far it is shown (0–1), faded.
pub(super) fn seen(ctx: &egui::Context, item_id: &str, up: bool) -> f32 {
    ctx.animate_bool_with_time(Id::unique(("player-paused-seen", item_id)), up, FADE)
}

/// The facts under the name: the year, the length, the age rating and two
/// genres.
fn facts(card: &MediaCard) -> String {
    let mut facts: Vec<String> = Vec::new();
    if let Some(year) = card.year {
        facts.push(year.to_string());
    }
    if let Some(minutes) = card.runtime_minutes.filter(|m| *m > 0) {
        facts.push(crate::media::format_runtime(minutes));
    }
    if !card.official_rating.is_empty() {
        facts.push(card.official_rating.clone());
    }
    facts.extend(card.genres.iter().take(2).cloned());
    facts.join(" · ")
}

/// Whether the whole story is open for `item_id`, rather than its first
/// [`STORY_LINES`].
fn story_open_id(item_id: &str) -> Id {
    Id::unique(("player-paused-story-open", item_id))
}

/// The screen over `rect`, `seen` far in: the dimmed picture and the words.
pub(super) fn show(
    ui: &mut egui::Ui,
    rect: Rect,
    (title, subtitle): (&str, Option<&str>),
    card: &MediaCard,
    seen: f32,
) {
    if seen <= 0.0 {
        return;
    }
    // A film's second line is its year, which the facts line already says.
    let year = card.year.map(|y| y.to_string());
    let subtitle = subtitle.filter(|line| Some(*line) != year.as_deref());
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, Color32::BLACK.gamma_multiply(DIM * seen));
    // Dark at the left, clear by two thirds across: the words read on any
    // picture, and the film still shows at the right.
    let shade = Color32::BLACK.gamma_multiply(SHADE * seen);
    let mut mesh = Mesh::default();
    let fade = Rect::from_min_max(
        rect.min,
        pos2(rect.left() + rect.width() * 0.66, rect.bottom()),
    );
    crate::detail::gradient(
        &mut mesh,
        fade,
        [shade, Color32::TRANSPARENT, Color32::TRANSPARENT, shade],
    );
    painter.add(mesh);

    let scores = ratings::scores(ui.ctx(), card);
    let left = rect.left() + super::cinema::MARGIN * 2.0;
    let width = WIDTH
        .min(rect.width() - super::cinema::MARGIN * 4.0)
        .max(200.0);
    let mut words = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("player-paused")
            .max_rect(Rect::from_min_size(
                pos2(left, rect.top()),
                Vec2::new(width, rect.height()),
            ))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    words.set_opacity(seen);
    words.spacing_mut().item_spacing.y = space::S;
    let open_id = story_open_id(&card.item_id);
    let open = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(open_id).unwrap_or(false));
    let story = (!card.overview.is_empty()).then(|| story(&words, &card.overview, width, open));
    // A story that fits needs no button; one opened keeps it, to close again.
    let toggle = story.as_ref().is_some_and(|galley| open || galley.elided);
    // Centred on the window's height: laid out once to measure, then placed.
    let height = block_height(
        subtitle.is_some(),
        card,
        &scores,
        story.as_ref().map(|galley| galley.size().y),
        toggle,
    );
    words.add_space(((rect.height() - height) * 0.5).max(space::XXL));
    label::show(
        &mut words,
        "You're watching",
        text::body(),
        on_picture::SECONDARY,
    );
    label::show(&mut words, title, text::display(), on_picture::PRIMARY);
    if let Some(line) = subtitle {
        label::show(&mut words, line, text::headline(), on_picture::PRIMARY);
    }
    let facts = facts(card);
    if !facts.is_empty() {
        label::show(&mut words, facts, text::body(), on_picture::SECONDARY);
    }
    if !scores.is_empty() {
        words.add_space(space::XS);
        words.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(space::XL, space::S);
            for score in &scores {
                rating(ui, score);
            }
        });
        words.add_space(space::XS);
    }
    if let Some(galley) = story {
        let (at, _) = words.allocate_exact_size(galley.size(), Sense::hover());
        words.painter().galley(at.min, galley, on_picture::PRIMARY);
    }
    if toggle {
        let label = if open { "Show less" } else { "Read more" };
        let button = Button::glass(label).size(Size::Small).named("Story");
        if words.add(button).clicked() {
            ui.ctx().data_mut(|d| d.insert_temp(open_id, !open));
        }
    }
}

/// The story, wrapped to `width`: cut at [`STORY_LINES`] unless `open`.
fn story(ui: &egui::Ui, overview: &str, width: f32, open: bool) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(
        overview.to_owned(),
        text::body(),
        on_picture::PRIMARY,
        width,
    );
    if !open {
        job.wrap.max_rows = STORY_LINES;
    }
    ui.fonts_mut(|fonts| fonts.layout_job(job))
}

/// How tall the words are, to centre them.
fn block_height(
    subtitle: bool,
    card: &MediaCard,
    scores: &[Score],
    story: Option<f32>,
    toggle: bool,
) -> f32 {
    let line = |font: egui::FontId| text::line_height(font.size);
    let mut rows = vec![line(text::body()), line(text::display())];
    if subtitle {
        rows.push(line(text::headline()));
    }
    if !facts(card).is_empty() {
        rows.push(line(text::body()));
    }
    if !scores.is_empty() {
        rows.push(MARK.max(line(text::headline())) + 2.0 * space::XS);
    }
    rows.extend(story);
    if toggle {
        rows.push(Size::Small.height());
    }
    #[allow(clippy::cast_precision_loss, reason = "a handful of rows")]
    let gaps = rows.len().saturating_sub(1) as f32 * space::S;
    rows.iter().sum::<f32>() + gaps
}

/// One rating: the site's mark and its score, a link to the title's page
/// there when the server knows it.
fn rating(ui: &mut egui::Ui, score: &Score) {
    let font = text::headline();
    let ctx = ui.ctx().clone();
    let mark_width = ratings::badge_width(&ctx, score.badge, MARK);
    let drawn = score.words.as_str();
    let gap = space::S;
    let words = label::measure(ui, drawn, font.clone());
    let height = MARK.max(text::line_height(font.size));
    let (place, response) = ui.allocate_exact_size(
        Vec2::new(mark_width + gap + words.x, height),
        if score.url.is_some() {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    ratings::linked(ui, score, &response, place);
    ratings::paint_badge(
        &ctx,
        ui.painter(),
        score.badge,
        place.left(),
        place.center().y,
        MARK,
    );
    label::draw(
        ui.painter(),
        pos2(place.left() + mark_width + gap, place.center().y),
        Align2::LEFT_CENTER,
        drawn,
        font,
        on_picture::PRIMARY,
    );
}
