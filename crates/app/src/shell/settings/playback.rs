//! Settings → Playback: skipping, Autoplay (the next episode, its
//! countdown, the credits view), what shows while you watch, and the
//! quality to stream at.

use eframe::egui;

use super::rows::{select, skip_row, toggle};
use super::{AUTOPLAY, COUNTDOWN, CREDITS_VIEW, ENDS_AT, QUALITY, RATING, group, separator};
use crate::config::Prefs;
use crate::quality::{Quality, Resolution, Tier};
use crate::ui::components::Stepper;
use crate::widgets::icon::lucide;

pub(super) fn show(ui: &mut egui::Ui, prefs: &mut Prefs) {
    group(ui, None, |ui| {
        let _ = skip_row(ui, &mut prefs.skip);
    });
    autoplay(ui, prefs);
    group(ui, Some("While you watch"), |ui| {
        let _ = toggle(
            ui,
            ENDS_AT,
            "Show when the video ends",
            lucide::CLOCK,
            &mut prefs.show_ends_at,
        );
        separator(ui);
        let _ = toggle(
            ui,
            RATING,
            "Show IMDb and Rotten Tomatoes",
            lucide::STAR,
            &mut prefs.show_rating,
        );
    });
    quality(ui, prefs);
}

/// What happens when an episode ends: the next one after a countdown, and
/// what to watch next over the credits. A group of Playback's own.
fn autoplay(ui: &mut egui::Ui, prefs: &mut Prefs) {
    group(ui, Some("Autoplay"), |ui| {
        let _ = toggle(
            ui,
            AUTOPLAY,
            "Play the next episode",
            lucide::SKIP_FORWARD,
            &mut prefs.autoplay_next,
        );
        separator(ui);
        crate::ui::state::enabled(ui, prefs.autoplay_next, |ui| {
            let _ = super::row(COUNTDOWN)
                .subtitle("Wait before it starts")
                .icon(lucide::TIMER)
                .show_with(ui, |ui| {
                    ui.add(
                        Stepper::new(
                            &mut prefs.autoplay_seconds,
                            0..=crate::config::AUTOPLAY_MAX,
                            crate::config::AUTOPLAY_STEP,
                            COUNTDOWN,
                        )
                        .suffix(" s"),
                    );
                });
        });
        separator(ui);
        let _ = toggle(
            ui,
            CREDITS_VIEW,
            "Suggest what to watch next",
            lucide::PICTURE_IN_PICTURE_2,
            &mut prefs.credits_view,
        );
    });
}

/// The qualities Settings offers, in the player's quality panel's order:
/// Original, Auto, then each resolution at each tier (480p has one).
fn qualities() -> Vec<Quality> {
    let mut all = vec![Quality::Original, Quality::Auto];
    for resolution in Resolution::ALL {
        if resolution == Resolution::P480 {
            all.push(Quality::Fixed(resolution, Tier::Medium));
            continue;
        }
        for tier in Tier::ALL.into_iter().rev() {
            all.push(Quality::Fixed(resolution, tier));
        }
    }
    all
}

fn quality_name(quality: Quality) -> String {
    match quality {
        Quality::Original => "Original".to_owned(),
        Quality::Auto => "Auto".to_owned(),
        Quality::Fixed(resolution, tier) => crate::quality::Target { resolution, tier }.name(),
    }
}

fn quality(ui: &mut egui::Ui, prefs: &mut Prefs) {
    group(ui, None, |ui| {
        let all = qualities();
        let names: Vec<String> = all.iter().copied().map(quality_name).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        // 480p is one choice whatever its tier says (the player's panel
        // may have kept any of them).
        let same = |q: &Quality| match (q, prefs.quality) {
            (Quality::Fixed(Resolution::P480, _), Quality::Fixed(Resolution::P480, _)) => true,
            (q, now) => *q == now,
        };
        let mut at = all.iter().position(same).unwrap_or(0);
        if select(
            ui,
            QUALITY,
            "Picture quality to stream at",
            lucide::GAUGE,
            &names,
            &mut at,
        ) {
            prefs.quality = all.get(at).copied().unwrap_or_default();
        }
    });
}
