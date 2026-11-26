//! `JELLYRS_ART`: the art-loading dev settings for one run, for a scenario
//! or a screenshot — a comma list of `hold`, `noblur` and `slow=<seconds>`
//! (`JELLYRS_ART=hold`, `JELLYRS_ART=slow=2`). It wins over what the dev
//! menu (F1, `dev_menu`) remembers. Debug builds only.

#![cfg(debug_assertions)]

use crate::images::DevArt;

/// The longest fetch delay offered, in seconds.
pub(crate) const MOST_DELAY: f32 = 5.0;

/// What `JELLYRS_ART` asks for, if it is set.
pub(crate) fn from_env() -> Option<DevArt> {
    let words = std::env::var("JELLYRS_ART").ok()?;
    let dev = parse(&words);
    tracing::info!(?dev, "art loading set by JELLYRS_ART");
    Some(dev)
}

fn parse(words: &str) -> DevArt {
    let mut dev = DevArt::default();
    for word in words.split(',').map(str::trim) {
        match word.split_once('=') {
            Some(("slow", seconds)) => {
                dev.delay = seconds.parse::<f32>().unwrap_or(0.0).clamp(0.0, MOST_DELAY);
            }
            _ if word == "hold" => dev.hold = true,
            _ if word == "noblur" => dev.no_placeholders = true,
            _ => {}
        }
    }
    dev
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_variable_reads_as_a_list() {
        let dev = parse("hold, slow=1.5");
        assert!(dev.hold && !dev.no_placeholders);
        assert!((dev.delay - 1.5).abs() < f32::EPSILON);
        assert!(parse("noblur").no_placeholders);
        assert!((parse("slow=99").delay - MOST_DELAY).abs() < f32::EPSILON);
        assert_eq!(parse("nonsense"), DevArt::default());
    }
}
