//! The time of day on this computer, for "Ends at 21:47" in the player.
//! The standard library only knows UTC, so this asks the operating system
//! (Windows: `GetLocalTime`; elsewhere: `localtime_r`).

/// Seconds since local midnight, now; `None` if the system can't say.
#[must_use]
pub fn seconds_of_day() -> Option<u32> {
    now()
}

/// The time `after` seconds from now, as `"21:47"` (24-hour), or `None` if
/// the system can't say what time it is.
#[must_use]
pub fn ends_at(after: f64) -> Option<String> {
    let now = seconds_of_day()?;
    let day = 24 * 3600_u32;
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a duration of hours, not below 0"
    )]
    let ahead = after.max(0.0).round() as u32 % day;
    let at = (now + ahead) % day;
    Some(format!("{:02}:{:02}", at / 3600, at % 3600 / 60))
}

#[cfg(windows)]
#[allow(
    unsafe_code,
    clippy::unnecessary_wraps,
    reason = "one OS call, with a struct it fills in: GetLocalTime has no failure case; the Option is the other systems'"
)]
fn now() -> Option<u32> {
    use windows_sys::Win32::Foundation::SYSTEMTIME;
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    let mut time = SYSTEMTIME {
        wYear: 0,
        wMonth: 0,
        wDayOfWeek: 0,
        wDay: 0,
        wHour: 0,
        wMinute: 0,
        wSecond: 0,
        wMilliseconds: 0,
    };
    // SAFETY: `time` is a valid, writable SYSTEMTIME that lives through the
    // call; GetLocalTime only writes to it.
    unsafe { GetLocalTime(&raw mut time) };
    Some(u32::from(time.wHour) * 3600 + u32::from(time.wMinute) * 60 + u32::from(time.wSecond))
}

#[cfg(unix)]
#[allow(unsafe_code, reason = "one libc call, with a struct it fills in")]
fn now() -> Option<u32> {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    let stamp = libc::time_t::try_from(seconds.as_secs()).ok()?;
    // SAFETY: an all-zero `tm` is a valid value of the type (plain numbers,
    // and on some systems a null zone pointer), and `localtime_r` writes
    // only to the `tm` it is given.
    let local = unsafe {
        let mut local: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&raw const stamp, &raw mut local).is_null() {
            return None;
        }
        local
    };
    u32::try_from(local.tm_hour * 3600 + local.tm_min * 60 + local.tm_sec).ok()
}

#[cfg(not(any(windows, unix)))]
fn now() -> Option<u32> {
    None
}
