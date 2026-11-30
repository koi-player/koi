//! A library page's filters, as Jellyfin's web client has them
//! (features/0026): a **Filters** button opening a panel of titled groups —
//! Status, Features, Genres, Year, Parental rating, Tags, Video, Series —
//! a **Sort by** choice, and under them what is applied, each as a chip
//! that takes itself off. Nothing here moves as filters are set: the
//! toolbar and the row under it are always the same height.

use eframe::egui::{self, Align2, Rect, Sense, UiBuilder, Vec2, pos2};

use crate::shell::refine::{Options, Order, Refine, Seen, flow};
use crate::ui::components::{Button, ButtonKind, Chip, Popover, Select};
use crate::ui::label;
use crate::ui::tokens::{Size, color, popover, search_page as tokens, space, text};
use crate::widgets::icon::lucide;

pub(super) const FILTERS: &str = "Filters";
pub(super) const SORT: &str = "Sort by";
pub(super) const CLEAR_ALL: &str = "Clear all";

/// How tall the toolbar and the row of applied filters are together.
pub(super) fn height() -> f32 {
    2.0 * Size::Small.height() + tokens::REFINE_GAP
}

/// One thing a chip sets.
#[derive(Clone, Debug, PartialEq)]
enum Pick {
    Seen(Seen),
    Favourites,
    Liked,
    Disliked,
    Feature(api::ItemFeature),
    Genre(String),
    Decade(u32),
    Rating(String),
    Tag(String),
    Video(api::VideoFilter),
    Series(api::SeriesStatus),
}

impl Pick {
    fn label(&self) -> String {
        match self {
            Self::Seen(Seen::Unwatched) => "Unwatched".to_owned(),
            Self::Seen(Seen::Watched) => "Watched".to_owned(),
            Self::Seen(Seen::InProgress) => "In progress".to_owned(),
            Self::Seen(Seen::Any) => "Any".to_owned(),
            Self::Favourites => "Favourites".to_owned(),
            Self::Liked => "Liked".to_owned(),
            Self::Disliked => "Disliked".to_owned(),
            Self::Feature(api::ItemFeature::Subtitles) => "Subtitles".to_owned(),
            Self::Feature(api::ItemFeature::Trailer) => "Trailer".to_owned(),
            Self::Feature(api::ItemFeature::SpecialFeatures) => "Special features".to_owned(),
            Self::Feature(api::ItemFeature::ThemeSong) => "Theme song".to_owned(),
            Self::Feature(api::ItemFeature::ThemeVideo) => "Theme video".to_owned(),
            Self::Genre(name) | Self::Rating(name) | Self::Tag(name) => name.clone(),
            Self::Decade(start) => format!("{start}s"),
            Self::Video(api::VideoFilter::Hd) => "HD".to_owned(),
            Self::Video(api::VideoFilter::FourK) => "4K".to_owned(),
            Self::Video(api::VideoFilter::Sd) => "SD".to_owned(),
            Self::Video(api::VideoFilter::ThreeD) => "3D".to_owned(),
            Self::Video(api::VideoFilter::BluRay) => "Blu-ray".to_owned(),
            Self::Video(api::VideoFilter::Dvd) => "DVD".to_owned(),
            Self::Series(api::SeriesStatus::Continuing) => "Continuing".to_owned(),
            Self::Series(api::SeriesStatus::Ended) => "Ended".to_owned(),
        }
    }

    /// The label with what it is a filter of, for the applied row.
    fn applied_label(&self) -> String {
        let kind = match self {
            Self::Genre(_) => "Genre: ",
            Self::Decade(_) => "Year: ",
            Self::Rating(_) => "Rating: ",
            Self::Tag(_) => "Tag: ",
            Self::Video(_) => "Video: ",
            Self::Series(_) => "Series: ",
            Self::Feature(_) => "Has ",
            Self::Seen(_) | Self::Favourites | Self::Liked | Self::Disliked => "",
        };
        let name = self.label();
        if kind == "Has " {
            format!("{kind}{}", name.to_lowercase())
        } else {
            format!("{kind}{name}")
        }
    }

    fn is_on(&self, refine: &Refine) -> bool {
        match self {
            Self::Seen(seen) => refine.watched == *seen,
            Self::Favourites => refine.favourites,
            Self::Liked => refine.liked,
            Self::Disliked => refine.disliked,
            Self::Feature(feature) => refine.features.contains(feature),
            Self::Genre(name) => refine.genres.contains(name),
            Self::Decade(start) => refine.decade == Some(*start),
            Self::Rating(name) => refine.ratings.contains(name),
            Self::Tag(name) => refine.tags.contains(name),
            Self::Video(video) => refine.video.contains(video),
            Self::Series(status) => refine.series_status == Some(*status),
        }
    }

    /// Turns it on, or off if it is on.
    fn toggle(&self, refine: &mut Refine) {
        let on = self.is_on(refine);
        match self {
            Self::Seen(seen) => refine.watched = if on { Seen::Any } else { *seen },
            Self::Favourites => refine.favourites = !on,
            // Liked and disliked are opposites.
            Self::Liked => {
                refine.liked = !on;
                refine.disliked = false;
            }
            Self::Disliked => {
                refine.disliked = !on;
                refine.liked = false;
            }
            Self::Feature(feature) => flip(&mut refine.features, *feature, on),
            Self::Genre(name) => flip(&mut refine.genres, name.clone(), on),
            Self::Decade(start) => refine.decade = if on { None } else { Some(*start) },
            Self::Rating(name) => flip(&mut refine.ratings, name.clone(), on),
            Self::Tag(name) => flip(&mut refine.tags, name.clone(), on),
            Self::Video(video) => flip(&mut refine.video, *video, on),
            Self::Series(status) => refine.series_status = if on { None } else { Some(*status) },
        }
    }
}

fn flip<T: PartialEq>(list: &mut Vec<T>, value: T, on: bool) {
    if on {
        list.retain(|v| *v != value);
    } else {
        list.push(value);
    }
}

/// Everything applied, in the panel's order.
fn applied(refine: &Refine) -> Vec<Pick> {
    let mut all = Vec::new();
    if refine.watched != Seen::Any {
        all.push(Pick::Seen(refine.watched));
    }
    if refine.favourites {
        all.push(Pick::Favourites);
    }
    if refine.liked {
        all.push(Pick::Liked);
    }
    if refine.disliked {
        all.push(Pick::Disliked);
    }
    all.extend(refine.features.iter().copied().map(Pick::Feature));
    all.extend(refine.genres.iter().cloned().map(Pick::Genre));
    all.extend(refine.decade.map(Pick::Decade));
    all.extend(refine.ratings.iter().cloned().map(Pick::Rating));
    all.extend(refine.tags.iter().cloned().map(Pick::Tag));
    all.extend(refine.video.iter().copied().map(Pick::Video));
    all.extend(refine.series_status.map(Pick::Series));
    all
}

/// The panel's groups, with their chips.
fn sections(options: Option<&Options>, series: bool) -> Vec<(&'static str, Vec<Pick>)> {
    use api::{ItemFeature as F, SeriesStatus as S, VideoFilter as V};
    let mut all = vec![
        (
            "Status",
            vec![
                Pick::Seen(Seen::Unwatched),
                Pick::Seen(Seen::Watched),
                Pick::Seen(Seen::InProgress),
                Pick::Favourites,
                Pick::Liked,
                Pick::Disliked,
            ],
        ),
        (
            "Features",
            vec![
                Pick::Feature(F::Subtitles),
                Pick::Feature(F::Trailer),
                Pick::Feature(F::SpecialFeatures),
                Pick::Feature(F::ThemeSong),
                Pick::Feature(F::ThemeVideo),
            ],
        ),
    ];
    if let Some(options) = options {
        let named = |title, list: &[String], make: fn(String) -> Pick| {
            (!list.is_empty()).then(|| (title, list.iter().cloned().map(make).collect::<Vec<_>>()))
        };
        all.extend(named("Genres", &options.genres, Pick::Genre));
        if !options.decades.is_empty() {
            all.push((
                "Year",
                options.decades.iter().copied().map(Pick::Decade).collect(),
            ));
        }
        all.extend(named("Parental rating", &options.ratings, Pick::Rating));
        all.extend(named("Tags", &options.tags, Pick::Tag));
    }
    all.push((
        "Video",
        vec![
            Pick::Video(V::Hd),
            Pick::Video(V::FourK),
            Pick::Video(V::Sd),
            Pick::Video(V::ThreeD),
            Pick::Video(V::BluRay),
            Pick::Video(V::Dvd),
        ],
    ));
    if series {
        all.push((
            "Series",
            vec![Pick::Series(S::Continuing), Pick::Series(S::Ended)],
        ));
    }
    all
}

/// The orders a library offers, in the select's order.
const ORDERS: [(Order, &str); 4] = [
    (Order::Name, "Name"),
    (Order::Newest, "Release date"),
    (Order::Added, "Date added"),
    (Order::Rating, "Rating"),
];

/// Draws the toolbar and the row of what is applied in `rect` (as tall as
/// [`height`]). Whether the filters changed.
pub(super) fn show(
    ui: &mut egui::Ui,
    rect: Rect,
    refine: &mut Refine,
    options: Option<&Options>,
    series: bool,
) -> bool {
    let mut changed = false;
    let side = Size::Small.height();
    let toolbar = Rect::from_min_size(rect.min, Vec2::new(rect.width(), side));
    let mut bar = ui.new_child(
        UiBuilder::new()
            .id_salt("library-toolbar")
            .max_rect(toolbar)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    bar.spacing_mut().item_spacing.x = tokens::REFINE_GAP;

    // The Filters button, with how many are applied.
    let count = applied(refine).len();
    let name = if count == 0 {
        FILTERS.to_owned()
    } else {
        format!("{FILTERS} · {count}")
    };
    let anchor = bar.add(Chip::new(&name, count > 0).icon(lucide::LIST_FILTER).menu());
    changed |= panel(&bar, &anchor, refine, options, series);

    // Sort by.
    bar.add_space(space::M);
    label::show(&mut bar, SORT, text::caption(), color::TEXT_SECONDARY);
    let mut chosen = ORDERS
        .iter()
        .position(|(order, _)| *order == refine.order)
        .unwrap_or(0);
    let words: Vec<&str> = ORDERS.iter().map(|(_, words)| *words).collect();
    if bar
        .add(Select::new(&mut chosen, &words, SORT).size(Size::Small))
        .changed()
    {
        refine.order = ORDERS.get(chosen).map_or(Order::Name, |(order, _)| *order);
        changed = true;
    }
    if count > 0
        && bar
            .add(
                Button::new(CLEAR_ALL)
                    .icon(lucide::X)
                    .kind(ButtonKind::Plain)
                    .size(Size::Small),
            )
            .clicked()
    {
        let order = refine.order;
        *refine = Refine {
            order,
            ..Refine::default()
        };
        changed = true;
    }

    // What is applied, each a chip that takes itself off.
    let row = Rect::from_min_size(
        pos2(rect.left(), toolbar.bottom() + tokens::REFINE_GAP),
        Vec2::new(rect.width(), side),
    );
    changed |= applied_row(ui, row, refine);
    changed
}

/// The chips of what is applied, as many as fit on one line; "None applied"
/// when nothing is.
fn applied_row(ui: &mut egui::Ui, row: Rect, refine: &mut Refine) -> bool {
    let picks = applied(refine);
    if picks.is_empty() {
        label::draw(
            ui.painter(),
            row.left_center(),
            Align2::LEFT_CENTER,
            "No filters applied",
            text::caption(),
            color::TEXT_TERTIARY,
        );
        return false;
    }
    let labels: Vec<String> = picks.iter().map(Pick::applied_label).collect();
    // As many as fit, leaving room for "+n more" at the end.
    let more_room = 90.0;
    let mut shown = 0;
    let mut x = 0.0;
    for words in &labels {
        let width = chip_width(ui, words);
        if x + width > row.width() - more_room && shown + 1 < picks.len() {
            break;
        }
        x += width + tokens::REFINE_GAP;
        shown += 1;
    }
    let mut changed = false;
    let mut x = row.left();
    for (pick, words) in picks.iter().zip(&labels).take(shown) {
        let chip_rect = Rect::from_min_size(
            pos2(x, row.top()),
            Vec2::new(chip_width(ui, words), row.height()),
        );
        if ui
            .put(chip_rect, Chip::new(words, true).icon(lucide::X).plain())
            .clicked()
        {
            pick.toggle(refine);
            changed = true;
        }
        x = chip_rect.right() + tokens::REFINE_GAP;
    }
    if shown < picks.len() {
        label::draw(
            ui.painter(),
            pos2(x + space::XS, row.center().y),
            Align2::LEFT_CENTER,
            &format!("+{} more", picks.len() - shown),
            text::caption(),
            color::TEXT_SECONDARY,
        );
    }
    changed
}

/// How many chips a long group shows before "Show all".
const SHOWN: usize = 12;

fn expanded_id(title: &str) -> egui::Id {
    egui::Id::unique(("library-filter-group-open", title))
}

fn expanded(ctx: &egui::Context, title: &str) -> bool {
    ctx.data(|d| d.get_temp::<bool>(expanded_id(title)))
        .unwrap_or(false)
}

fn set_expanded(ctx: &egui::Context, title: &str, open: bool) {
    ctx.data_mut(|d| d.insert_temp(expanded_id(title), open));
}

/// How wide a small chip with `words` and a cross is.
fn chip_width(ui: &egui::Ui, words: &str) -> f32 {
    label::measure(ui, words, text::control(Size::Small.text())).x
        + 2.0 * Size::Small.pad_x()
        + Size::Small.height()
}

/// The popover of groups, opened by `anchor`. Whether a chip changed.
fn panel(
    ui: &egui::Ui,
    anchor: &egui::Response,
    refine: &mut Refine,
    options: Option<&Options>,
    series: bool,
) -> bool {
    // A long group (tags, genres) shows what is on and the first few, with
    // "Show all"; opened, it ends with "Show fewer".
    let groups: Vec<(&'static str, Vec<Pick>, usize)> = sections(options, series)
        .into_iter()
        .map(|(title, picks)| {
            let total = picks.len();
            if total <= SHOWN || expanded(ui.ctx(), title) {
                return (title, picks, total);
            }
            let (on, off): (Vec<Pick>, Vec<Pick>) =
                picks.into_iter().partition(|pick| pick.is_on(refine));
            let room = SHOWN.saturating_sub(on.len());
            let visible: Vec<Pick> = on.into_iter().chain(off.into_iter().take(room)).collect();
            (title, visible, total)
        })
        .collect();
    let inner = tokens::PANEL_WIDTH - 2.0 * popover::PAD;
    let title_height = text::line_height(text::caption().size);
    // Where each group's chips go, and how tall it all is.
    let mut laid = Vec::new();
    let mut y = 0.0;
    for (title, picks, total) in &groups {
        let mut labels: Vec<String> = picks.iter().map(Pick::label).collect();
        if *total > SHOWN {
            labels.push(if picks.len() < *total {
                format!("Show all {total}")
            } else {
                "Show fewer".to_owned()
            });
        }
        let places = flow(ui, &labels, inner);
        let chips_top = y + title_height + tokens::PANEL_TITLE_GAP;
        let chips_height = places.last().map_or(0.0, Rect::bottom);
        laid.push((*title, y, chips_top, places, labels));
        y = chips_top + chips_height + tokens::PANEL_SECTION_GAP;
    }
    let content = (y - tokens::PANEL_SECTION_GAP).max(0.0);
    let body = content.min(tokens::PANEL_MAX);
    let size = Vec2::new(tokens::PANEL_WIDTH, body + 2.0 * popover::PAD);

    let mut changed = false;
    let _ = Popover::new(size).show(ui, anchor, |ui| {
        egui::ScrollArea::vertical()
            .id_salt("library-filter-panel")
            .max_height(body)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                let origin = ui.cursor().min;
                for ((title, title_y, chips_top, places, labels), (_, picks, _)) in
                    laid.iter().zip(&groups)
                {
                    label::draw(
                        ui.painter(),
                        origin + Vec2::new(0.0, *title_y),
                        Align2::LEFT_TOP,
                        title,
                        text::caption(),
                        color::TEXT_SECONDARY,
                    );
                    for (n, (place, words)) in places.iter().zip(labels).enumerate() {
                        let rect = place.translate(origin.to_vec2() + Vec2::new(0.0, *chips_top));
                        match picks.get(n) {
                            Some(pick) => {
                                if ui
                                    .put(rect, Chip::new(words, pick.is_on(refine)).plain())
                                    .clicked()
                                {
                                    pick.toggle(refine);
                                    changed = true;
                                }
                            }
                            // The last chip of a long group opens or
                            // closes it.
                            None => {
                                if ui.put(rect, Chip::new(words, false).plain()).clicked() {
                                    set_expanded(ui.ctx(), title, !expanded(ui.ctx(), title));
                                }
                            }
                        }
                    }
                }
                ui.allocate_rect(
                    Rect::from_min_size(origin, Vec2::new(inner, content)),
                    Sense::hover(),
                );
            });
    });
    changed
}
