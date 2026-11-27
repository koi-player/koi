//! What the operating system says about see-through surfaces, which the
//! glass follows (docs/17 §17.4, "what is not there at all"):
//!
//! - **Transparency effects off** (Windows: Settings → Personalisation →
//!   Colours, or Accessibility → Visual effects): the standard glass is
//!   frosted, whatever the app's own setting. This is what Apple's Reduce
//!   Transparency does to Liquid Glass — "frostier, obscuring more of the
//!   content behind it" (WWDC25 219) — not no glass at all.
//! - **A contrast theme on** (Accessibility → Contrast themes): glass is
//!   drawn flat, as plain shapes with a border — Apple's Increase Contrast
//!   makes glass "predominantly black or white, with a contrasting border".
//!
//! Read once, before the first frame ([`refresh`]); a change made while the
//! app is running is picked up the next time it starts. `glass_ignores_system
//! = true` in the config file switches both off.

use std::sync::atomic::{AtomicBool, Ordering};

/// As last read. Start as "see-through, no contrast theme" — which is also
/// what a test, which never asks the system, runs with.
static TRANSPARENCY: AtomicBool = AtomicBool::new(true);
static CONTRAST: AtomicBool = AtomicBool::new(false);

/// Whether the system has see-through surfaces switched on.
#[must_use]
pub(crate) fn transparency() -> bool {
    TRANSPARENCY.load(Ordering::Relaxed)
}

/// Whether the system is using a contrast theme.
#[must_use]
pub(crate) fn contrast() -> bool {
    CONTRAST.load(Ordering::Relaxed)
}

/// Reads the system's settings and remembers them — or, if `follow` is
/// false, remembers that nothing is asked of the glass.
///
/// Two calls into the OS: make them before the first frame, never from the
/// UI thread mid-frame (ADR-0006).
pub(crate) fn refresh(follow: bool) {
    let (transparency, contrast) = if follow {
        (
            os::transparency_enabled().unwrap_or(true),
            os::contrast_theme().unwrap_or(false),
        )
    } else {
        (true, false)
    };
    TRANSPARENCY.store(transparency, Ordering::Relaxed);
    CONTRAST.store(contrast, Ordering::Relaxed);
    if !transparency || contrast {
        tracing::info!(
            transparency,
            contrast,
            "glass follows the system: frosted without transparency, flat with a contrast theme"
        );
    }
}

#[cfg(windows)]
mod os {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
    use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETHIGHCONTRAST, SystemParametersInfoW};

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Windows' "Transparency effects" switch. It has no API of its own;
    /// this registry value is where Windows keeps it, and what other
    /// programs read. `None` if it is not there.
    #[allow(
        unsafe_code,
        reason = "one Win32 registry read with no safe wrapper in our dependency \
                  set; the same scoped exception as the motion policy's query \
                  (ADR-0008), recorded in ADR-0010"
    )]
    pub(super) fn transparency_enabled() -> Option<bool> {
        let key = wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
        let name = wide("EnableTransparency");
        let mut value: u32 = 1;
        let mut size = u32::try_from(size_of::<u32>()).ok()?;
        // SAFETY: `key` and `name` are NUL-terminated UTF-16 that outlive
        // the call; `value` is a live `u32` and `size` says so, which is
        // what `RRF_RT_REG_DWORD` writes; the call keeps no pointer.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_DWORD,
                std::ptr::null_mut(),
                (&raw mut value).cast(),
                &raw mut size,
            )
        };
        (status == 0).then_some(value != 0)
    }

    /// Whether a contrast theme is on — the parameter browsers read to
    /// answer `forced-colors`. `None` if the call fails.
    #[allow(
        unsafe_code,
        reason = "one Win32 query with no safe wrapper in our dependency set; \
                  the same scoped exception as the motion policy's query \
                  (ADR-0008), recorded in ADR-0010"
    )]
    pub(super) fn contrast_theme() -> Option<bool> {
        let size = u32::try_from(size_of::<HIGHCONTRASTW>()).ok()?;
        let mut answer = HIGHCONTRASTW {
            cbSize: size,
            dwFlags: 0,
            lpszDefaultScheme: std::ptr::null_mut(),
        };
        // SAFETY: `SPI_GETHIGHCONTRAST` fills in a `HIGHCONTRASTW` whose
        // `cbSize` is set, through `pvParam`; `answer` is one, live for the
        // call. The scheme name it points to is Windows' own and is not
        // read here.
        let ok = unsafe {
            SystemParametersInfoW(SPI_GETHIGHCONTRAST, size, (&raw mut answer).cast(), 0)
        };
        (ok != 0).then_some(answer.dwFlags & HCF_HIGHCONTRASTON != 0)
    }
}

#[cfg(not(windows))]
mod os {
    /// Other platforms get their own readers at M4; until then, nothing is
    /// asked of the glass.
    pub(super) fn transparency_enabled() -> Option<bool> {
        None
    }

    pub(super) fn contrast_theme() -> Option<bool> {
        None
    }
}
