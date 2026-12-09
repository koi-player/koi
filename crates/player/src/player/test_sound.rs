//! A test sound, for hearing what Settings → Audio's choices do without
//! starting a video: a short beat made by ffmpeg (a kick for the bass, a
//! chord for the middle, a hi-hat for the treble), looped, through the
//! same output, channels and filters as the player.
//!
//! It is its own mpv, with no picture, on a thread of its own: the
//! player's mpv may have a video loaded (paused under Settings), and the
//! test must not touch it. It plays only while the page keeps asking
//! ([`keep`] each frame); a page closed, or Koi minimised, stops it by
//! itself within a second or two. Its thread also lists the sound outputs
//! while the player has yet to start, which it does with the first video.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, mpsc};
use std::time::{Duration, Instant};

use libmpv2::Mpv;

use super::AudioSetup;
use super::control::audio::Sound;

/// The beat, made by ffmpeg's `aevalsrc` as it plays: a kick on every
/// half second (50 Hz, falling from 290 Hz), an A major chord with its
/// overtones swelling slowly, and a hi-hat of white noise between kicks.
/// Its peaks are about 5 dB under full scale.
const BEAT: &str = "av://lavfi:aevalsrc='\
0.45*sin(2*PI*(50*mod(t,0.5)+8*(1-exp(-30*mod(t,0.5)))))*exp(-7*mod(t,0.5))\
+0.05*(0.7+0.3*sin(2*PI*0.25*t))*(sin(2*PI*220*t)+0.5*sin(4*PI*220*t)+0.3*sin(6*PI*220*t)\
+sin(2*PI*277.18*t)+0.5*sin(4*PI*277.18*t)\
+sin(2*PI*329.63*t)+0.5*sin(4*PI*329.63*t)+0.3*sin(6*PI*329.63*t))\
+0.1*(2*random(0)-1)*exp(-60*mod(t+0.25,0.5))':c=stereo:s=48000";

/// How long after the page last asked the sound stops.
const FORGOTTEN: Duration = Duration::from_millis(1500);
/// How often the thread looks whether it has been forgotten.
const LOOK: Duration = Duration::from_millis(250);

/// What the page asks of the thread.
enum Ask {
    /// Play, or go on playing, with this setup through this output (mpv's
    /// name; `"auto"` for the system's default).
    Keep {
        setup: AudioSetup,
        device: String,
    },
    Stop,
    /// Read the outputs there are into [`LISTED`].
    List,
}

/// The outputs read by [`list_outputs`].
static LISTED: Mutex<Vec<super::AudioDevice>> = Mutex::new(Vec::new());

/// The thread's channel, started the first time the sound is asked for;
/// `None` if the thread couldn't start.
static ASK: OnceLock<Option<mpsc::Sender<Ask>>> = OnceLock::new();
/// Whether the sound is playing now.
static PLAYING: AtomicBool = AtomicBool::new(false);

/// Plays the test sound, or keeps it playing, with `setup` through
/// `device` (empty: the system's default). Called on each frame the
/// sound is wanted; it stops a moment after the calls stop.
pub fn keep(setup: AudioSetup, device: &str) {
    let device = if device.is_empty() { "auto" } else { device };
    send(Ask::Keep {
        setup,
        device: device.to_owned(),
    });
}

/// Stops the test sound now. Sent even when nothing plays yet: a Play
/// still on its way would otherwise start it after this.
pub fn stop() {
    send(Ask::Stop);
}

/// Reads the sound outputs into [`listed`], for when the player hasn't
/// started yet (it does with the first video) and can't be asked.
pub(super) fn list_outputs() {
    send(Ask::List);
}

/// The outputs as [`list_outputs`] last read them; empty before.
pub(super) fn listed() -> Vec<super::AudioDevice> {
    LISTED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

/// Whether the test sound is playing.
pub fn playing() -> bool {
    PLAYING.load(Ordering::Relaxed)
}

fn send(ask: Ask) {
    let sender = ASK.get_or_init(|| {
        let (tx, rx) = mpsc::channel();
        match std::thread::Builder::new()
            .name("test-sound".to_owned())
            .spawn(move || run(&rx))
        {
            Ok(_) => Some(tx),
            Err(error) => {
                tracing::warn!(%error, "test sound: no thread for it");
                None
            }
        }
    });
    if let Some(sender) = sender {
        let _ = sender.send(ask);
    }
}

/// A playing test sound: its mpv, and what that is set to.
struct Playing {
    mpv: Mpv,
    sound: Sound,
}

/// The thread: waits for the page's next ask, a little at a time, and
/// stops the sound once the asks stop.
fn run(rx: &mpsc::Receiver<Ask>) {
    let mut playing: Option<Playing> = None;
    // An mpv kept only to list the outputs, while nothing plays.
    let mut lister: Option<Mpv> = None;
    // The sound couldn't start: not tried again until it is asked for
    // anew (a Stop, or the asks stopping), so a broken mpv isn't made
    // again on every frame.
    let mut failed = false;
    let mut asked = Instant::now();
    loop {
        match rx.recv_timeout(LOOK) {
            Ok(Ask::Keep { setup, device }) => {
                asked = Instant::now();
                if let Some(now) = playing.as_mut() {
                    set(now, setup, device);
                } else if !failed {
                    playing = start(setup, device);
                    failed = playing.is_none();
                    // The playing mpv lists the outputs from now on; once the
                    // player starts, it does, so the idle one isn't kept.
                    lister = None;
                }
            }
            Ok(Ask::Stop) => {
                playing = None;
                failed = false;
            }
            Ok(Ask::List) => {
                let mpv = match (&playing, &mut lister) {
                    (Some(now), _) => Some(&now.mpv),
                    (None, kept) => {
                        if kept.is_none() {
                            *kept = idle();
                        }
                        kept.as_ref()
                    }
                };
                if let Some(mpv) = mpv {
                    *LISTED
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) =
                        super::control::audio::devices(mpv);
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if asked.elapsed() > FORGOTTEN {
                    playing = None;
                    failed = false;
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        }
        PLAYING.store(playing.is_some(), Ordering::Relaxed);
    }
}

/// An mpv that plays nothing, for asking it the outputs.
fn idle() -> Option<Mpv> {
    Mpv::with_initializer(|init| {
        init.set_option("vo", "null")?;
        init.set_option("vid", "no")?;
        Ok(())
    })
    .inspect_err(|error| tracing::warn!(%error, "test sound: no mpv to list the outputs"))
    .ok()
}

/// A new mpv, set up before the beat is loaded so its first sound is
/// already through the right output and filters.
fn start(setup: AudioSetup, device: String) -> Option<Playing> {
    let made = Mpv::with_initializer(|init| {
        // Sound only: no window, no picture.
        init.set_option("vo", "null")?;
        init.set_option("vid", "no")?;
        init.set_option("loop-file", "inf")?;
        Ok(())
    });
    let mpv = match made {
        Ok(mpv) => mpv,
        Err(error) => {
            tracing::warn!(%error, "test sound: mpv didn't start");
            return None;
        }
    };
    let mut now = Playing {
        mpv,
        sound: Sound::default(),
    };
    set(&mut now, setup, device);
    if let Err(error) = now.mpv.command("loadfile", &[BEAT, "replace"]) {
        tracing::warn!(%error, "test sound: the beat didn't load");
        return None;
    }
    Some(now)
}

fn set(now: &mut Playing, setup: AudioSetup, device: String) {
    if let Err(error) = now.sound.set_device(&now.mpv, device) {
        tracing::debug!(%error, "test sound: output not set");
    }
    if let Err(error) = now.sound.set_setup(&now.mpv, setup) {
        tracing::debug!(%error, "test sound: sound not set");
    }
}
