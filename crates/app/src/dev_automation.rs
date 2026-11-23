//! Debug-only self-driving automation: lets an agent (or a test script)
//! drive the running app — open a card by title, press play, close the
//! player, capture a screenshot — without a real cursor and without the
//! owner watching. `#![cfg(debug_assertions)]`-gated throughout; never
//! compiled into a release build.
//!
//! Owner, 2026-11-24: "create a tool where you can interact with the app
//! without using my cursor, and use the rust code itself to capture
//! logs/screenshots so you can fully work independently" — this exists so
//! the three outstanding playback bugs (trailer never showing, the close
//! button restarting playback, lag) can be driven and verified end-to-end.
//!
//! **Why app-state commands, not simulated pointer/keyboard events:**
//! the first version of this module injected synthetic `egui::Event`s
//! (`PointerMoved`/`PointerButton`) via `ctx.input_mut()` from inside
//! `App::ui`. Confirmed live that this *never* works — not even hover
//! highlighted a card — because by the time our own UI code runs, this
//! frame's pointer/hover state has already been derived from the input
//! `eframe` handed to `egui::Context::begin_pass` *before* `App::ui` was
//! ever called; appending to the raw event list afterwards doesn't
//! retroactively redrive it. Real OS-level input (`PostMessage`) has the
//! same problem one layer further out: egui/winit appear to gate pointer
//! input on the window actually having OS focus, and this app has a
//! standing, explicit rule (the owner, far more emphatically, earlier this
//! project: "CAN U STOP UNFOCUSSING MY SHIT") to never steal it — so
//! briefly focusing the window to make clicks land is off the table too.
//! Driving the actual *application state* the same way a click would have
//! sidesteps both problems entirely: it's plain Rust code running on the
//! UI thread, same as any other frame of work.
//!
//! **Protocol:** a newline-delimited JSON command file
//! (`<cache_dir>/automation/commands.jsonl`), watched by a small thread
//! of this module's own — new lines are parsed there and handed to the UI
//! thread, which applies them on its next frame (reading a file every
//! frame is not a job for the UI thread, ADR-0006). Append-only: whoever's driving it (this session, via the
//! `Bash`/`Write` tools) just appends more JSON lines; the app never
//! deletes or rewrites the file, so there's no write-write race. Commands,
//! one JSON object per line:
//! - `{"type":"open_card","title":"the possession"}` — finds the first
//!   currently-loaded card whose title contains this text
//!   (case-insensitive) and opens its detail view, exactly like clicking it
//!   (same `select_card` path, same preload/resolve side effects) — just
//!   found by title instead of by screen position.
//! - `{"type":"press_play"}` — presses Play on the currently-open detail
//!   card, if any (starts the same zoom-to-fullscreen handoff a real click
//!   on the Play button would).
//! - `{"type":"close_player"}` — presses the fullscreen player's close
//!   button (stops/unloads playback, returns to the library).
//! - `{"type":"toggle_pause"}` — play/pause whatever is loaded.
//! - `{"type":"mute","mute":false}` — lift (or restore) the standing mute.
//! - `{"type":"perf_mark","label":"..."}`, `{"type":"perf_dump","path":"C:/.../perf.json"}`,
//!   `{"type":"perf_reset"}` — the frame profiler; see `dev_perf`'s module doc.
//! - `{"type":"screenshot","path":"C:/.../out.png"}` — captures the
//!   window's actual rendered backbuffer (not a mockup) to a PNG at the
//!   given absolute path (forward slashes recommended — backslashes need
//!   doubling to be valid JSON), via a GL readback — the same
//!   raw-GL-callback pattern `widgets::glass`/`player` already use to draw
//!   inside egui's own render pass, used here in reverse to *read* instead
//!   of draw.
//!
//! Every command, and every screenshot actually written, is also logged via
//! `tracing::info!` — so a driver can just tail `jellyrs.log` instead of
//! needing a reply channel.

#![cfg(debug_assertions)]

use std::io::{Read as _, Seek as _, SeekFrom};
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use eframe::egui;
use glow::HasContext as _;
use serde::Deserialize;

/// How often the watcher thread looks at the command file.
const POLL_INTERVAL: Duration = Duration::from_millis(40);

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum Command {
    OpenCard {
        title: String,
    },
    PressPlay,
    ClosePlayer,
    /// Play/pause whatever is loaded — the same as clicking the video.
    TogglePause,
    /// The frame profiler's commands — see `dev_perf`'s module doc.
    PerfMark {
        label: String,
    },
    PerfDump {
        path: String,
        #[serde(default)]
        full: bool,
    },
    PerfReset,
    /// Toggles the standing force-mute (see `Automation::muted`'s doc) —
    /// `{"mute": true}` / `{"mute": false}`.
    Mute {
        mute: bool,
    },
    Screenshot {
        path: String,
    },
}

/// Per-app automation state: the receiving end of the watcher thread, and
/// any screenshot requested this frame (taken right at the end of the frame,
/// after everything else has painted).
pub(crate) struct Automation {
    commands: mpsc::Receiver<Command>,
    pending_screenshot: Option<String>,
    /// Standing force-mute, held by the player itself (so it survives
    /// `commit_playback`'s own unmute on a `press_play`) — defaults to
    /// `true` since real playback audio during automated testing is the
    /// owner's whole reason this exists: "can u keep the app muted so i
    /// dont hear it 😜 we can test audio later" (2026-11-24). Toggle with
    /// the `mute` command.
    muted: bool,
}

impl Automation {
    /// Creates the command file if need be and starts the thread that
    /// watches it. `ctx` lets that thread wake the UI when a command comes
    /// in, so an idle app stays genuinely idle in between — there is no
    /// polling timer on the UI side any more (there used to be one, every
    /// 100ms, which is why an idle debug build once "ran at 12fps").
    #[expect(
        clippy::disallowed_methods,
        reason = "runs once while the app is being constructed, before the first frame"
    )]
    pub(crate) fn new(cache_dir: &Path, ctx: &egui::Context) -> Self {
        let dir = cache_dir.join("automation");
        if let Err(error) = std::fs::create_dir_all(&dir) {
            tracing::warn!(%error, "automation: couldn't create its directory");
        }
        let commands_path = dir.join("commands.jsonl");
        if !commands_path.exists()
            && let Err(error) = std::fs::write(&commands_path, b"")
        {
            tracing::warn!(%error, "automation: couldn't create its command file");
        }
        tracing::info!(path = %commands_path.display(), "automation: ready, tailing command file");

        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        let watcher = std::thread::Builder::new()
            .name("automation-watch".to_owned())
            .spawn(move || watch(&commands_path, &tx, &ctx));
        if let Err(error) = watcher {
            tracing::error!(%error, "automation: couldn't start its watcher thread");
        }

        // Set once, not re-applied every frame: the player remembers it and
        // honors it when playback starts (see `player::force_mute`).
        crate::player::force_mute(true);
        Self {
            commands: rx,
            pending_screenshot: None,
            muted: true,
        }
    }

    /// Call once per frame, as early as possible — takes the commands that
    /// have arrived since the last call and returns the ones the caller
    /// (which holds the app state this module doesn't) has to apply.
    pub(crate) fn pump(&mut self) -> Vec<Command> {
        let mut commands = Vec::new();
        while let Ok(command) = self.commands.try_recv() {
            match command {
                Command::Screenshot { path } => {
                    tracing::info!(path, "automation: screenshot requested");
                    self.pending_screenshot = Some(path);
                }
                Command::Mute { mute } => {
                    tracing::info!(mute, "automation: mute");
                    self.muted = mute;
                    crate::player::force_mute(self.muted);
                }
                command => commands.push(command),
            }
        }
        commands
    }

    /// Call at the very end of the frame, after all real UI has been built
    /// — queues a GL callback that reads the rendered frame back, if a
    /// screenshot was requested. Only the readback happens on the UI thread
    /// (it has to: that is where the GL context is, and it is a few
    /// milliseconds); flipping, PNG-encoding and writing the file go to a
    /// thread of their own, so taking a screenshot no longer stalls the app.
    pub(crate) fn maybe_capture_screenshot(&mut self, ui: &mut egui::Ui) {
        let Some(path) = self.pending_screenshot.take() else {
            return;
        };
        tracing::info!(path, "automation: queuing screenshot GL callback");
        let screen_rect = ui.ctx().content_rect();
        let cb = egui_glow::CallbackFn::new(move |info, painter| {
            let gl = painter.gl();
            let vp = info.viewport_in_pixels();
            let w = vp.width_px.max(1);
            let h = vp.height_px.max(1);
            #[allow(
                clippy::cast_sign_loss,
                clippy::cast_possible_truncation,
                reason = "w/h are viewport pixel dimensions, always small and non-negative"
            )]
            let byte_len = (w as usize) * (h as usize) * 4;
            let scope = crate::dev_perf::scope("screenshot");
            let mut pixels = vec![0u8; byte_len];
            #[allow(
                unsafe_code,
                reason = "reading the already-rendered default framebuffer from inside egui_glow's own PaintCallback, the same context every other GL callback in this app already draws with"
            )]
            // SAFETY: standard glow readback, called from inside
            // egui_glow's PaintCallback with a live, current GL context.
            unsafe {
                gl.read_pixels(
                    0,
                    0,
                    w,
                    h,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelPackData::Slice(Some(&mut pixels)),
                );
            }
            drop(scope);
            #[allow(
                clippy::cast_sign_loss,
                clippy::cast_possible_truncation,
                reason = "w/h are viewport pixel dimensions, always small and non-negative"
            )]
            let (w, h) = (w as u32, h as u32);
            let path = path.clone();
            let encoder = std::thread::Builder::new()
                .name("screenshot-encode".to_owned())
                .spawn(move || encode_screenshot(&path, &pixels, w, h));
            if let Err(error) = encoder {
                tracing::error!(%error, "automation: couldn't start the screenshot encoder");
            }
        });
        // On egui's topmost layer, so the readback runs after every other
        // layer has been painted and the capture shows what the window
        // really shows, the `dev_perf` readout included.
        ui.ctx()
            .layer_painter(egui::LayerId::new(
                egui::Order::Debug,
                egui::Id::unique("automation_screenshot"),
            ))
            .add(egui::PaintCallback {
                rect: screen_rect,
                callback: std::sync::Arc::new(cb),
            });
    }
}

/// The watcher thread: every [`POLL_INTERVAL`], reads whatever has been
/// appended to the command file, parses it, and hands the commands to the UI.
#[expect(
    clippy::disallowed_methods,
    reason = "runs on the automation-watch thread, whose whole job is to wait"
)]
fn watch(path: &Path, tx: &mpsc::Sender<Command>, ctx: &egui::Context) {
    let mut consumed: u64 = 0;
    loop {
        std::thread::sleep(POLL_INTERVAL);
        let Some(new_bytes) = read_appended(path, &mut consumed) else {
            continue;
        };
        let mut sent = false;
        for line in new_bytes.split(|&b| b == b'\n') {
            let line = line.strip_suffix(b"\r").unwrap_or(line);
            if line.is_empty() {
                continue;
            }
            match serde_json::from_slice::<Command>(line) {
                Ok(command) => {
                    if tx.send(command).is_err() {
                        return; // the app is gone
                    }
                    sent = true;
                }
                Err(error) => {
                    tracing::warn!(
                        line = %String::from_utf8_lossy(line),
                        %error,
                        "automation: unparseable command, skipping"
                    );
                }
            }
        }
        if sent {
            ctx.request_repaint();
        }
    }
}

/// The bytes appended to `path` since `consumed`, advancing it. `None` when
/// there is nothing new (or the file can't be read just now).
fn read_appended(path: &Path, consumed: &mut u64) -> Option<Vec<u8>> {
    let mut file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    if len <= *consumed {
        return None;
    }
    file.seek(SeekFrom::Start(*consumed)).ok()?;
    let mut new_bytes = Vec::new();
    file.read_to_end(&mut new_bytes).ok()?;
    *consumed = len;
    Some(new_bytes)
}

/// Runs on its own short-lived thread: turns a bottom-up RGBA readback into
/// a PNG at `path`.
fn encode_screenshot(path: &str, pixels: &[u8], w: u32, h: u32) {
    crate::ui_thread::must_not_block("encoding a screenshot");
    // GL's row order is bottom-to-top; images are top-to-bottom.
    let row_bytes = (w * 4) as usize;
    let mut flipped = vec![0u8; pixels.len()];
    for row in 0..h as usize {
        let src = &pixels[row * row_bytes..(row + 1) * row_bytes];
        let dst_row = h as usize - 1 - row;
        flipped[dst_row * row_bytes..(dst_row + 1) * row_bytes].copy_from_slice(src);
    }
    match image::save_buffer(path, &flipped, w, h, image::ColorType::Rgba8) {
        Ok(()) => tracing::info!(path, "automation: screenshot saved"),
        Err(error) => tracing::error!(path, %error, "automation: screenshot save failed"),
    }
}
