//! Settings → Audio's side of [`Prefs`]: the choices it offers, the
//! equalizer's shapes, and how the choices become what the player is
//! given.

use super::{EQ_BANDS, Equalizer, Prefs, Speakers};

/// How far the volume can go, in percent: Settings → Audio's choices.
pub(crate) const MAX_VOLUMES: [u32; 3] = [100, 150, 200];
/// How far the sound can be moved from the picture, either way, in
/// milliseconds: Bluetooth headphones lag by up to about half a second.
pub(crate) const AUDIO_DELAY_MAX: i32 = 1000;
/// One press of the audio delay's stepper, in milliseconds.
pub(crate) const AUDIO_DELAY_STEP: i32 = 25;

/// `name` as a `&'static str`, so [`Prefs`] can hold a sound output's name
/// and stay `Copy`. Each distinct name is kept once for the life of the
/// process: a computer has a handful of outputs, so this stays a few
/// strings. Per thread, so no lock; equal names compare equal across
/// threads anyway.
pub(crate) fn output_name(name: &str) -> &'static str {
    thread_local! {
        #[allow(
            clippy::missing_const_for_thread_local,
            reason = "already `const { … }`; clippy 1.100 flags it on some machines"
        )]
        static KEPT: std::cell::RefCell<Vec<&'static str>> =
            const { std::cell::RefCell::new(Vec::new()) };
    }
    if name.is_empty() {
        return "";
    }
    KEPT.with_borrow_mut(|kept| {
        if let Some(found) = kept.iter().find(|k| **k == name) {
            found
        } else {
            let leaked: &'static str = Box::leak(name.to_owned().into_boxed_str());
            kept.push(leaked);
            leaked
        }
    })
}

impl Prefs {
    /// How the player sends the sound.
    pub(crate) fn audio_setup(&self) -> crate::player::AudioSetup {
        use crate::player::Channels;
        crate::player::AudioSetup {
            channels: match self.speakers {
                Speakers::Auto => Channels::Auto,
                Speakers::Stereo => Channels::Stereo,
                Speakers::Surround51 => Channels::Surround51,
                Speakers::Surround71 => Channels::Surround71,
            },
            even_loudness: self.even_loudness,
            night_mode: self.night_mode,
            clearer_voices: self.clearer_voices,
            passthrough: self.passthrough,
            delay_ms: self.audio_delay_ms.clamp(-AUDIO_DELAY_MAX, AUDIO_DELAY_MAX),
            bands: self.gains(),
        }
    }

    /// The equalizer's bands as they sound now: a shape's own, or the
    /// custom ones.
    pub(crate) fn gains(&self) -> [i8; EQ_BANDS] {
        preset(self.equalizer).unwrap_or(self.bands.map(band))
    }
}

/// A shape's bands, low to high (60 Hz to 12 kHz), in dB; `None` for
/// Custom, whose bands are the person's. Gentle on purpose: a lift of more
/// than about 6 dB costs as much loudness again in headroom.
fn preset(shape: Equalizer) -> Option<[i8; EQ_BANDS]> {
    Some(match shape {
        Equalizer::Off => [0, 0, 0, 0, 0, 0],
        Equalizer::MoreBass => [6, 4, 0, 0, 0, 0],
        Equalizer::LessBass => [-6, -3, 0, 0, 0, 0],
        Equalizer::Brighter => [0, 0, 0, 1, 4, 5],
        Equalizer::Vocal => [-2, -1, 3, 4, 1, -1],
        // Cuts what they can't play, which only muddies the rest.
        Equalizer::SmallSpeakers => [-5, 2, 3, 2, 1, 0],
        Equalizer::Custom => return None,
    })
}

/// A band's gain kept within what the equalizer takes, so a value edited
/// by hand can't be out of range.
pub(crate) fn band(gain: i8) -> i8 {
    gain.clamp(-crate::player::EQ_MOST, crate::player::EQ_MOST)
}

/// The choice of [`MAX_VOLUMES`] nearest `kept`, so a value edited by hand
/// still means one of them.
pub(crate) fn max_volume(kept: u32) -> u32 {
    MAX_VOLUMES
        .into_iter()
        .min_by_key(|choice| choice.abs_diff(kept))
        .unwrap_or(100)
}
