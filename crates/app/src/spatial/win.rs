//! Windows: `SpatialAudioDeviceConfiguration` for the output the player
//! uses (the one chosen in Settings, else the default), on a thread in
//! COM's multithreaded apartment. Windows calls the change
//! handlers on threads of its own; they only nudge this one to ask again.

#![allow(
    unsafe_code,
    reason = "COM initialisation of the watcher's own thread, with its SAFETY note"
)]

use std::sync::{OnceLock, mpsc};

use eframe::egui;
use windows::Foundation::TypedEventHandler;
use windows::Media::Audio::SpatialAudioDeviceConfiguration;
use windows::Media::Devices::{AudioDeviceRole, MediaDevice};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::core::{GUID, HSTRING};

pub(super) fn start(ctx: egui::Context) {
    let spawned = std::thread::Builder::new()
        .name("spatial-sound".to_owned())
        .spawn(move || run(&ctx));
    if let Err(error) = spawned {
        tracing::warn!(%error, "spatial sound: couldn't start its thread");
    }
}

/// The thread: asks for the player's output's spatial sound, publishes it,
/// and waits for the output or its setting to change, until Windows stops
/// answering.
#[expect(
    clippy::disallowed_methods,
    reason = "the watcher's own thread: it waits for Windows to say something changed"
)]
fn run(ctx: &egui::Context) {
    // SAFETY: this thread's own COM initialisation, before any COM call on
    // it; it stays initialised for the thread's life.
    if let Err(error) = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok() {
        tracing::warn!(%error, "spatial sound: COM isn't available");
        return;
    }
    let (changed, wait) = mpsc::channel::<()>();
    // Kept for the thread's life: a new default output is asked about anew.
    let new_output = changed.clone();
    if let Err(error) =
        MediaDevice::DefaultAudioRenderDeviceChanged(&TypedEventHandler::new(move |_, _| {
            let _ = new_output.send(());
            Ok(())
        }))
    {
        tracing::debug!(%error, "spatial sound: no word of a new default output");
    }
    // Kept for the process: a new output chosen in Settings is asked about
    // anew.
    let _ = NUDGE.set(changed.clone());
    loop {
        // An output Windows can't say about (none at all, or one without
        // spatial sound settings) has none on; the next change is still
        // waited for, so the answer is never stuck.
        let (found, watched) = match config() {
            Ok(config) => {
                let setting = changed.clone();
                let token = config.ConfigurationChanged(&TypedEventHandler::new(move |_, _| {
                    let _ = setting.send(());
                    Ok(())
                }));
                (is_on(&config), Some((config, token)))
            }
            Err(error) => {
                tracing::debug!(%error, "spatial sound: Windows didn't say");
                (false, None)
            }
        };
        if super::publish(found) {
            tracing::info!(on = found, "spatial sound: Windows says");
            ctx.request_repaint();
        }
        if wait.recv().is_err() {
            return;
        }
        // Several at once (a switch of output says both): asked once.
        while wait.try_recv().is_ok() {}
        if let Some((config, Ok(token))) = watched {
            let _ = config.RemoveConfigurationChanged(token);
        }
    }
}

/// The thread's nudge, once it runs.
static NUDGE: OnceLock<mpsc::Sender<()>> = OnceLock::new();

/// Asks the thread to look again: the player's output changed.
pub(super) fn nudge() {
    if let Some(nudge) = NUDGE.get() {
        let _ = nudge.send(());
    }
}

/// Windows' interface class for sound outputs: with an output's endpoint
/// id, it makes the device id that spatial sound is asked about by.
const RENDER_CLASS: &str = "{e6327cad-dcec-4949-ae8a-991e976a79d2}";

/// The spatial sound settings of the output the player plays on: the one
/// chosen in Settings (mpv names it `wasapi/` and its endpoint id), else
/// the default.
fn config() -> windows::core::Result<SpatialAudioDeviceConfiguration> {
    let output = super::output();
    let id = match output.strip_prefix("wasapi/") {
        Some(endpoint) => HSTRING::from(format!(r"\\?\SWD#MMDEVAPI#{endpoint}#{RENDER_CLASS}")),
        None => MediaDevice::GetDefaultAudioRenderId(AudioDeviceRole::Default)?,
    };
    SpatialAudioDeviceConfiguration::GetForDeviceId(&id)
}

/// Whether a spatial sound format is on. Windows has no yes or no for it:
/// it gives the active format's GUID, as text, which is empty or the zero
/// GUID (by Windows' version) when none is. Read as a GUID, not compared
/// as text; text that isn't one is still some format, so on.
fn is_on(config: &SpatialAudioDeviceConfiguration) -> bool {
    let Ok(active) = config.ActiveSpatialAudioFormat() else {
        return false;
    };
    let text = active.to_string_lossy();
    let text = text.trim_matches(|c| c == '{' || c == '}');
    if text.is_empty() {
        return false;
    }
    tracing::debug!(format = text, "spatial sound: the active format");
    GUID::try_from(text).map_or(true, |format| format != GUID::zeroed())
}
