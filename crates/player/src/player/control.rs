//! Talking to mpv without making the UI wait for it.
//!
//! mpv's client API calls (`loadfile`, `stop`, setting or reading a
//! property) are synchronous: each waits for mpv's core to get round to it.
//! And the core is not always free to. When mpv has handed the render API a
//! video frame, its video thread waits for that frame to be rendered — by
//! the UI thread, in this app — and gives up only after 200ms. A client API
//! call made *from* the UI thread at such a moment waits on the core, which
//! waits on the video thread, which waits on the caller.
//!
//! That is what the 210-235ms freezes on closing the player or reopening a
//! card were: `loadfile` and a `width` property
//! read, issued from the UI thread right after a `stop`. Made from a thread
//! of their own, the same calls have not been seen to take 50ms.
//!
//! So the UI thread never calls into mpv's client API. It keeps its own
//! record of what it has asked for (in `PlayerState`), and:
//!
//! - **commands** go down a channel to a thread that makes the blocking
//!   calls, in order ([`run_commands`]);
//! - **"is there a picture yet?"** comes back from a second thread that
//!   listens to mpv's events ([`run_events`]) and publishes which load has
//!   reached its first frame.
//!
//! Loads are numbered ("generations") so the two sides can't confuse one
//! item's state for another's: every load or stop the UI asks for gets the
//! next number, a queued command belonging to an older number is skipped
//! rather than applied to the wrong stream, and a picture only counts as
//! ready when mpv announces the first frame of the *current* number.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use eframe::egui;
use libmpv2::Mpv;
use libmpv2::events::{Event, PropertyData};

pub(super) mod audio;
mod stats;

pub use stats::Stats;

/// A call into mpv that took longer than this gets a line in the log —
/// harmless now that it happens off the UI thread, but it is how long the
/// user waited for that action to take effect.
const SLOW_COMMAND: Duration = Duration::from_millis(50);

pub(super) enum Command {
    /// Load `url`, leaving it paused and muted.
    Load {
        generation: u64,
        url: String,
        pick: super::PlayOptions,
    },
    /// Start the loaded item playing, muted or not.
    Play {
        generation: u64,
        mute: bool,
    },
    SetPause {
        generation: u64,
        paused: bool,
    },
    SetMute(bool),
    /// Jump to `seconds` in. `exact` lands on that frame; without it mpv
    /// goes to the nearest keyframe, which is what a drag along the bar
    /// wants — fast enough to follow the pointer.
    Seek {
        generation: u64,
        seconds: f64,
        exact: bool,
        /// The seek's number: reported back as landed (`seek_landed`).
        number: u64,
    },
    /// 0 to [`super::MAX_VOLUME`]: above 100 is a boost.
    SetVolume(f64),
    /// The channels and filters of the sound.
    SetAudio(super::AudioSetup),
    /// The sound output, by mpv's name for it; `"auto"` follows the system.
    SetAudioDevice(String),
    /// Reads the sound outputs there are into the shared list.
    ListAudioDevices,
    SetSpeed(f64),
    /// Where the subtitles sit, as a percentage of the window's height from
    /// its top (100: at the foot).
    SetSubPos(f64),
    /// How large the subtitles are (`sub-scale`: 1 is mpv's own size).
    SetSubScale(f64),
    /// How plain-text subtitles look.
    SetSubStyle(crate::player::SubStyle),
    /// How late the subtitles show, in seconds (`sub-delay`; negative:
    /// earlier), for a track that is out of step with the speech.
    SetSubDelay(f64),
    /// The picture's shape: mpv's `video-aspect-override` (`"-1"` is the
    /// file's own, else `"16:9"` and so on) and `panscan` (0 shows all of it,
    /// 1 fills the window, cropping).
    SetShape {
        aspect: &'static str,
        panscan: f64,
    },
    /// Other tracks for what is playing, without loading it again.
    SetTracks {
        generation: u64,
        pick: super::PlayOptions,
        /// Numbered like a seek: reported as landed (`seek_landed`) once
        /// mpv has the new tracks — a subtitle file downloaded and added.
        number: u64,
    },
    Stop,
}

impl Command {
    fn name(&self) -> &'static str {
        match self {
            Self::Load { .. } => "loadfile",
            Self::Play { .. } => "play",
            Self::SetPause { .. } => "pause",
            Self::SetMute(_) => "mute",
            Self::Seek { .. } => "seek",
            Self::SetVolume(_) => "volume",
            Self::SetAudio(_) => "audio",
            Self::SetAudioDevice(_) => "audio-device",
            Self::ListAudioDevices => "audio-device-list",
            Self::SetSpeed(_) => "speed",
            Self::SetSubPos(_) => "sub-pos",
            Self::SetSubScale(_) => "sub-scale",
            Self::SetSubStyle(_) => "sub-style",
            Self::SetSubDelay(_) => "sub-delay",
            Self::SetShape { .. } => "shape",
            Self::SetTracks { .. } => "tracks",
            Self::Stop => "stop",
        }
    }

    /// Whether the user has moved on since this was queued: it belongs to a
    /// load that is no longer the newest one asked for (`requested`).
    /// Applying it anyway would hit whatever is loaded *instead* — e.g.
    /// un-pausing a trailer because Play was pressed for a film that was
    /// closed again before mpv got to it. `Stop` and the mute override are
    /// never stale.
    fn is_stale(&self, requested: u64) -> bool {
        self.generation()
            .is_some_and(|generation| generation != requested)
    }

    /// The load this command was meant for, if it is tied to one.
    fn generation(&self) -> Option<u64> {
        match self {
            Self::Load { generation, .. }
            | Self::Play { generation, .. }
            | Self::SetPause { generation, .. }
            | Self::Seek { generation, .. }
            | Self::SetTracks { generation, .. } => Some(*generation),
            Self::SetMute(_)
            | Self::SetVolume(_)
            | Self::SetAudio(_)
            | Self::SetAudioDevice(_)
            | Self::ListAudioDevices
            | Self::SetSpeed(_)
            | Self::SetSubPos(_)
            | Self::SetSubScale(_)
            | Self::SetSubStyle(_)
            | Self::SetSubDelay(_)
            | Self::SetShape { .. }
            | Self::Stop => None,
        }
    }
}

struct Shared {
    /// The newest generation the UI has asked for (a load or a stop).
    requested: AtomicU64,
    /// The number of the last seek handed to mpv, and of the last one mpv
    /// has finished — "playback restarted" after it (watch together is
    /// Ready only once a jump has landed).
    seek_issued: AtomicU64,
    seek_landed: AtomicU64,
    /// The generation whose first frame mpv has announced; 0 for none.
    ready: AtomicU64,
    /// The load most recently handed to mpv: its generation and URL, so an
    /// event can be matched to it. Never held across a call into mpv.
    issued: Mutex<Option<(u64, String)>>,
    /// Where playback is, as mpv last said. Held only to copy it in or out.
    playback: Mutex<Playback>,
    /// What mpv decodes the picture with (`hwdec-current`: `"d3d11va"`,
    /// `"no"` for software), once the first frame is there; empty before.
    decoder: Mutex<String>,
    /// The numbers for the playback info panel, as last read. Held only to
    /// copy it in or out.
    stats: Mutex<Stats>,
    /// Counted up by the UI on each frame the info panel shows. Reading
    /// two dozen properties costs the events thread a few calls into mpv's
    /// core, so it only does so while this keeps moving: a panel that is
    /// closed, or a player screen no longer drawn, stops it by itself.
    stats_wanted: AtomicU64,
    /// The volume asked for when it is a boost (above 100), as `f64` bits;
    /// 0 for none. mpv's own `volume` stays at 100 then, so it is this
    /// that [`Playback::volume`] shows.
    boosted: AtomicU64,
    /// The sound outputs mpv found, as last asked. Held only to copy it in
    /// or out.
    devices: Mutex<Vec<super::AudioDevice>>,
}

/// Where playback is, as mpv reports it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Playback {
    /// Seconds in.
    pub position: f64,
    /// Seconds long; 0 until mpv knows.
    pub duration: f64,
    /// How far ahead of `position` is downloaded, in seconds.
    pub buffered: f64,
    /// 0–100.
    pub volume: f64,
    pub muted: bool,
    pub speed: f64,
    /// Waiting for data (buffering) after a seek or a slow stretch.
    pub waiting: bool,
    /// Played to the end.
    pub ended: bool,
}

/// The properties the events thread follows, with the number mpv reports
/// each by.
const WATCHED: [(&str, libmpv2::Format); 8] = [
    ("time-pos", libmpv2::Format::Double),
    ("duration", libmpv2::Format::Double),
    ("demuxer-cache-duration", libmpv2::Format::Double),
    ("volume", libmpv2::Format::Double),
    ("mute", libmpv2::Format::Flag),
    ("speed", libmpv2::Format::Double),
    ("paused-for-cache", libmpv2::Format::Flag),
    // With `keep-open`, the end of a file is this, not an end-file event.
    ("eof-reached", libmpv2::Format::Flag),
];

/// The UI thread's handle on the two threads.
pub(super) struct Control {
    tx: mpsc::Sender<Command>,
    shared: Arc<Shared>,
}

impl Control {
    /// Starts both threads. They run for the rest of the process. `ctx` is
    /// used to wake the UI when a picture becomes ready.
    pub(super) fn start(mpv: &'static Mpv, ctx: egui::Context) -> std::io::Result<Self> {
        let shared = Arc::new(Shared {
            requested: AtomicU64::new(0),
            seek_issued: AtomicU64::new(0),
            seek_landed: AtomicU64::new(0),
            ready: AtomicU64::new(0),
            issued: Mutex::new(None),
            playback: Mutex::new(Playback {
                volume: 100.0,
                speed: 1.0,
                ..Playback::default()
            }),
            decoder: Mutex::new(String::new()),
            stats: Mutex::new(Stats::default()),
            stats_wanted: AtomicU64::new(0),
            boosted: AtomicU64::new(0),
            devices: Mutex::new(Vec::new()),
        });
        let (tx, rx) = mpsc::channel();
        let for_commands = Arc::clone(&shared);
        std::thread::Builder::new()
            .name("mpv-control".to_owned())
            .spawn({
                let ctx = ctx.clone();
                move || run_commands(mpv, &rx, &for_commands, &ctx)
            })?;
        let for_events = Arc::clone(&shared);
        std::thread::Builder::new()
            .name("mpv-events".to_owned())
            .spawn(move || run_events(mpv, &for_events, &ctx))?;
        Ok(Self { tx, shared })
    }

    /// Numbers a new load or stop; everything queued for earlier numbers is
    /// stale from this moment.
    pub(super) fn next_generation(&self) -> u64 {
        self.shared.requested.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// The number of the last seek mpv has finished.
    pub(super) fn seek_landed(&self) -> u64 {
        self.shared.seek_landed.load(Ordering::SeqCst)
    }

    /// Whether mpv has announced the first frame of `generation`.
    pub(super) fn is_ready(&self, generation: u64) -> bool {
        self.shared.ready.load(Ordering::SeqCst) == generation
    }

    /// Where playback is now.
    pub(super) fn playback(&self) -> Playback {
        let mut playback = *lock(&self.shared.playback);
        let boosted = f64::from_bits(self.shared.boosted.load(Ordering::Relaxed));
        if boosted > 100.0 {
            playback.volume = boosted;
        }
        playback
    }

    /// Notes the volume asked for, so [`Self::playback`] shows a boost at
    /// once (mpv only ever reports 100 at most).
    pub(super) fn note_volume(&self, volume: f64) {
        let boosted = if volume > 100.0 { volume } else { 0.0 };
        self.shared
            .boosted
            .store(boosted.to_bits(), Ordering::Relaxed);
    }

    /// What decodes the picture, as mpv last said; empty until known.
    pub(super) fn decoder(&self) -> String {
        lock(&self.shared.decoder).clone()
    }

    /// The sound outputs, as last listed.
    pub(super) fn audio_devices(&self) -> Vec<super::AudioDevice> {
        lock(&self.shared.devices).clone()
    }

    /// The info panel's numbers, as last read.
    pub(super) fn stats(&self) -> Stats {
        lock(&self.shared.stats).clone()
    }

    /// Asks for the info panel's numbers to be kept current: call on each
    /// frame the panel shows.
    pub(super) fn want_stats(&self) {
        let _ = self.shared.stats_wanted.fetch_add(1, Ordering::Relaxed);
    }

    /// Forgets the last item's place, for a new load: nothing of it shows
    /// while the new one starts.
    pub(super) fn reset_playback(&self) {
        lock(&self.shared.decoder).clear();
        *lock(&self.shared.stats) = Stats::default();
        let mut playback = lock(&self.shared.playback);
        *playback = Playback {
            volume: playback.volume,
            muted: playback.muted,
            speed: 1.0,
            ..Playback::default()
        };
    }

    /// Shows `seconds` as the position at once, before mpv has got there —
    /// so a pressed skip moves the bar on the same frame.
    pub(super) fn assume_position(&self, seconds: f64) {
        let mut playback = lock(&self.shared.playback);
        playback.position = seconds;
        playback.ended = false;
    }

    pub(super) fn send(&self, command: Command) {
        // The receiving thread only ends with the process.
        if self.tx.send(command).is_err() {
            tracing::error!("player: the mpv control thread is gone");
        }
    }
}

fn run_commands(mpv: &Mpv, rx: &mpsc::Receiver<Command>, shared: &Shared, ctx: &egui::Context) {
    let mut sound = audio::Sound::default();
    for command in rx {
        if command.is_stale(shared.requested.load(Ordering::SeqCst)) {
            continue;
        }
        let name = command.name();
        let started = Instant::now();
        let result = match command {
            Command::Load {
                generation,
                url,
                pick,
            } => load(mpv, shared, generation, &url, &pick),
            Command::Play { mute, .. } => mpv
                .set_property("mute", mute)
                .and_then(|()| mpv.set_property("pause", false)),
            Command::SetPause { paused, .. } => mpv.set_property("pause", paused),
            Command::SetMute(mute) => mpv.set_property("mute", mute),
            Command::Seek {
                seconds,
                exact,
                number,
                ..
            } => {
                let how = if exact {
                    "absolute+exact"
                } else {
                    "absolute+keyframes"
                };
                let done = mpv.command("seek", &[&format!("{seconds:.3}"), how]);
                shared.seek_issued.store(number, Ordering::SeqCst);
                done
            }
            Command::SetVolume(volume) => sound.set_volume(mpv, volume),
            Command::SetAudio(setup) => sound.set_setup(mpv, setup),
            Command::SetAudioDevice(device) => sound.set_device(mpv, device),
            Command::ListAudioDevices => {
                *lock(&shared.devices) = audio::devices(mpv);
                ctx.request_repaint();
                Ok(())
            }
            Command::SetSpeed(speed) => mpv.set_property("speed", speed),
            Command::SetSubPos(pos) => mpv.set_property("sub-pos", pos),
            Command::SetSubScale(scale) => mpv.set_property("sub-scale", scale),
            Command::SetSubStyle(style) => set_sub_style(mpv, style),
            Command::SetSubDelay(delay) => mpv.set_property("sub-delay", delay),
            Command::SetShape { aspect, panscan } => mpv
                .set_property("video-aspect-override", aspect)
                .and_then(|()| mpv.set_property("panscan", panscan)),
            Command::SetTracks { pick, number, .. } => {
                let done = set_tracks(mpv, &pick);
                // `sub-add` returns once the file is in: the switch is done
                // (an audio switch is quick; no restart event to wait for).
                shared.seek_issued.fetch_max(number, Ordering::SeqCst);
                shared.seek_landed.fetch_max(number, Ordering::SeqCst);
                done
            }
            Command::Stop => mpv.command("stop", &[]),
        };
        if let Err(error) = result {
            tracing::error!(%error, command = name, "player: mpv refused a command");
        }
        let elapsed = started.elapsed();
        if elapsed > SLOW_COMMAND {
            tracing::info!(
                command = name,
                elapsed_ms = elapsed.as_secs_f32() * 1000.0,
                "player: mpv was slow to take a command (off the UI thread)"
            );
        }
    }
}

fn load(
    mpv: &Mpv,
    shared: &Shared,
    generation: u64,
    url: &str,
    pick: &super::PlayOptions,
) -> libmpv2::Result<()> {
    // Recorded before the load is issued, so the events thread can never see
    // this stream's first frame without knowing which load it belongs to.
    *shared
        .issued
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some((generation, url.to_owned()));
    // The tracks, as options for the file about to load: set on every load,
    // so one item's choice never carries over to the next.
    mpv.set_property("aid", pick.audio.as_str())?;
    mpv.set_property("sid", pick.subtitle.as_str())?;
    mpv.set_property("start", pick.start.as_deref().unwrap_or("none"))?;
    mpv.command("change-list", &["sub-files", "clr", ""])?;
    if let Some(file) = &pick.subtitle_file {
        mpv.command("change-list", &["sub-files", "append", file])?;
    }
    mpv.command("loadfile", &[url])?;
    // Always start paused + muted: a load alone must never make noise or
    // start playing, whether it is a silent preload or the first half of an
    // explicit Play.
    mpv.set_property("pause", true)?;
    mpv.set_property("mute", true)
}

/// Sets how subtitles look. mpv draws an outline in `sub-border-color`,
/// and a shadow or a box in `sub-back-color` (mpv 0.38 joined the shadow's
/// colour into it). Styled (ASS) subtitles take it only when forced.
fn set_sub_style(mpv: &Mpv, style: super::SubStyle) -> libmpv2::Result<()> {
    use super::SubEdge;
    let hex = |[r, g, b]: [u8; 3]| format!("#{r:02X}{g:02X}{b:02X}");
    let edge = hex(style.edge_color);
    // The box lets a little of the picture through, as TV captions do.
    let [r, g, b] = style.edge_color;
    let boxed = format!("#99{r:02X}{g:02X}{b:02X}");
    let (border, outline, back, shadow) = match style.edge {
        SubEdge::None => ("outline-and-shadow", 0.0, "#00000000".to_owned(), 0.0),
        SubEdge::Outline => ("outline-and-shadow", 3.0, "#00000000".to_owned(), 0.0),
        SubEdge::Shadow => ("outline-and-shadow", 0.0, edge.clone(), 2.5),
        // In a box, the border's size is the room around the words.
        SubEdge::Box => ("background-box", 3.0, boxed, 0.0),
    };
    // `sub-border-style` is mpv 0.38's; an older libmpv draws the box
    // from `sub-back-color` without it, so its refusal is not an error.
    let _ = mpv.set_property("sub-border-style", border);
    mpv.set_property("sub-color", hex(style.color))
        .and_then(|()| mpv.set_property("sub-border-color", edge))
        .and_then(|()| mpv.set_property("sub-border-size", outline))
        .and_then(|()| mpv.set_property("sub-back-color", back))
        .and_then(|()| mpv.set_property("sub-shadow-offset", shadow))
        .and_then(|()| mpv.set_property("sub-bold", style.bold))
        .and_then(|()| {
            let ass = if style.restyle { "force" } else { "scale" };
            mpv.set_property("sub-ass-override", ass)
        })
}

/// Switches the tracks of what is playing. A subtitle file is added and
/// selected (`sub-add … select`); one already added is chosen again rather
/// than added twice.
fn set_tracks(mpv: &Mpv, pick: &super::PlayOptions) -> libmpv2::Result<()> {
    mpv.set_property("aid", pick.audio.as_str())?;
    match &pick.subtitle_file {
        Some(file) => {
            let count = mpv.get_property::<i64>("track-list/count").unwrap_or(0);
            let added = (0..count).find_map(|n| {
                let from = mpv
                    .get_property::<String>(&format!("track-list/{n}/external-filename"))
                    .ok()?;
                (from == *file)
                    .then(|| mpv.get_property::<i64>(&format!("track-list/{n}/id")).ok())
                    .flatten()
            });
            match added {
                Some(id) => mpv.set_property("sid", id),
                None => mpv.command("sub-add", &[file, "select"]),
            }
        }
        None => mpv.set_property("sid", pick.subtitle.as_str()),
    }
}

/// Says, once per file, what mpv has of it: every track (its kind, number,
/// language, title, codec, whether it is a file of its own and whether it
/// is selected — at debug level, a film can have forty) and how subtitles
/// are shown — for finding out why one isn't ("English"
/// chosen, nothing on screen).
fn log_tracks(mpv: &Mpv) {
    let text = |name: &str| mpv.get_property::<String>(name).unwrap_or_default();
    let count = mpv.get_property::<i64>("track-list/count").unwrap_or(0);
    for n in 0..count {
        let at = |field: &str| text(&format!("track-list/{n}/{field}"));
        tracing::debug!(
            kind = at("type"),
            id = at("id"),
            lang = at("lang"),
            title = at("title"),
            codec = at("codec"),
            external = at("external"),
            selected = at("selected"),
            "player: track"
        );
    }
    tracing::info!(
        sid = text("sid"),
        aid = text("aid"),
        sub_visibility = text("sub-visibility"),
        sub_pos = text("sub-pos"),
        sub_scale = text("sub-scale"),
        // Whether there is one, not what: it is a URL carrying the access token.
        sub_file = !text("sub-files").is_empty(),
        "player: subtitles as mpv has them"
    );
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Copies a changed property into [`Playback`].
fn note(playback: &mut Playback, name: &str, change: &PropertyData<'_>) {
    let number = match change {
        PropertyData::Double(value) => Some(*value),
        _ => None,
    };
    let flag = match change {
        PropertyData::Flag(value) => Some(*value),
        _ => None,
    };
    match name {
        "time-pos" => playback.position = number.unwrap_or(playback.position),
        // Gone (between files): unknown again.
        "duration" => playback.duration = number.unwrap_or(0.0),
        "demuxer-cache-duration" => playback.buffered = number.unwrap_or(0.0),
        "volume" => playback.volume = number.unwrap_or(playback.volume),
        "speed" => playback.speed = number.unwrap_or(playback.speed),
        "mute" => playback.muted = flag.unwrap_or(playback.muted),
        "paused-for-cache" => playback.waiting = flag.unwrap_or(false),
        "eof-reached" => playback.ended = flag.unwrap_or(false),
        _ => {}
    }
}

fn run_events(mpv: &Mpv, shared: &Shared, ctx: &egui::Context) {
    let mut hwdec_logged = false;
    let mut reader = stats::Reader::default();
    for (id, (name, format)) in (1..).zip(WATCHED) {
        if let Err(error) = mpv.observe_property(name, format, id) {
            tracing::warn!(%error, name, "player: mpv won't report a property");
        }
    }
    loop {
        // The timeout only bounds how long this thread sleeps between looks;
        // an event wakes it immediately.
        match mpv.wait_event(1.0) {
            // "Playback (re)started": the first frame after a load (or a
            // seek) is there — mpv sends this for a paused stream too.
            Some(Ok(Event::PlaybackRestart)) => {
                // Whatever seek was handed to mpv before this has landed.
                shared
                    .seek_landed
                    .fetch_max(shared.seek_issued.load(Ordering::SeqCst), Ordering::SeqCst);
                let playing = mpv.get_property::<String>("path").unwrap_or_default();
                let issued = shared
                    .issued
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .clone();
                if let Some((generation, url)) = issued
                    && url == playing
                {
                    if shared.ready.swap(generation, Ordering::SeqCst) != generation {
                        log_tracks(mpv);
                    }
                    ctx.request_repaint();
                }
                if let Ok(decoder) = mpv.get_property::<String>("hwdec-current") {
                    *lock(&shared.decoder) = decoder;
                    ctx.request_repaint();
                }
                // A known gotcha with mpv's render API in a host-owned WGL
                // context is `hwdec` quietly falling back to software
                // decoding; say once which decoder is actually in use.
                if !hwdec_logged
                    && let Ok(hwdec) = mpv.get_property::<String>("hwdec-current")
                    && !hwdec.is_empty()
                {
                    hwdec_logged = true;
                    tracing::info!(
                        hwdec,
                        "player: hwdec-current (decode backend actually in use)"
                    );
                }
            }
            Some(Ok(Event::PropertyChange { name, change, .. })) => {
                note(&mut lock(&shared.playback), name, &change);
                // Only a change the UI shows wakes it: a paused picture
                // doesn't need frames for its clock.
                if name != "demuxer-cache-duration" {
                    ctx.request_repaint();
                }
            }
            Some(Ok(Event::EndFile(reason))) => {
                // Only a file that played to its end has ended. One that was
                // replaced (a new stream of the same film, a quality change)
                // or stopped, or could not be opened (a transcode the server
                // was still starting), is not the film's end: the player
                // closed itself on it.
                if reason == libmpv2::mpv_end_file_reason::Eof {
                    lock(&shared.playback).ended = true;
                } else if reason == libmpv2::mpv_end_file_reason::Error {
                    tracing::warn!("player: mpv could not play the file");
                }
                ctx.request_repaint();
            }
            Some(Ok(Event::Shutdown)) => return,
            _ => {}
        }
        // Here, between events, rather than on a timer thread of its own:
        // this loop wakes at least once a second anyway, and mpv's calls
        // stay on the one thread that already reads from it.
        if reader.due(shared.stats_wanted.load(Ordering::Relaxed)) {
            let stats = reader.read(mpv);
            // The decoder can change mid-file (a fallback to software).
            if let Ok(decoder) = mpv.get_property::<String>("hwdec-current") {
                *lock(&shared.decoder) = decoder;
            }
            *lock(&shared.stats) = stats;
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Command;

    #[test]
    fn commands_for_a_load_the_user_has_left_are_dropped_but_stop_never_is() {
        let play_film = Command::Play {
            generation: 4,
            mute: false,
        };
        let pause_film = Command::SetPause {
            generation: 4,
            paused: true,
        };
        // Still the newest thing asked for: goes through.
        assert!(!play_film.is_stale(4));
        // The film was closed (5) before mpv got to them: must not reach
        // whatever is loaded now.
        assert!(play_film.is_stale(5));
        assert!(pause_film.is_stale(5));
        let superseded_load = Command::Load {
            generation: 4,
            url: String::new(),
            pick: crate::player::PlayOptions::default(),
        };
        assert!(superseded_load.is_stale(5));
        // Not tied to a load: always applied.
        assert!(!Command::Stop.is_stale(5));
        assert!(!Command::SetMute(true).is_stale(5));
    }
}
