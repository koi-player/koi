//! What the player does to the sound before the system gets it: which
//! output, how many channels, how late, whether Dolby and DTS pass through
//! untouched, how loud the voices are in a mix down to stereo, and mpv's
//! audio filters (`af`) for even loudness, the equalizer, night mode and a
//! volume boost past 100%.
//!
//! The boost is a filter, not mpv's own `volume` above 100: mpv applies its
//! volume after every filter, so a limiter could not catch what a boost
//! pushes past full scale, and loud scenes would clip. mpv's `volume` stays
//! at 100 at most; above it, a `volume` filter adds the rest and
//! `alimiter` holds the peaks under full scale.
//!
//! Only what changed is set. Setting `af` builds the whole chain again, an
//! audible gap; a slider dragged sends dozens of changes, so the boost's
//! and the equalizer's gains change in place (`af-command`) when the chain
//! keeps its shape.

use libmpv2::Mpv;

use crate::player::{AudioDevice, AudioSetup, Channels, EQ_BANDS, EQ_FREQUENCIES};

/// The boost filter's label, for `af-command`.
const BOOST: &str = "koi-boost";
/// The label of the volume filter before the equalizer, which lowers the
/// sound by its largest lift so the lift can't clip.
const EQ_PRE: &str = "koi-eq-pre";

/// What the sound is set to now, on the thread that owns an mpv.
#[derive(Default)]
pub(crate) struct Sound {
    /// What mpv was last set to; `None` before the first time.
    setup: Option<AudioSetup>,
    /// The boost's gain, if the volume is above 100.
    boost: Option<f64>,
    /// The output asked for last, by mpv's name; `None` before any.
    device: Option<String>,
    /// mpv turned the last filter chain down: the next change sets `af`
    /// whole, not in place.
    rebuild: bool,
}

impl Sound {
    /// Plays through the output mpv calls `name` (`"auto"`: the system's
    /// default), reopened at once so it is heard there now. The same one
    /// again does nothing: the app sends it with every video, and reopening
    /// the output is an audible gap.
    pub(crate) fn set_device(&mut self, mpv: &Mpv, name: String) -> libmpv2::Result<()> {
        if self.device.as_deref() == Some(name.as_str()) {
            return Ok(());
        }
        mpv.set_property("audio-device", name.as_str())?;
        self.device = Some(name);
        if let Err(error) = mpv.command("ao-reload", &[]) {
            tracing::debug!(%error, "player: no audio output to reopen");
        }
        Ok(())
    }

    /// Channels, delay, passthrough, mix levels and filters for `setup`,
    /// keeping the boost there is.
    pub(crate) fn set_setup(&mut self, mpv: &Mpv, setup: AudioSetup) -> libmpv2::Result<()> {
        let before = self.setup.replace(setup);
        let first = before.is_none();
        let before = before.unwrap_or_default();
        // Each on its own: one an mpv build turns down must not keep the
        // others, the equalizer among them, from being set.
        if first || setup.channels != before.channels {
            // When surround is mixed down to stereo, scaled so the sum
            // can't clip: the voices of the centre channel come through at
            // a level that matches left and right, as Jellyfin's own
            // desktop player does.
            set(mpv, "audio-normalize-downmix", true);
            set(mpv, "audio-channels", channels(setup.channels));
        }
        if first || setup.clearer_voices != before.clearer_voices {
            set(mpv, "audio-swresample-o", mix_levels(setup.clearer_voices));
        }
        if first || setup.passthrough != before.passthrough {
            set(mpv, "audio-spdif", passthrough(setup.passthrough));
        }
        if first || setup.delay_ms != before.delay_ms {
            set(mpv, "audio-delay", f64::from(setup.delay_ms) / 1000.0);
        }
        let reopen = !first
            && (setup.channels != before.channels
                || setup.passthrough != before.passthrough
                || setup.clearer_voices != before.clearer_voices);
        if reopen {
            // The output is opened again with the new channels; with
            // nothing loaded there is none to open, and mpv says so.
            if let Err(error) = mpv.command("ao-reload", &[]) {
                tracing::debug!(%error, "player: no audio output to reopen");
            }
        }
        let done = if first || self.rebuild || shape(before) != shape(setup) {
            mpv.set_property("af", filters(setup, self.boost))
        } else if setup.bands != before.bands {
            set_bands(mpv, setup.bands).or_else(|error| {
                tracing::debug!(%error, "player: equalizer changed by rebuilding the filters");
                mpv.set_property("af", filters(setup, self.boost))
            })
        } else {
            Ok(())
        };
        // A chain mpv turned down isn't there to change in place: the next
        // change builds it whole again.
        self.rebuild = done.is_err();
        done
    }

    /// `volume` 0 to [`crate::player::MAX_VOLUME`]: mpv's volume up to 100,
    /// the boost filter above it.
    pub(crate) fn set_volume(&mut self, mpv: &Mpv, volume: f64) -> libmpv2::Result<()> {
        mpv.set_property("volume", volume.min(100.0))?;
        let boost = boost_gain(volume);
        let before = std::mem::replace(&mut self.boost, boost);
        let setup = self.setup.unwrap_or_default();
        let done = match (before, boost) {
            (None, None) => return Ok(()),
            (Some(_), Some(gain)) => {
                let gain = format!("{gain:.4}");
                // Only the `volume` filter of the boost's graph takes it.
                mpv.command("af-command", &[BOOST, "volume", &gain, "volume"])
                    .or_else(|error| {
                        tracing::debug!(%error, "player: boost changed by rebuilding the filters");
                        mpv.set_property("af", filters(setup, boost))
                    })
            }
            _ => mpv.set_property("af", filters(setup, boost)),
        };
        self.rebuild = done.is_err();
        done
    }
}

/// Sets one property, saying so in the log if mpv turns it down.
fn set<T: libmpv2::SetData>(mpv: &Mpv, name: &str, value: T) {
    if let Err(error) = mpv.set_property(name, value) {
        tracing::warn!(%error, name, "player: sound setting not taken");
    }
}

/// The outputs mpv can play through, without its own "auto" entry (Koi
/// offers the system's default itself). Read entry by entry: each is a
/// name and a description.
pub(crate) fn devices(mpv: &Mpv) -> Vec<AudioDevice> {
    let count = mpv
        .get_property::<i64>("audio-device-list/count")
        .unwrap_or(0);
    (0..count)
        .filter_map(|at| {
            let name = mpv
                .get_property::<String>(&format!("audio-device-list/{at}/name"))
                .ok()?;
            let description = mpv
                .get_property::<String>(&format!("audio-device-list/{at}/description"))
                .unwrap_or_else(|_| name.clone());
            (name != "auto").then_some(AudioDevice { name, description })
        })
        .collect()
}

/// Which filters the chain has: a change here builds it again, any other
/// change is made in place.
fn shape(setup: AudioSetup) -> (bool, bool, bool) {
    (
        setup.even_loudness,
        setup.night_mode,
        equalizer_on(setup.bands),
    )
}

/// Whether the equalizer does anything: all bands flat, it is left out.
fn equalizer_on(bands: [i8; EQ_BANDS]) -> bool {
    bands.iter().any(|gain| *gain != 0)
}

/// The equalizer's bands' new gains, and the level before them, in place.
fn set_bands(mpv: &Mpv, bands: [i8; EQ_BANDS]) -> libmpv2::Result<()> {
    let pre = format!("{:.4}", headroom(bands));
    mpv.command("af-command", &[EQ_PRE, "volume", &pre, "volume"])?;
    for (at, gain) in bands.iter().enumerate() {
        let label = format!("koi-eq{at}");
        mpv.command("af-command", &[&label, "g", &gain.to_string(), "equalizer"])?;
    }
    Ok(())
}

/// The factor that takes the sound down by the equalizer's largest lift,
/// so a lifted band can't push a loud scene past full scale.
fn headroom(bands: [i8; EQ_BANDS]) -> f64 {
    let lift = bands.iter().copied().max().unwrap_or(0).max(0);
    10_f64.powf(-f64::from(lift) / 20.0)
}

/// The resampler's mix levels (`audio-swresample-o`) for a mix down to
/// stereo. Clearer voices puts the centre channel, where films keep the
/// dialogue, twice as loud as usual (+6 dB) and the surrounds a little
/// quieter; normalising the mix keeps the sum from clipping. Without it,
/// the resampler's own levels.
fn mix_levels(clearer_voices: bool) -> &'static str {
    if clearer_voices {
        "clev=1.414,slev=0.5"
    } else {
        ""
    }
}

/// mpv's `audio-spdif`: the formats sent as they are, for a receiver.
fn passthrough(on: bool) -> &'static str {
    if on { "ac3,eac3,dts,dts-hd,truehd" } else { "" }
}

/// mpv's `audio-channels` for `channels`.
fn channels(channels: Channels) -> &'static str {
    match channels {
        // Stereo unless the device takes more: mpv's own default.
        Channels::Auto => "auto-safe",
        Channels::Stereo => "stereo",
        Channels::Surround51 => "5.1",
        Channels::Surround71 => "7.1",
    }
}

/// The boost's gain for `volume`, if it is above 100. Cubed, as mpv's own
/// volume is, so the slider keeps the same feel past 100: 150 is 3.4 times
/// (+10.6 dB), 200 is 8 times (+18 dB).
fn boost_gain(volume: f64) -> Option<f64> {
    (volume > 100.0).then(|| (volume / 100.0).powi(3))
}

/// mpv's `af` for `setup` and a boost of `gain`. Empty for none, which is
/// what nearly everyone has: the sound then passes no filter at all.
fn filters(setup: AudioSetup, boost: Option<f64>) -> String {
    let mut chain = Vec::new();
    if setup.even_loudness {
        // A slow normaliser: its 15-second window evens out a quiet film
        // and a loud one without pumping within a scene, and raises a
        // quiet one by four times at most.
        chain.push("@koi-loudness:lavfi=[dynaudnorm=f=500:g=31:p=0.9:m=4]".to_owned());
    }
    if equalizer_on(setup.bands) {
        chain.push(format!(
            "@{EQ_PRE}:lavfi=[volume=volume={:.4}]",
            headroom(setup.bands)
        ));
        // A filter of its own per band, so a band's gain changes alone.
        // Each about an octave and a half wide, so neighbours meet.
        for (at, (gain, frequency)) in setup.bands.iter().zip(EQ_FREQUENCIES).enumerate() {
            chain.push(format!(
                "@koi-eq{at}:lavfi=[equalizer=f={frequency}:t=o:w=1.5:g={gain}]"
            ));
        }
    }
    if setup.night_mode {
        // A compressor: above -24 dB (0.063) it rises a quarter as fast,
        // then everything is lifted twice (+6 dB), so quiet lines come up
        // and explosions come down.
        chain.push(
            "@koi-night:lavfi=[acompressor=threshold=0.063:ratio=4:attack=15:release=250:makeup=2]"
                .to_owned(),
        );
    }
    if let Some(gain) = boost {
        // `level=0`: the limiter only holds peaks, it doesn't level the
        // rest (its default), which would undo the boost.
        chain.push(format!(
            "@{BOOST}:lavfi=[volume=volume={gain:.4},alimiter=limit=0.944:level=0]"
        ));
    }
    chain.join(",")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_filter_unless_one_is_asked_for() {
        assert_eq!(filters(AudioSetup::default(), None), "");
        assert_eq!(boost_gain(100.0), None);
    }

    #[test]
    fn the_boost_is_last_with_a_limiter_and_keeps_mpvs_cubic_volume() {
        let setup = AudioSetup {
            night_mode: true,
            ..AudioSetup::default()
        };
        let chain = filters(setup, boost_gain(200.0));
        assert!(chain.starts_with("@koi-night:"));
        assert!(
            chain.ends_with("@koi-boost:lavfi=[volume=volume=8.0000,alimiter=limit=0.944:level=0]")
        );
    }

    /// Each band is a filter of its own, after a level that takes the
    /// sound down by the largest lift (6 dB: half).
    #[test]
    fn the_equalizer_leaves_room_for_its_largest_lift() {
        let setup = AudioSetup {
            bands: [6, 4, 0, 0, -3, 0],
            ..AudioSetup::default()
        };
        let chain = filters(setup, None);
        assert!(chain.starts_with("@koi-eq-pre:lavfi=[volume=volume=0.5012],"));
        assert!(chain.contains("@koi-eq0:lavfi=[equalizer=f=60:t=o:w=1.5:g=6]"));
        assert!(chain.contains("@koi-eq4:lavfi=[equalizer=f=4000:t=o:w=1.5:g=-3]"));
        assert!((headroom([-6; EQ_BANDS]) - 1.0).abs() < f64::EPSILON);
    }
}
