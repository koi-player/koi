//! The card grid + its expand-to-detail transition — the first screen of the
//! post-reset UI (AGENTS.md §7, 2026-11-23). Built on exactly the three
//! things that survived the design reset: `widgets::glass`, `widgets::shapes`
//! (continuous corners), and `motion.rs` (springs). Everything else here is
//! new and deliberately plain (no custom chrome/typography yet) until the
//! rest of the UI is designed around this interaction.
//!
//! The interaction: clicking a poster doesn't navigate away — it morphs in
//! place into a centered, enlarged "detail" card (pan-to-center, then up,
//! and grow), Apple/iOS "shared element" style, with its title/subtitle/
//! synopsis and a Play button revealed once mostly expanded. Clicking
//! outside it, or its close button, reverses the same animation.

use std::collections::HashMap;

use eframe::egui::{
    self, Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, TextureHandle, Vec2,
};

use api::ImageType;

use crate::dev_art;
use crate::images::{ImageKey, ImageStore};
use crate::media::{HomeData, MediaCard, Shape};
use crate::motion;
use crate::session::UiAction;
use crate::widgets::glass;
use crate::widgets::icon;
use crate::widgets::shapes as shapes_widget;

/// The max width requested for an on-demand title-logo fetch (features/0006
/// follow-up: the full-screen detail view). Logos are transparent PNGs, so
/// this stays modest — unlike the poster, it's never cropped/covered.
const LOGO_REQ_W: u32 = 600;
/// A logo image's own max render height (its width follows from its aspect
/// ratio) — also used, before any logo has actually loaded, as the estimate
/// of how tall that row will be, so the scrim can be sized to cover it.
const LOGO_MAX_H: f32 = 90.0;
/// Estimated rendered height of the plain-text title line (40pt + leading)
/// — the plain-text fallback's equivalent of `LOGO_MAX_H`.
const TITLE_TEXT_H: f32 = 54.0;
/// The Play/Add buttons row's fixed height.
const BUTTON_H: f32 = 44.0;
/// Reserved height for the synopsis block — enough for a handful of wrapped
/// lines. A real layout would measure the actual wrapped text height; this
/// is a fixed budget instead (simpler, and good enough for a typical
/// one-to-three-sentence overview).
const DESCRIPTION_H: f32 = 76.0;

/// The content column's deliberate vertical rhythm, tightest within a
/// cluster and widest at a real section break — not just whatever gap
/// happened to leave room (a design-pass tuning, 2026-11-24): logo/title and
/// tags read as one header cluster (tight), then increasingly more air
/// moving into the interactive row, the synopsis, and finally the meta
/// line, which also needs enough clearance for the rating badge's own
/// height above the baseline, not just the text line itself.
const GAP_TITLE_TO_TAGS: f32 = 12.0;
const GAP_TAGS_TO_BUTTONS: f32 = 20.0;
const GAP_BUTTONS_TO_DESCRIPTION: f32 = 20.0;
const GAP_DESCRIPTION_TO_META: f32 = 30.0;

/// The server-side max width requested for grid poster art (also the
/// prefetch key used in `app.rs`) — plenty for a ~150px-wide grid card, but
/// visibly soft once stretched up to the detail card's size.
pub(crate) const POSTER_REQ_W: u32 = 320;

/// The server-side max width requested for the *detail* card's poster —
/// fetched on demand only when a card is actually clicked (not prefetched
/// for the whole grid, unlike `POSTER_REQ_W`), since the detail card can be
/// ~2-4x the grid card's width.
const DETAIL_POSTER_REQ_W: u32 = 960;

const CARD_W: f32 = 150.0;
const CARD_H: f32 = CARD_W * 1.5; // 2:3 poster aspect
const GRID_SPACING: f32 = 18.0;
const TITLE_SPACE: f32 = 42.0;
const CORNER_RADIUS: f32 = 16.0;

/// What's needed to kick off an on-demand image fetch (the bigger detail
/// poster, the title logo) the moment a card is clicked — `None` when
/// there's no live server to fetch from (dev-preview, or mid-restore).
pub(crate) struct NetworkContext<'a> {
    pub(crate) client: &'a api::Client,
    pub(crate) runtime: &'a tokio::runtime::Handle,
}

/// The expand/collapse spring's `egui::Id` key — shared between where it's
/// stepped (`draw_detail_overlay`) and where it must be explicitly reset to
/// `0.0` on a card's first-ever click (`draw_grid`; see `motion::reset_spring`).
const EXPAND_SPRING_ID: &str = "library_card_expand";

/// `SwiftUI` `interactiveSpring`-flavored but slower than the glass material's
/// own press feedback (`widgets::glass::PRESS_OMEGA`) — this is a much bigger
/// on-screen motion (a whole card panning/growing), not a small press dip, so
/// it's given more time to read clearly: `omega = 2π/0.42s`, `zeta = 0.9`
/// (almost no overshoot — a big shape overshooting its own bounds looks like
/// a glitch, not "bouncy").
const EXPAND_OMEGA: f32 = 14.959_97;
const EXPAND_ZETA: f32 = 0.9;

/// The "zoom to fullscreen on Play" spring's id — independent of
/// `EXPAND_SPRING_ID` (open/close) so pressing Play while already fully open
/// animates *from* the detail card's rect, not from the grid card's (owner,
/// 2026-11-24: "make it zoom into fullscreen when you click play"). Reuses
/// the same omega/zeta — it's the same kind of motion (a whole surface
/// growing), just a second, later leg of it.
const ZOOM_SPRING_ID: &str = "library_card_zoom";

/// Persistent state for the card screen: which item (if any) is expanded,
/// and the generated placeholder textures for items with no real art yet.
pub(crate) struct LibraryState {
    selected: Option<Selected>,
    placeholders: HashMap<String, TextureHandle>,
    /// Every visible card's rect, refreshed every frame by `draw_grid` — the
    /// expand/collapse animation reads *this* for its start/end point, not a
    /// rect frozen at click time, so a window resize while a card is open
    /// doesn't leave it animating back to a now-stale position (owner,
    /// 2026-11-24: "the animation back to the original position fails").
    card_rects: HashMap<String, Rect>,
    #[cfg(debug_assertions)]
    glass_debug: crate::dev_glass_panel::DebugPanel,
}

impl LibraryState {
    pub(crate) fn new() -> Self {
        Self {
            selected: None,
            placeholders: HashMap::new(),
            card_rects: HashMap::new(),
            #[cfg(debug_assertions)]
            glass_debug: crate::dev_glass_panel::DebugPanel::default(),
        }
    }
}

/// A snapshot of the clicked card, captured once at click time: the item's
/// display data plus the exact rect it occupied in the grid (the morph's
/// start/end point).
struct Selected {
    item_id: String,
    title: String,
    overview: String,
    year: Option<i32>,
    genres: Vec<String>,
    official_rating: String,
    runtime_minutes: Option<u32>,
    logo_tag: Option<String>,
    backdrop_tag: Option<String>,
    /// Filled in by a background `trailer::resolve_any_cached` task (see
    /// `select_card`) once it completes — `None` while still resolving, if
    /// the item has no `RemoteTrailers` entry, or if resolution failed.
    /// `draw_card_art` is what actually calls `player::load_with_user_agent`
    /// for this, every frame, rather than the background task doing it
    /// once: `player::load` silently no-ops until `PLAYER` has been
    /// initialized, which only happens from *inside* `player::paint`'s GL
    /// callback (it needs a live GL context) — calling `load` once, from a
    /// background task that may well finish before the first `paint` call
    /// ever happens, could lose the load attempt forever. Retrying it every
    /// frame from the UI thread (where `paint` also runs) means it always
    /// eventually lands once `PLAYER` exists; `load`'s own "already the
    /// loaded url?" check makes the repeat calls cheap once it has.
    resolved_trailer: std::sync::Arc<std::sync::Mutex<Option<crate::trailer::ResolvedTrailer>>>,
    /// Whether this item has any `RemoteTrailers` at all — gates whether
    /// `draw_card_art` bothers calling `player::paint` for the (possibly
    /// still-resolving) trailer preview in the first place.
    has_trailer: bool,
    origin: Rect,
    /// `true` while opening/open; set `false` to play the same animation in
    /// reverse. Cleared back to `None` only once fully collapsed.
    open: bool,
    /// `true` once Play has been pressed — drives the zoom-to-fullscreen
    /// spring (`ZOOM_SPRING_ID`); once that spring settles, the overlay
    /// hands off to the real fullscreen player via `UiAction::Play`.
    zooming: bool,
}

/// Render the card grid (and, on top, the detail overlay if a card is
/// expanded). Returns the UI action for this frame (a Play request, a
/// logout request, or none).
pub(crate) fn screen(
    ui: &mut egui::Ui,
    state: &mut LibraryState,
    home: &HomeData,
    images: &ImageStore,
    network: Option<&NetworkContext<'_>>,
) -> UiAction {
    let mut action = UiAction::None;
    let ctx = ui.ctx().clone();

    #[cfg(debug_assertions)]
    state.glass_debug.show(&ctx);

    ui.horizontal(|ui| {
        ui.add_space(4.0);
        ui.heading("Recently Added Movies");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Log out").clicked() {
                action = UiAction::Logout;
            }
        });
    });
    ui.add_space(8.0);

    // No real items loaded yet (not connected to a server with content, or
    // still loading) — show a small set of placeholder items so the
    // interaction itself can still be built/tested without live data.
    let demo;
    let items: &[MediaCard] = if home.latest.is_empty() {
        demo = demo_items();
        &demo
    } else {
        &home.latest
    };

    draw_grid(ui, state, images, items, network);
    draw_detail_overlay(ui, &ctx, state, images, &mut action);

    action
}

/// Applies any `OpenCard`/`PressPlay` automation commands against this
/// screen's own state, the same real `select_card` path a click would use
/// — see `dev_automation`'s module doc for why commands drive app state
/// directly instead of simulating input. Call this *before* `screen`, using
/// the exact same `images`/`network` it would get. `ClosePlayer` and
/// `Screenshot` aren't library-specific, so `app.rs` handles those itself.
#[cfg(debug_assertions)]
pub(crate) fn debug_apply_automation(
    ui: &egui::Ui,
    state: &mut LibraryState,
    home: &HomeData,
    images: &ImageStore,
    network: Option<&NetworkContext<'_>>,
    commands: &[crate::dev_automation::Command],
) {
    if commands.is_empty() {
        return;
    }
    let ctx = ui.ctx().clone();
    let demo;
    let items: &[MediaCard] = if home.latest.is_empty() {
        demo = demo_items();
        &demo
    } else {
        &home.latest
    };
    for command in commands {
        match command {
            crate::dev_automation::Command::OpenCard { title } => {
                let query = title.to_lowercase();
                if let Some(card) = items
                    .iter()
                    .find(|c| c.title.to_lowercase().contains(&query))
                {
                    let rect = state.card_rects.get(&card.item_id).copied().unwrap_or(
                        Rect::from_min_size(Pos2::new(100.0, 100.0), Vec2::new(CARD_W, CARD_H)),
                    );
                    select_card(&ctx, images, network, state, card, rect);
                    tracing::info!(title = %card.title, "automation: opened card");
                } else {
                    tracing::warn!(query = title, "automation: no card matches this title");
                }
            }
            crate::dev_automation::Command::PressPlay => {
                if let Some(sel) = &mut state.selected {
                    sel.zooming = true;
                    tracing::info!(title = %sel.title, "automation: pressed play");
                } else {
                    tracing::warn!("automation: press_play with no card open");
                }
            }
            // Not the library's: `app.rs` and `dev_automation` handle these.
            crate::dev_automation::Command::ClosePlayer
            | crate::dev_automation::Command::TogglePause
            | crate::dev_automation::Command::Mute { .. }
            | crate::dev_automation::Command::Screenshot { .. }
            | crate::dev_automation::Command::PerfMark { .. }
            | crate::dev_automation::Command::PerfDump { .. }
            | crate::dev_automation::Command::PerfReset => {}
        }
    }
}

fn draw_grid(
    ui: &mut egui::Ui,
    state: &mut LibraryState,
    images: &ImageStore,
    items: &[MediaCard],
    network: Option<&NetworkContext<'_>>,
) {
    let ctx = ui.ctx().clone();
    let avail_w = ui.available_width();
    let cell_w = CARD_W + GRID_SPACING;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let columns = ((avail_w + GRID_SPACING) / cell_w).floor().max(1.0) as usize;
    let row_h = CARD_H + TITLE_SPACE + GRID_SPACING;
    #[allow(clippy::cast_precision_loss)]
    let rows = items.len().div_ceil(columns) as f32;
    let total_h = rows * row_h;

    egui::ScrollArea::vertical().show(ui, |ui| {
        let (area, _) = ui.allocate_exact_size(Vec2::new(avail_w, total_h), Sense::hover());
        let origin = area.min;
        let painter = ui.painter().clone();

        for (idx, card) in items.iter().enumerate() {
            let col = idx % columns;
            let row = idx / columns;
            #[allow(clippy::cast_precision_loss)]
            let pos = origin + Vec2::new(col as f32 * cell_w, row as f32 * row_h);
            let rect = Rect::from_min_size(pos, Vec2::new(CARD_W, CARD_H));
            // Recorded even for an off-screen/culled card (below) — the
            // selected item's rect must stay current while expanded even if
            // it's scrolled out of view, so the close animation still has
            // a correct, up-to-date target.
            state.card_rects.insert(card.item_id.clone(), rect);
            if !ui.is_rect_visible(rect) {
                continue;
            }

            let is_expanding_from_here = state
                .selected
                .as_ref()
                .is_some_and(|s| s.item_id == card.item_id);
            let response = ui
                .interact(
                    rect,
                    ui.scope_id().with(("library_card", idx)),
                    Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let hover_t = ui.ctx().animate_bool_with_time(
                response.id.with("hover"),
                response.hovered() && state.selected.is_none(),
                motion::DUR_FAST,
            );
            let draw_rect = rect.translate(Vec2::new(0.0, -4.0 * hover_t));

            if !is_expanding_from_here {
                let texture = texture_for(&ctx, images, &mut state.placeholders, card);
                shapes_widget::paint_continuous_texture(
                    &painter,
                    draw_rect,
                    CORNER_RADIUS,
                    texture.id(),
                );
                if hover_t > 0.01 {
                    shapes_widget::stroke_continuous_rect(
                        &painter,
                        draw_rect,
                        CORNER_RADIUS,
                        Stroke::new(1.5, Color32::from_white_alpha(scale_u8(hover_t, 130.0))),
                    );
                }
            }

            let text_rect = Rect::from_min_size(
                Pos2::new(rect.left(), rect.bottom() + 6.0),
                Vec2::new(CARD_W, TITLE_SPACE),
            );
            ui.scope_builder(egui::UiBuilder::new().max_rect(text_rect), |ui| {
                ui.set_clip_rect(text_rect);
                ui.vertical(|ui| {
                    ui.label(RichText::new(&card.title).strong().size(13.5));
                    if !card.subtitle.is_empty() {
                        ui.label(RichText::new(&card.subtitle).weak().size(11.5));
                    }
                });
            });

            if response.clicked() && state.selected.is_none() {
                select_card(&ctx, images, network, state, card, rect);
            }
        }
    });
}

/// Starts expanding `card` into the detail view: kicks off its on-demand
/// art fetches (bigger poster, logo, backdrop — none of these are
/// prefetched for the whole grid, only for the one item actually opened)
/// and seeds the expand spring/builds the `Selected` snapshot.
fn select_card(
    ctx: &egui::Context,
    images: &ImageStore,
    network: Option<&NetworkContext<'_>>,
    state: &mut LibraryState,
    card: &MediaCard,
    rect: Rect,
) {
    // Without this, a card's very first-ever click doesn't animate: the
    // spring would seed itself at its own target (open) instead of 0 (see
    // `motion::reset_spring`'s doc).
    motion::reset_spring(ctx, egui::Id::unique(EXPAND_SPRING_ID), 0.0);
    motion::reset_spring(ctx, egui::Id::unique(ZOOM_SPRING_ID), 0.0);
    // Same bug, different animation primitive: `Context::animate_bool_with_time`
    // *also* seeds an id's very first use at its target value with no
    // animation (confirmed in egui's own `animation_manager.rs`), which
    // would make `draw_card_art`'s enriched-art crossfade just pop straight
    // to fully visible the first time this item's id is ever animated.
    // Calling it once here with `false` plants a real "currently invisible"
    // starting point before the fetch can possibly finish, so the later
    // `true` call in `draw_card_art` has something to actually animate from.
    ctx.animate_bool_with_time(
        egui::Id::unique(&card.item_id).with("enriched_art_fade"),
        false,
        0.3,
    );
    // Same seeding fix for the embedded-video crossfade below.
    ctx.animate_bool_with_time(
        egui::Id::unique(&card.item_id).with("video_fade"),
        false,
        0.3,
    );

    // POC trailer resolution (features/0006 "Session 5" — see
    // `trailer::resolve`'s doc for why this exists and its limitations):
    // resolve the item's first `RemoteTrailers` URL to a direct stream via
    // the local `yt-dlp`, off the UI thread, then load it into the shared
    // player (paused + muted, same as any other `player::load`) the moment
    // it's ready. `resolved_trailer_url` is filled in by that background
    // task; `draw_card_art` polls it to know when there's something to
    // crossfade in.
    //
    // This replaces the previous session's "preload the movie itself for
    // instant Play" behavior: one shared mpv instance can only usefully hold
    // one stream at a time, and a trailer preview is the more sensible use
    // of that single slot (owner, 2026-11-24, follow-up request). Play now
    // fetches and loads the movie's own stream URL fresh when actually
    // pressed (`app.rs`'s `UiAction::Play` handler) rather than from a
    // preload — a deliberate scope trade for this POC, noted in the feature
    // file as a possible later optimization (e.g. a second mpv instance).
    let resolved_trailer = std::sync::Arc::new(std::sync::Mutex::new(None));
    let has_trailer = !card.trailer_urls.is_empty();
    if let Some(net) = network
        && has_trailer
    {
        let trailer_urls = card.trailer_urls.clone();
        let item_id = card.item_id.clone();
        let cell = resolved_trailer.clone();
        let ctx = ctx.clone();
        let title = card.title.clone();
        tracing::info!(
            title,
            trailer_count = trailer_urls.len(),
            "trailer: card opened, resolving its trailer"
        );
        net.runtime.spawn(async move {
            let resolved = tokio::task::spawn_blocking(move || {
                crate::trailer::resolve_any_cached(&item_id, &trailer_urls)
            })
            .await
            .ok()
            .flatten();
            match &resolved {
                Some(resolved) => {
                    tracing::info!(title, url = %resolved.url, "trailer: resolved, handing to the UI thread to load");
                }
                None => {
                    tracing::info!(title, "trailer: no trailer could be resolved for this item");
                }
            }
            // Deliberately doesn't call `player::load_with_user_agent` here
            // — see `Selected::resolved_trailer`'s doc comment for why that
            // has to happen from `draw_card_art` on the UI thread instead.
            *cell
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = resolved;
            ctx.request_repaint();
        });
    }

    if let Some(net) = network {
        images.prefetch(
            ctx,
            net.runtime,
            net.client,
            ImageKey::new(&card.item_id, ImageType::Primary, DETAIL_POSTER_REQ_W),
            card.image_tag.clone(),
        );
        if let Some(logo_tag) = &card.logo_tag {
            images.prefetch(
                ctx,
                net.runtime,
                net.client,
                ImageKey::new(&card.item_id, ImageType::Logo, LOGO_REQ_W),
                Some(logo_tag.clone()),
            );
        }
        if let Some(backdrop_tag) = &card.backdrop_tag {
            // Preferred over the `Primary` poster for the big background —
            // see `MediaCard::backdrop_tag`'s doc comment (a poster's title
            // is usually baked into the art; a backdrop is normally
            // textless).
            images.prefetch(
                ctx,
                net.runtime,
                net.client,
                ImageKey::new(&card.item_id, ImageType::Backdrop, DETAIL_POSTER_REQ_W),
                Some(backdrop_tag.clone()),
            );
        }
    }
    state.selected = Some(Selected {
        item_id: card.item_id.clone(),
        title: card.title.clone(),
        overview: card.overview.clone(),
        year: card.year,
        genres: card.genres.clone(),
        official_rating: card.official_rating.clone(),
        runtime_minutes: card.runtime_minutes,
        logo_tag: card.logo_tag.clone(),
        backdrop_tag: card.backdrop_tag.clone(),
        resolved_trailer,
        has_trailer,
        origin: rect,
        open: true,
        zooming: false,
    });
}

fn draw_detail_overlay(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    state: &mut LibraryState,
    images: &ImageStore,
    action: &mut UiAction,
) {
    let mut clear_selected = false;

    if let Some(sel) = &mut state.selected {
        let target = if sel.open { 1.0 } else { 0.0 };
        let raw_t = motion::spring_with(
            ctx,
            egui::Id::unique(EXPAND_SPRING_ID),
            target,
            EXPAND_OMEGA,
            EXPAND_ZETA,
        );
        let t = raw_t.clamp(0.0, 1.0);

        // A centered, floating card — not a full-screen takeover (owner:
        // "default view to centered card, with maybe a way to grow it to
        // fullscreen in the future" — a full-bleed version was tried and
        // explicitly reverted, 2026-11-24). Keep `screen_rect` (the dimming
        // backdrop + click-outside-to-close still cover the whole window)
        // separate from `target_rect` (what the card itself grows into).
        let screen_rect = ctx.content_rect();
        let detail_w = (screen_rect.width() * 0.5).clamp(320.0, 620.0);
        let detail_h = (screen_rect.height() * 0.8).clamp(420.0, 820.0);
        let detail_center = Pos2::new(
            screen_rect.center().x,
            screen_rect.top() + screen_rect.height() * 0.46,
        );
        let target_rect = Rect::from_center_size(detail_center, Vec2::new(detail_w, detail_h));
        // The *current* grid position, not the one frozen at click time —
        // see `LibraryState::card_rects`'s doc comment.
        let live_origin = state
            .card_rects
            .get(&sel.item_id)
            .copied()
            .unwrap_or(sel.origin);
        let detail_rect = lerp_rect(live_origin, target_rect, t);

        // The zoom-to-fullscreen leg: a second, later spring that (only once
        // Play has actually been pressed) keeps growing the already-open
        // detail card the rest of the way to the full window, instead of
        // cutting straight to the fullscreen player — the live video feed
        // (painted in `draw_card_art` once ready) stays visually continuous
        // throughout (owner, 2026-11-24: "make it zoom into fullscreen when
        // you click play on that").
        let zoom_target = if sel.zooming { 1.0 } else { 0.0 };
        let zoom_t = motion::spring_with(
            ctx,
            egui::Id::unique(ZOOM_SPRING_ID),
            zoom_target,
            EXPAND_OMEGA,
            EXPAND_ZETA,
        )
        .clamp(0.0, 1.0);
        let cur_rect = lerp_rect(detail_rect, screen_rect, zoom_t);
        let radius = CORNER_RADIUS * (1.0 - zoom_t);

        let painter = ui.painter().clone();
        painter.rect_filled(
            screen_rect,
            0.0,
            Color32::from_black_alpha(scale_u8(t, 170.0)),
        );

        let catcher = ui.interact(
            screen_rect,
            egui::Id::unique("library_detail_catcher"),
            Sense::click(),
        );
        if !sel.zooming
            && catcher.clicked()
            && let Some(pos) = catcher.interact_pointer_pos()
            && !cur_rect.contains(pos)
        {
            sel.open = false;
        }

        draw_card_art(
            ui,
            ctx,
            &painter,
            cur_rect,
            radius,
            sel,
            images,
            &state.placeholders,
        );

        // Detail content only once the view is mostly expanded — mid-flight
        // it would read as squashed, illegible text — and faded back out
        // again as the zoom-to-fullscreen takes over (it's the detail card's
        // own chrome, not the fullscreen player's).
        let reveal = ((t - 0.55) / 0.45).clamp(0.0, 1.0) * (1.0 - zoom_t);
        if reveal > 0.0 {
            draw_detail_content(ui, &painter, cur_rect, sel, images, reveal);
        }

        // Hand off to the real fullscreen player screen only once the zoom
        // has visually settled, so the transition reads as one continuous
        // motion rather than a cut partway through it.
        if sel.zooming && zoom_t >= 0.999 {
            *action = UiAction::Play(sel.item_id.clone(), sel.title.clone());
            // `sel.zooming` must come back down immediately — this overlay
            // keeps running (and re-checking this exact condition) every
            // single frame the library screen is shown, and `zoom_t` stays
            // pinned at its converged value once the spring settles. Left
            // `true`, the instant the owner closed the fullscreen player and
            // the library screen rendered one more frame, this fired
            // `UiAction::Play` all over again — "the close button just
            // restarts the player" (owner, 2026-11-24). Also start the card
            // closing back down (`open = false`) so returning from
            // fullscreen playback reads as "closing", not as getting stuck
            // fully zoomed-in on a screen that no longer shows it.
            sel.zooming = false;
            sel.open = false;
        }

        if !sel.open && !sel.zooming && raw_t <= 0.002 {
            clear_selected = true;
        }
        ctx.request_repaint();
    }

    if clear_selected {
        state.selected = None;
    }
}

/// The card's art, in two layers — see `draw_detail_overlay`'s comment for
/// why: a base layer that's *always* the exact same art the grid itself
/// shows for this item (fixes "shows the wrong cover and jumps when its
/// back"), plus an optional richer backdrop/bigger-poster crossfade on top,
/// faded by `t` so it's fully gone again by the time the card has closed.
#[allow(
    clippy::too_many_arguments,
    reason = "a tight group of layout/state inputs, not independent knobs"
)]
fn draw_card_art(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    painter: &egui::Painter,
    cur_rect: Rect,
    radius: f32,
    sel: &Selected,
    images: &ImageStore,
    placeholders: &HashMap<String, TextureHandle>,
) {
    let base_texture = images
        .texture(&ImageKey::new(
            &sel.item_id,
            ImageType::Primary,
            POSTER_REQ_W,
        ))
        .or_else(|| placeholders.get(&sel.item_id).cloned());
    if let Some(texture) = &base_texture {
        shapes_widget::paint_continuous_texture_cover(
            painter,
            cur_rect,
            radius,
            texture.id(),
            texture.aspect_ratio(),
        );
    } else {
        shapes_widget::fill_continuous_rect(painter, cur_rect, radius, Color32::from_gray(30));
    }

    // Backdrop preferred (normally textless — see `MediaCard::backdrop_tag`'s
    // doc comment), else the bigger detail-only poster fetch, else nothing
    // (the base layer above already covers that case).
    let enriched_texture = sel
        .backdrop_tag
        .as_ref()
        .and_then(|_| {
            images.texture(&ImageKey::new(
                &sel.item_id,
                ImageType::Backdrop,
                DETAIL_POSTER_REQ_W,
            ))
        })
        .or_else(|| {
            images.texture(&ImageKey::new(
                &sel.item_id,
                ImageType::Primary,
                DETAIL_POSTER_REQ_W,
            ))
        });
    if let Some(texture) = &enriched_texture {
        // Faded in on its *own* timer from the moment this specific texture
        // actually finishes loading — not tied to the card's expand
        // progress `t`. Backdrop/bigger-poster art is fetched on demand
        // right as the card is clicked (`select_card`), and that fetch
        // routinely takes longer than the ~0.4s expand animation; tying
        // the fade to `t` meant that whenever it arrived *after* the card
        // had already finished opening, it just popped in at whatever
        // alpha `t` had already reached — the visible "flash" (owner,
        // 2026-11-24: "I don't like that the image flashes... smart
        // loading?"). Keyed by item id so a different item's fade state
        // never bleeds into this one.
        //
        // Target is `sel.open`, not a hardcoded `true` — the first attempt
        // at this fix used `true` unconditionally, which fixed the opening
        // flash but broke closing: once faded in, it never faded back out
        // again on close, so the enriched art stayed fully visible all the
        // way down to the small grid-card size, then vanished abruptly the
        // instant the overlay itself disappeared — the exact "wrong cover"
        // class of bug `draw_card_art`'s two-layer split was built to fix,
        // just reintroduced on the close path (owner: "It now broke the
        // image when it goes back again"). Tracking `sel.open` makes this
        // fade reverse the moment the close button/outside-click flips it,
        // independently of both `t` and the loading timer.
        let fade_id = egui::Id::unique(&sel.item_id).with("enriched_art_fade");
        let fade_t = ctx.animate_bool_with_time(fade_id, sel.open, 0.3);
        let crossfade_alpha = alpha_u8(fade_t);
        if crossfade_alpha > 0 {
            shapes_widget::paint_continuous_texture_cover_tinted(
                painter,
                cur_rect,
                radius,
                texture.id(),
                texture.aspect_ratio(),
                Color32::from_white_alpha(crossfade_alpha),
            );
        }
    }

    // The embedded trailer-preview surface: crossfaded in over the art
    // above once (a) `select_card`'s background `trailer::resolve` task has
    // filled in a resolved stream URL, (b) that's the stream currently
    // loaded in the shared player, and (c) mpv has actually decoded a real
    // frame (`player::video_ready`) — querying mpv's own `width` property
    // rather than guessing with a fixed delay. Target is `sel.open`, same
    // reasoning as the enriched-art crossfade just above: it must fade back
    // out on close, not just vanish or stay stuck on.
    //
    // Confined to a 16:9 box at the top of the card (not the full-bleed
    // `cur_rect` the art layers above use) — owner, 2026-11-24: "make the
    // area above the logo a 16:9 player". Square corners on this box (a raw
    // GL quad, not the continuous-corner mesh the textures above use) is a
    // known POC limitation — see features/0006 "Session 5".
    let video_rect = {
        let height = cur_rect.width() * 9.0 / 16.0;
        Rect::from_min_size(cur_rect.left_top(), Vec2::new(cur_rect.width(), height))
            .intersect(cur_rect)
    };
    if sel.has_trailer {
        let resolved = sel
            .resolved_trailer
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        // Keep (re-)issuing the load every frame once resolved, rather than
        // once from the background resolve task — `player::load` silently
        // no-ops until `PLAYER` exists, which only happens from *inside*
        // `player::paint`'s own GL callback just below, so a single load
        // attempt from the background task could easily lose the race
        // against the very first `paint` call. `load`'s own "already this
        // url?" check makes repeating it here cheap once it has taken.
        // See `Selected::resolved_trailer`'s doc comment.
        if let Some(resolved) = &resolved {
            crate::player::load_with_user_agent(&resolved.url, &resolved.user_agent);
        }
        let ready = resolved
            .as_ref()
            .is_some_and(|resolved| crate::player::is_loaded(&resolved.url))
            && crate::player::video_ready();
        let video_fade_id = egui::Id::unique(&sel.item_id).with("video_fade");
        let video_t = ctx.animate_bool_with_time(video_fade_id, sel.open && ready, 0.3);
        // Always call `paint` (even before anything has resolved/loaded, at
        // alpha 0) for any item that *might* get a trailer — `paint` is the
        // only place `player::ensure_player` ever runs (it needs a live GL
        // context), so waiting for `ready` first here would be the same
        // deadlock one level further out: nothing can ever become `ready`
        // until `PLAYER` exists, and `PLAYER` only comes to exist via this
        // very call.
        crate::player::paint(ui, video_rect, video_t);
    }
}

/// A small "control" glass panel — always [`glass::control_style`] (not a
/// user-facing clear/frosted setting): a real Liquid Glass control reads as
/// near-transparent, with the specular rim doing the legibility work, not a
/// frosted/blurred backing. `materialize` drives it growing in with the rest
/// of the detail reveal.
/// Draws a control's glass chip *and* does its hit-testing — one call
/// instead of a separate `ui.interact` per caller, because the glass itself
/// needs that same `Response` to react to hover/press (real Liquid Glass
/// controls visibly "wake up" under the pointer and dip slightly on press —
/// owner: "I think liquid glass reacts to touch" — this was never wired up;
/// `GlassInteraction` already existed for exactly this but was being passed
/// hardcoded zeros). Also sets the pointing-hand cursor, so a clickable
/// glass control actually looks clickable. Returns the `Response` so the
/// caller can still check `.clicked()`.
fn control_glass(
    ui: &mut egui::Ui,
    key: &'static str,
    rect: Rect,
    radius: f32,
    materialize: f32,
) -> egui::Response {
    let ctx = ui.ctx().clone();
    let id = egui::Id::unique(key);
    let response = ui
        .interact(rect, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);

    // Real hover/press feel from `step_interaction`, but driven open/closed
    // by this panel's own `materialize` (tied to the card's expand
    // progress), not `step_interaction`'s own fresh "just appeared" spring.
    let interaction = glass::GlassInteraction {
        materialize,
        ..glass::step_interaction(&ctx, id, Some(&response))
    };

    #[cfg(debug_assertions)]
    let base_style = crate::dev_glass_panel::override_style().unwrap_or_else(glass::control_style);
    #[cfg(not(debug_assertions))]
    let base_style = glass::control_style();

    let style = glass::apply_dynamic(base_style, interaction);
    glass::glass_panel(
        ui,
        key,
        rect,
        glass::GlassShape {
            half: rect.size() * 0.5,
            radius,
        },
        style,
    );
    response
}

/// `minutes` as `"1h 42m"` (or just `"42m"` under an hour).
fn format_runtime(minutes: u32) -> String {
    let h = minutes / 60;
    let m = minutes % 60;
    if h > 0 {
        format!("{h}h {m}m")
    } else {
        format!("{m}m")
    }
}

fn draw_detail_content(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    cur_rect: Rect,
    sel: &mut Selected,
    images: &ImageStore,
    reveal: f32,
) {
    let margin = (cur_rect.width() * 0.045).clamp(22.0, 48.0);

    // The content column: logo-or-title, tags, buttons, description, meta —
    // fills the card's own width minus margins (unlike a full-bleed
    // takeover, the card itself is already narrow, so there's no separate
    // "keep the text column narrower than the screen" concern here).
    let column_w = cur_rect.width() - 2.0 * margin;
    let column_left = cur_rect.left() + margin;
    let column_right = column_left + column_w;

    // Laid out bottom-up with an *actual* budget for each block — the
    // previous version left no real gap between the buttons row and the
    // meta line, so the description's own "is there room?" check
    // (`draw_description`) always failed and it silently never rendered
    // (owner, 2026-11-24: "add the synopsis (thats missing)"). The gap
    // before the meta line also has to clear the rating badge, which hangs
    // *above* the meta text's own baseline (see `draw_meta_row`) — just
    // clearing the baseline left the badge almost touching the description.
    let meta_y = cur_rect.bottom() - margin;
    let desc_bottom = meta_y - GAP_DESCRIPTION_TO_META;
    let desc_top = desc_bottom - DESCRIPTION_H;
    let buttons_y = desc_top - GAP_BUTTONS_TO_DESCRIPTION - BUTTON_H;
    let tags_y = buttons_y - GAP_TAGS_TO_BUTTONS;

    // The scrim must cover the logo/title too (owner: "it needs to start
    // below the tags/logo"), so work out where that block's *top* actually
    // lands before drawing the scrim — a real logo and the plain-text title
    // aren't the same height.
    let logo_ready = sel.logo_tag.as_ref().is_some_and(|_| {
        images
            .texture(&ImageKey::new(&sel.item_id, ImageType::Logo, LOGO_REQ_W))
            .is_some()
    });
    let title_block_h = if logo_ready {
        LOGO_MAX_H.min(cur_rect.height() * 0.12)
    } else {
        TITLE_TEXT_H
    };
    let title_top = tags_y - GAP_TITLE_TO_TAGS - title_block_h;

    draw_scrim(painter, cur_rect, CORNER_RADIUS, title_top, reveal);

    if draw_close_button(ui, painter, cur_rect, margin, reveal) {
        sel.open = false;
    }

    draw_buttons_row(ui, painter, sel, column_left, buttons_y, reveal);

    draw_tags_and_title(
        ui,
        painter,
        images,
        sel,
        cur_rect,
        column_left,
        column_right,
        column_w,
        tags_y,
        reveal,
    );

    draw_description(
        ui,
        sel,
        column_left,
        column_right,
        desc_top,
        desc_bottom,
        reveal,
    );

    draw_meta_row(painter, sel, column_left, meta_y, reveal);
}

/// How far above the logo/title block the fade starts — "it needs to start
/// below the tags/logo" (owner, 2026-11-24): the whole fade, not just a
/// glass panel's edge, needs to clear that block, with a little breathing
/// room on top.
const SCRIM_FEATHER: f32 = 130.0;

/// A single, plain 0%-to-100%-opacity gray fade — nothing else. Tried as an
/// actual blurred/refracted glass panel first (twice), but *any* glass
/// panel has a real rectangular edge where its blur begins, and a sudden
/// "sharp above, blurred below" boundary reads as a hard line no matter how
/// smoothly the color/alpha ramps on top of it — that was the "very clear
/// line" the owner kept pointing at (2026-11-24), not a banding problem.
/// Dropping the glass panel removes the one thing that could ever draw a
/// hard edge here: a single continuously-interpolated mesh fade
/// (`fill_continuous_rect_vertical_fade`) literally cannot show a seam —
/// and because that mesh's own boundary is the card's exact rounded shape
/// (not a plain rect), the fade also respects the card's rounded bottom
/// corners instead of squaring them off (owner: "make the bottom
/// cornered").
fn draw_scrim(painter: &egui::Painter, cur_rect: Rect, radius: f32, content_top: f32, reveal: f32) {
    let fade_top = (content_top - SCRIM_FEATHER).max(cur_rect.top());
    let gray = Color32::from_rgb(42, 40, 38);
    // The mesh spans the *whole* card (not just the fade band) so its own
    // corner rounding matches the card exactly, top and bottom — see
    // `fill_continuous_rect_vertical_fade`'s doc comment.
    shapes_widget::fill_continuous_rect_vertical_fade(
        painter,
        cur_rect,
        radius,
        Color32::from_rgba_unmultiplied(gray.r(), gray.g(), gray.b(), 0),
        Color32::from_rgba_unmultiplied(gray.r(), gray.g(), gray.b(), scale_u8(reveal, 255.0)),
        fade_top,
        cur_rect.bottom(),
    );
}

/// The close control, top-left — its own small glass chip, not chrome.
/// Returns whether it was clicked this frame.
fn draw_close_button(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    cur_rect: Rect,
    margin: f32,
    reveal: f32,
) -> bool {
    let close_rect = Rect::from_min_size(
        Pos2::new(cur_rect.left() + margin, cur_rect.top() + margin),
        Vec2::splat(40.0),
    );
    let response = control_glass(ui, "library_detail_close_glass", close_rect, 20.0, reveal);
    legible_glyph(
        painter,
        close_rect.center(),
        Align2::CENTER_CENTER,
        &icon::lucide::X,
        &icon::font(18.0),
        "library_detail_close_glass",
        reveal,
    );
    response.clicked()
}

/// The Play + Add buttons row, anchored at `(column_left, top_y)`.
fn draw_buttons_row(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    sel: &mut Selected,
    column_left: f32,
    top_y: f32,
    reveal: f32,
) {
    let play_rect = Rect::from_min_size(Pos2::new(column_left, top_y), Vec2::new(132.0, BUTTON_H));
    let play_response = control_glass(ui, "library_detail_play_glass", play_rect, 14.0, reveal);
    legible_glyph(
        painter,
        Pos2::new(play_rect.left() + 20.0, play_rect.center().y),
        Align2::LEFT_CENTER,
        &icon::lucide::PLAY,
        &icon::font(16.0),
        "library_detail_play_glass",
        reveal,
    );
    legible_glyph(
        painter,
        Pos2::new(play_rect.left() + 44.0, play_rect.center().y),
        Align2::LEFT_CENTER,
        &"Play",
        &FontId::proportional(16.0),
        "library_detail_play_glass",
        reveal,
    );
    if play_response.clicked() {
        // Doesn't emit `UiAction::Play` directly — that would cut straight
        // to the fullscreen player. Instead this starts the zoom spring in
        // `draw_detail_overlay`, which emits the real `Play` action itself
        // once that zoom has visually settled.
        sel.zooming = true;
    }

    let add_rect = Rect::from_min_size(
        Pos2::new(play_rect.right() + 14.0, top_y),
        Vec2::splat(44.0),
    );
    let add_response = control_glass(ui, "library_detail_add_glass", add_rect, 22.0, reveal);
    legible_glyph(
        painter,
        add_rect.center(),
        Align2::CENTER_CENTER,
        &icon::lucide::PLUS,
        &icon::font(18.0),
        "library_detail_add_glass",
        reveal,
    );
    if add_response.clicked() {
        // Not wired to a server endpoint yet (Jellyfin has no "my list" of
        // its own — this would be a favorite/playlist write) — see
        // features/0006's Resume here.
        tracing::info!(item_id = %sel.item_id, "add-to-list clicked (not yet wired)");
    }
}

/// The tags line and, above it, either the title logo (if one's loaded) or
/// the plain title text — `bottom_y` is the tags line's own baseline; the
/// logo/title sit progressively higher above it.
#[allow(
    clippy::too_many_arguments,
    reason = "a tight group of layout numbers, not independent knobs"
)]
fn draw_tags_and_title(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    images: &ImageStore,
    sel: &Selected,
    cur_rect: Rect,
    column_left: f32,
    column_right: f32,
    column_w: f32,
    bottom_y: f32,
    reveal: f32,
) {
    if !sel.genres.is_empty() {
        let tags = sel
            .genres
            .iter()
            .take(3)
            .cloned()
            .collect::<Vec<_>>()
            .join("   ·   ");
        painter.text(
            Pos2::new(column_left, bottom_y),
            Align2::LEFT_BOTTOM,
            tags,
            FontId::proportional(14.0),
            Color32::from_white_alpha(scale_u8(reveal, 255.0 * 0.8)),
        );
    }

    // Logo (if one loaded) above the tags, else the plain title text.
    let logo_texture = sel
        .logo_tag
        .as_ref()
        .and_then(|_| images.texture(&ImageKey::new(&sel.item_id, ImageType::Logo, LOGO_REQ_W)));
    let title_bottom = bottom_y - GAP_TITLE_TO_TAGS;
    if let Some(logo) = logo_texture {
        let alpha = alpha_u8(reveal);
        let logo_h = LOGO_MAX_H.min(cur_rect.height() * 0.12);
        let logo_w = logo_h * logo.aspect_ratio();
        let logo_rect = Rect::from_min_size(
            Pos2::new(column_left, title_bottom - logo_h),
            Vec2::new(logo_w.min(column_w), logo_h),
        );
        painter.image(
            logo.id(),
            logo_rect,
            Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
            Color32::from_white_alpha(alpha),
        );
    } else {
        let alpha = alpha_u8(reveal);
        let title_rect = Rect::from_min_max(
            Pos2::new(column_left, cur_rect.top()),
            Pos2::new(column_right, title_bottom),
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(title_rect), |ui| {
            ui.set_clip_rect(title_rect);
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                ui.label(
                    RichText::new(&sel.title)
                        .size(40.0)
                        .strong()
                        .color(Color32::from_white_alpha(alpha)),
                );
            });
        });
    }
}

/// The synopsis, between the buttons row and the meta line (title → tags →
/// buttons → description → meta) — skipped entirely if there isn't room.
fn draw_description(
    ui: &mut egui::Ui,
    sel: &Selected,
    column_left: f32,
    column_right: f32,
    desc_top: f32,
    desc_bottom: f32,
    reveal: f32,
) {
    if sel.overview.is_empty() || desc_top >= desc_bottom {
        return;
    }
    let desc_rect = Rect::from_min_max(
        Pos2::new(column_left, desc_top),
        Pos2::new(column_right, desc_bottom),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(desc_rect), |ui| {
        ui.set_clip_rect(desc_rect);
        ui.label(
            RichText::new(&sel.overview)
                .size(14.5)
                .color(Color32::from_white_alpha(scale_u8(reveal, 255.0 * 0.92))),
        );
    });
}

/// Year · runtime · age rating — the real data we have. Format/CC/subtitle/
/// audio-type icons from the owner's mock aren't shown: that needs per-item
/// `MediaStreams` data (`PlaybackInfo`, docs/05 §5.5), still out of scope —
/// showing icons with no real backing data would misrepresent the item.
fn draw_meta_row(
    painter: &egui::Painter,
    sel: &Selected,
    column_left: f32,
    meta_y: f32,
    reveal: f32,
) {
    let mut meta_parts = Vec::new();
    if let Some(year) = sel.year {
        meta_parts.push(year.to_string());
    }
    if let Some(minutes) = sel.runtime_minutes {
        meta_parts.push(format_runtime(minutes));
    }
    if meta_parts.is_empty() && sel.official_rating.is_empty() {
        return;
    }

    let mut x = column_left;
    if !meta_parts.is_empty() {
        let text = meta_parts.join("   ·   ");
        painter.text(
            Pos2::new(x, meta_y),
            Align2::LEFT_BOTTOM,
            &text,
            FontId::proportional(13.5),
            Color32::from_white_alpha(scale_u8(reveal, 255.0 * 0.75)),
        );
        x += painter
            .layout_no_wrap(text, FontId::proportional(13.5), Color32::WHITE)
            .size()
            .x
            + 14.0;
    }

    if sel.official_rating.is_empty() {
        return;
    }
    let badge_text = &sel.official_rating;
    let galley = painter.layout_no_wrap(
        badge_text.clone(),
        FontId::proportional(12.0),
        Color32::WHITE,
    );
    let badge_h = 22.0;
    let badge_rect = Rect::from_min_size(
        Pos2::new(x, meta_y - badge_h + 2.0), // +2: sits on the text's true
        // visual baseline, not its logical one (which ignores descenders)
        Vec2::new(galley.size().x + 18.0, badge_h),
    );
    shapes_widget::stroke_continuous_rect(
        painter,
        badge_rect,
        6.0,
        Stroke::new(
            1.0,
            Color32::from_white_alpha(scale_u8(reveal, 255.0 * 0.6)),
        ),
    );
    painter.text(
        badge_rect.center(),
        Align2::CENTER_CENTER,
        badge_text,
        FontId::proportional(12.0),
        Color32::from_white_alpha(scale_u8(reveal, 255.0 * 0.85)),
    );
}

/// `t` (any range, typically a 0..1 progress) scaled to an alpha byte out of
/// `max` (itself 0..255), clamped before the cast so it's always in-range.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to 0.0..=255.0 immediately above"
)]
fn scale_u8(t: f32, max: f32) -> u8 {
    (t.clamp(0.0, 1.0) * max).round().clamp(0.0, 255.0) as u8
}

/// `t` (0..1) to a full-range `Color32` alpha byte.
fn alpha_u8(t: f32) -> u8 {
    scale_u8(t, 255.0)
}

/// White text/icon glyphs with a soft dark halo behind them, so a control
/// stays legible over any backdrop brightness — the glass itself is
/// deliberately light/clear (`control_style`), so a plain white glyph can
/// nearly vanish over a bright region of the poster (e.g. sky). A true
/// "flip to dark over a light background" would need reading back the
/// captured backdrop pixels from the GPU, which this draw path doesn't have
/// — a halo gets the same practical legibility far more cheaply.
/// Draws `text`/an icon glyph on top of the glass panel `glass_key` (its
/// `control_glass` call's own key), picking a light-or-dark label color from
/// that panel's own sampled backdrop luminance (`glass::legible_foreground`)
/// instead of a hardcoded white — plus a halo in the *opposite* shade, whose
/// strength rises when the color choice itself is least confident. `reveal`
/// drives the usual fade-in alpha on top of that.
fn legible_glyph(
    painter: &egui::Painter,
    pos: Pos2,
    align: Align2,
    text: &impl ToString,
    font: &FontId,
    glass_key: &'static str,
    reveal: f32,
) {
    // Fixed white, not a backdrop-adaptive flip (tried, then reverted —
    // owner, from a real Apple TV reference, 2026-11-24: Apple doesn't
    // appear to change label color there; legibility reads as coming from
    // the frosted material itself being visibly present, see
    // `glass::control_style`/`glass::scrim_style`). `glass_key` is kept as
    // a parameter even though unused right now, so callers don't need to
    // change again if this gets revisited.
    let _ = glass_key;
    let text = text.to_string();
    let alpha = alpha_u8(reveal);
    let main_color = Color32::from_white_alpha(alpha);
    let shadow_color = Color32::from_black_alpha(scale_u8(reveal * 0.55, 255.0));
    for offset in [
        Vec2::new(0.0, 1.2),
        Vec2::new(1.0, 0.0),
        Vec2::new(-1.0, 0.0),
        Vec2::new(0.0, -1.0),
    ] {
        painter.text(pos + offset, align, &text, font.clone(), shadow_color);
    }
    painter.text(pos, align, &text, font.clone(), main_color);
}

fn lerp_rect(a: Rect, b: Rect, t: f32) -> Rect {
    let center = Pos2::new(
        motion::lerp(a.center().x, b.center().x, t),
        motion::lerp(a.center().y, b.center().y, t),
    );
    let size = Vec2::new(
        motion::lerp(a.width(), b.width(), t),
        motion::lerp(a.height(), b.height(), t),
    );
    Rect::from_center_size(center, size)
}

/// The real texture if its art has loaded, else a cached deterministic
/// placeholder — the grid and the detail overlay never show "nothing".
fn texture_for(
    ctx: &egui::Context,
    images: &ImageStore,
    placeholders: &mut HashMap<String, TextureHandle>,
    card: &MediaCard,
) -> TextureHandle {
    let key = ImageKey::new(&card.item_id, ImageType::Primary, POSTER_REQ_W);
    if let Some(texture) = images.texture(&key) {
        return texture;
    }
    if let Some(texture) = placeholders.get(&card.item_id) {
        return texture.clone();
    }
    let hue = dev_art::hue_from_key(&card.item_id);
    // A smooth gradient has no detail to lose, so it is generated tiny and
    // stretched by the GPU: 864 pixels per card instead of 86,400. At full
    // size, filling a fresh grid cost ~3ms of UI-thread time optimized and
    // 45-75ms in a debug build (features/0006 "Round 10").
    let image = dev_art::gradient_poster(24, 36, hue);
    let texture = ctx.load_texture(
        format!("library:placeholder:{}", card.item_id),
        image,
        egui::TextureOptions::LINEAR,
    );
    placeholders.insert(card.item_id.clone(), texture.clone());
    texture
}

/// A handful of sample items so the expand interaction can be built and
/// tested without a live server/library — swapped out the moment real
/// `latest` items are available (see `screen`).
fn demo_items() -> Vec<MediaCard> {
    let raw: &[(&str, &str, &str, &str)] = &[
        (
            "demo-friends",
            "Friends",
            "1994 · 10 Seasons",
            "Six young adults navigate careers, breakups, and each other's \
             apartments in 1990s Manhattan.",
        ),
        (
            "demo-night-city",
            "Night City",
            "2026",
            "A fixer and a rogue AI try to survive one very bad week.",
        ),
        (
            "demo-drift",
            "Drift",
            "2025 · 2 Seasons",
            "A disgraced racer gets one last shot at redemption.",
        ),
        (
            "demo-glasswing",
            "Glasswing",
            "2026",
            "A heist crew targets the one vault nobody's ever opened.",
        ),
        (
            "demo-harbor",
            "The Harbor",
            "2023 · 3 Seasons",
            "A small fishing town keeps finding things it can't explain.",
        ),
        (
            "demo-afterglow",
            "Afterglow",
            "2024",
            "Two strangers get exactly one more day together.",
        ),
    ];
    raw.iter()
        .map(|(id, title, subtitle, overview)| MediaCard {
            item_id: (*id).to_owned(),
            title: (*title).to_owned(),
            subtitle: (*subtitle).to_owned(),
            image_tag: None,
            shape: Shape::Poster,
            progress: 0.0,
            overview: (*overview).to_owned(),
            year: Some(2026),
            genres: vec!["Drama".to_owned(), "Thriller".to_owned()],
            official_rating: "TV-14".to_owned(),
            runtime_minutes: Some(45),
            logo_tag: None,
            backdrop_tag: None,
            trailer_urls: Vec::new(),
        })
        .collect()
}
