//! Windows: the system media transport controls (SMTC) for the window, and
//! `ITaskbarList3` for the progress on its taskbar button.
//!
//! Both live on a thread of their own, in COM's multithreaded apartment:
//! each update is a call into the shell's process, which can wait. The UI
//! thread only sends what plays down a channel. SMTC calls its button
//! handlers on yet another thread; they put what was asked on a channel that
//! [`Imp::keys`] empties on the UI thread, and wake the UI to do so.

#![allow(
    unsafe_code,
    reason = "COM and WinRT calls at the OS boundary, each with its SAFETY note"
)]

use std::sync::mpsc;
use std::time::Instant;

use raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
use windows::Foundation::{TimeSpan, TypedEventHandler, Uri};
use windows::Media::{
    MediaPlaybackStatus, MediaPlaybackType, PlaybackPositionChangeRequestedEventArgs,
    SystemMediaTransportControls, SystemMediaTransportControlsButton,
    SystemMediaTransportControlsButtonPressedEventArgs,
    SystemMediaTransportControlsTimelineProperties,
};
use windows::Storage::Streams::RandomAccessStreamReference;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::System::WinRT::ISystemMediaTransportControlsInterop;
use windows::Win32::UI::Shell::{
    ITaskbarList3, TBPF_INDETERMINATE, TBPF_NOPROGRESS, TBPF_NORMAL, TBPF_PAUSED, TBPFLAG,
    TaskbarList,
};
use windows::core::{HSTRING, factory};

use super::{Info, Key};

/// 100-nanosecond units in a millisecond: what `TimeSpan` counts in.
const TICKS_PER_MS: i64 = 10_000;
/// How far the place may drift from where the system would have moved it
/// by itself before it is told again.
const DRIFT_MS: i64 = 2_000;

/// The UI thread's end: what plays goes out, what was asked comes in.
pub(super) struct Imp {
    shows: mpsc::Sender<Option<Info>>,
    keys: mpsc::Receiver<Key>,
}

impl Imp {
    pub(super) fn new(frame: &eframe::Frame, ctx: &eframe::egui::Context) -> Option<Self> {
        let RawWindowHandle::Win32(handle) = frame.window_handle().ok()?.as_raw() else {
            return None;
        };
        // A window handle is a number any thread of the process may use.
        let hwnd = handle.hwnd.get();
        let (shows, wanted) = mpsc::channel();
        let (keys_tx, keys) = mpsc::channel();
        let keys_tx = Keys {
            tx: keys_tx,
            ctx: ctx.clone(),
        };
        let spawned = std::thread::Builder::new()
            .name("os-media".to_owned())
            .spawn(move || run(HWND(hwnd as *mut std::ffi::c_void), keys_tx, &wanted));
        if let Err(error) = spawned {
            tracing::warn!(%error, "media keys: couldn't start their thread");
            return None;
        }
        Some(Self { shows, keys })
    }

    pub(super) fn show(&mut self, info: Option<Info>) {
        let _ = self.shows.send(info);
    }

    pub(super) fn keys(&mut self) -> Vec<Key> {
        self.keys.try_iter().collect()
    }
}

/// The thread: sets the controls up for `hwnd`, then shows each new state
/// it is sent (only the latest, when several queued up) until the app
/// drops its end.
#[expect(
    clippy::disallowed_methods,
    reason = "the media controls' own thread: it waits for what to show"
)]
fn run(hwnd: HWND, keys: Keys, shown: &mpsc::Receiver<Option<Info>>) {
    // SAFETY: this thread's own COM initialisation, before any COM call on
    // it; it stays initialised for the thread's life.
    if let Err(error) = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok() {
        tracing::warn!(%error, "media keys: COM isn't available");
        return;
    }
    let mut controls = Controls::new(hwnd, keys);
    while let Ok(mut info) = shown.recv() {
        if let Some(newer) = shown.try_iter().last() {
            info = newer;
        }
        controls.show(info.as_ref());
    }
    controls.show(None);
}

/// The system's controls and the taskbar button, and what they show now.
struct Controls {
    hwnd: HWND,
    smtc: Option<SystemMediaTransportControls>,
    taskbar: Option<ITaskbarList3>,
    shown: Option<Info>,
    /// The place the system was last told: where, when, and how fast it
    /// was moving (0 while paused), for the system moves it along by itself.
    told_position: Option<(i64, Instant, f64)>,
    /// The taskbar's last state and value.
    bar: (TBPFLAG, u64),
}

impl Controls {
    fn new(hwnd: HWND, keys: Keys) -> Self {
        let smtc = match smtc_for(hwnd, keys) {
            Ok(smtc) => Some(smtc),
            Err(error) => {
                tracing::warn!(%error, "media keys: the system media controls aren't available");
                None
            }
        };
        // SAFETY: a plain COM creation on a thread with COM initialised.
        let taskbar = unsafe {
            CoCreateInstance::<_, ITaskbarList3>(&TaskbarList, None, CLSCTX_INPROC_SERVER)
        }
        .ok()
        .filter(|list| {
            // SAFETY: initialising the object just made.
            unsafe { list.HrInit() }.is_ok()
        });
        Self {
            hwnd,
            smtc,
            taskbar,
            shown: None,
            told_position: None,
            // Not a state: the first update always sets one.
            bar: (TBPFLAG(-1), 0),
        }
    }

    fn show(&mut self, info: Option<&Info>) {
        if let Some(smtc) = self.smtc.clone() {
            let result = match info {
                Some(info) => self.update(&smtc, info),
                None if self.shown.is_some() => {
                    self.told_position = None;
                    set_idle(&smtc)
                }
                None => Ok(()),
            };
            if let Err(error) = result {
                tracing::warn!(%error, "media keys: couldn't update the system media controls");
            }
        }
        self.show_progress(info);
        self.shown = info.cloned();
    }

    fn update(
        &mut self,
        smtc: &SystemMediaTransportControls,
        info: &Info,
    ) -> windows::core::Result<()> {
        let before = self.shown.as_ref();
        if before.is_none() {
            smtc.SetIsEnabled(true)?;
            smtc.SetIsPlayEnabled(true)?;
            smtc.SetIsPauseEnabled(true)?;
            smtc.SetIsStopEnabled(true)?;
        }
        let same_item = before.is_some_and(|b| {
            (&b.title, &b.subtitle, &b.art_url) == (&info.title, &info.subtitle, &info.art_url)
        });
        if !same_item {
            self.told_position = None;
            describe(smtc, info)?;
        }
        if before.map(|b| (b.can_previous, b.can_next)) != Some((info.can_previous, info.can_next))
        {
            smtc.SetIsPreviousEnabled(info.can_previous)?;
            smtc.SetIsNextEnabled(info.can_next)?;
        }
        if before.map(|b| (b.playing, b.waiting)) != Some((info.playing, info.waiting)) {
            smtc.SetPlaybackStatus(if info.waiting {
                MediaPlaybackStatus::Changing
            } else if info.playing {
                MediaPlaybackStatus::Playing
            } else {
                MediaPlaybackStatus::Paused
            })?;
        }
        // How fast the system should move the place along: not at all
        // while it waits or is paused.
        let pace = if info.playing && !info.waiting {
            info.speed
        } else {
            0.0
        };
        let changed = |a: f64, b: f64| (a - b).abs() > f64::EPSILON;
        if before.is_none_or(|b| changed(b.speed, info.speed)) {
            smtc.SetPlaybackRate(info.speed)?;
        }
        // Told again only after a jump, a pause, a new speed or a new
        // length: otherwise the system's own count is right.
        let needs = match self.told_position {
            Some((at, since, was_pace)) => {
                #[allow(clippy::cast_possible_truncation, reason = "ms")]
                let expected = at + (since.elapsed().as_secs_f64() * 1_000.0 * was_pace) as i64;
                changed(was_pace, pace)
                    || before.is_some_and(|b| b.duration_ms != info.duration_ms)
                    || (info.position_ms - expected).abs() > DRIFT_MS
            }
            None => true,
        };
        if needs && info.duration_ms > 0 {
            timeline(smtc, info)?;
            self.told_position = Some((info.position_ms, Instant::now(), pace));
        }
        Ok(())
    }

    fn show_progress(&mut self, info: Option<&Info>) {
        let Some(taskbar) = &self.taskbar else {
            return;
        };
        let (state, value) = match info {
            None => (TBPF_NOPROGRESS, 0),
            Some(info) if info.waiting || info.duration_ms <= 0 => (TBPF_INDETERMINATE, 0),
            Some(info) => {
                let state = if info.playing {
                    TBPF_NORMAL
                } else {
                    TBPF_PAUSED
                };
                // Thousandths of the way through.
                let done = info.position_ms.clamp(0, info.duration_ms) * 1_000 / info.duration_ms;
                (state, u64::try_from(done).unwrap_or(0))
            }
        };
        if self.bar == (state, value) {
            return;
        }
        self.bar = (state, value);
        // SAFETY: calls on a taskbar object made on this thread, with this
        // process's window handle.
        unsafe {
            let _ = taskbar.SetProgressState(self.hwnd, state);
            if state == TBPF_NORMAL || state == TBPF_PAUSED {
                let _ = taskbar.SetProgressValue(self.hwnd, value, 1_000);
            }
        }
    }
}

/// Koi's application id: how Windows tells it from other programs. The
/// installer's Start menu shortcut carries the same id
/// (`packaging/windows/koi.iss`); Windows takes the name and icon in its
/// media card from that shortcut, and without one says "Unknown app".
const APP_ID: &str = "Koi.Koi";

/// Makes [`APP_ID`] this process's. A failure is logged, and the card says
/// "Unknown app".
pub(super) fn set_app_id() {
    use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;

    // SAFETY: sets this process's id from a valid string, before any
    // window exists.
    if let Err(error) = unsafe { SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(APP_ID)) } {
        tracing::warn!(%error, "media keys: couldn't give Koi its application id");
    }
}

/// Where the system's keys go: down the channel, waking the UI so it takes
/// them at once. Without the wake a key waited for the next frame, which a
/// paused or hidden window doesn't draw by itself.
#[derive(Clone)]
struct Keys {
    tx: mpsc::Sender<Key>,
    ctx: eframe::egui::Context,
}

impl Keys {
    fn send(&self, key: Key) {
        let _ = self.tx.send(key);
        self.ctx.request_repaint();
    }
}

/// The controls for the window, with the system's buttons and seek bar
/// reporting down `keys`.
fn smtc_for(hwnd: HWND, keys: Keys) -> windows::core::Result<SystemMediaTransportControls> {
    let interop = factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>()?;
    // SAFETY: `hwnd` is this process's own top-level window, alive as long
    // as the process.
    let smtc: SystemMediaTransportControls = unsafe { interop.GetForWindow(hwnd) }?;
    let buttons = keys.clone();
    smtc.ButtonPressed(
        &TypedEventHandler::new(
            move |_,
                  args: windows::core::Ref<
                '_,
                SystemMediaTransportControlsButtonPressedEventArgs,
            >| {
                if let Some(args) = args.as_ref() {
                    let key = match args.Button()? {
                        SystemMediaTransportControlsButton::Play => Some(Key::Play),
                        SystemMediaTransportControlsButton::Pause => Some(Key::Pause),
                        SystemMediaTransportControlsButton::Next => Some(Key::Next),
                        SystemMediaTransportControlsButton::Previous => Some(Key::Previous),
                        SystemMediaTransportControlsButton::Stop => Some(Key::Stop),
                        _ => None,
                    };
                    if let Some(key) = key {
                        buttons.send(key);
                    }
                }
                Ok(())
            },
        ),
    )?;
    smtc.PlaybackPositionChangeRequested(&TypedEventHandler::new(
        move |_, args: windows::core::Ref<'_, PlaybackPositionChangeRequestedEventArgs>| {
            if let Some(args) = args.as_ref() {
                keys.send(Key::Seek(
                    args.RequestedPlaybackPosition()?.duration / TICKS_PER_MS,
                ));
            }
            Ok(())
        },
    ))?;
    Ok(smtc)
}

/// The title, the line under it and the picture.
fn describe(smtc: &SystemMediaTransportControls, info: &Info) -> windows::core::Result<()> {
    let updater = smtc.DisplayUpdater()?;
    updater.SetType(MediaPlaybackType::Video)?;
    let video = updater.VideoProperties()?;
    video.SetTitle(&HSTRING::from(info.title.as_str()))?;
    video.SetSubtitle(&HSTRING::from(info.subtitle.as_str()))?;
    match info
        .art_url
        .as_deref()
        .and_then(|url| Uri::CreateUri(&HSTRING::from(url)).ok())
        .and_then(|uri| RandomAccessStreamReference::CreateFromUri(&uri).ok())
    {
        Some(art) => updater.SetThumbnail(&art)?,
        None => updater.SetThumbnail(None)?,
    }
    updater.Update()
}

/// Where in it, and how long it is: the card's own seek bar.
fn timeline(smtc: &SystemMediaTransportControls, info: &Info) -> windows::core::Result<()> {
    let span = |ms: i64| TimeSpan {
        duration: ms * TICKS_PER_MS,
    };
    let line = SystemMediaTransportControlsTimelineProperties::new()?;
    line.SetStartTime(span(0))?;
    line.SetMinSeekTime(span(0))?;
    line.SetEndTime(span(info.duration_ms))?;
    line.SetMaxSeekTime(span(info.duration_ms))?;
    line.SetPosition(span(info.position_ms.clamp(0, info.duration_ms)))?;
    smtc.UpdateTimelineProperties(&line)
}

/// Nothing plays: the controls close.
fn set_idle(smtc: &SystemMediaTransportControls) -> windows::core::Result<()> {
    smtc.SetPlaybackStatus(MediaPlaybackStatus::Closed)?;
    smtc.SetIsEnabled(false)
}
