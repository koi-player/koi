//! The server's timestamps: ISO 8601 in UTC, e.g.
//! `2026-11-27T22:54:12.7691920Z` (.NET writes seven fractional digits).
//! SyncPlay schedules by them (features/0010), so they are read to the
//! millisecond, as Unix milliseconds. No date library: the calendar maths
//! is a dozen lines (Howard Hinnant's `days_from_civil`).

/// Unix milliseconds on the server's clock.
pub type UnixMs = i64;

/// Ticks (the server's unit of time, 100 ns) per millisecond.
pub const TICKS_PER_MS: i64 = 10_000;

/// Milliseconds from the server's ticks.
pub fn ticks_to_ms(ticks: i64) -> i64 {
    ticks / TICKS_PER_MS
}

/// The server's ticks from milliseconds.
pub fn ms_to_ticks(ms: i64) -> i64 {
    ms * TICKS_PER_MS
}

/// Seconds from the server's ticks.
#[allow(
    clippy::cast_precision_loss,
    reason = "ticks below 2^53 (28 years) are exact"
)]
pub fn ticks_to_seconds(ticks: i64) -> f64 {
    ticks as f64 / (TICKS_PER_MS as f64 * 1000.0)
}

/// A length in whole minutes, to the nearest one — the same on every
/// screen ("43m" for 42 m 40 s).
pub fn ticks_to_minutes(ticks: i64) -> u32 {
    let minutes = (ticks.max(0) + ms_to_ticks(30_000)) / ms_to_ticks(60_000);
    u32::try_from(minutes).unwrap_or(u32::MAX)
}

/// Reads `YYYY-MM-DDTHH:MM:SS[.fraction][Z|±HH:MM]`. A time without a zone
/// is taken as UTC, as the server means it.
pub fn parse_utc(text: &str) -> Option<UnixMs> {
    let text = text.trim();
    let (date, rest) = text.split_once('T')?;
    let mut date = date.splitn(3, '-');
    let year: i64 = date.next()?.parse().ok()?;
    let month: i64 = date.next()?.parse().ok()?;
    let day: i64 = date.next()?.parse().ok()?;

    // The zone: `Z`, `+HH:MM`, `-HH:MM`, or none.
    let (clock, offset_minutes) = if let Some(clock) = rest.strip_suffix('Z') {
        (clock, 0)
    } else if let Some(at) = rest.rfind(['+', '-']) {
        let (clock, zone) = rest.split_at(at);
        let sign = if zone.starts_with('-') { -1 } else { 1 };
        let (hours, minutes) = zone.get(1..)?.split_once(':')?;
        let minutes: i64 = hours.parse::<i64>().ok()? * 60 + minutes.parse::<i64>().ok()?;
        (clock, sign * minutes)
    } else {
        (rest, 0)
    };

    let (hms, fraction) = clock.split_once('.').unwrap_or((clock, ""));
    let mut hms = hms.splitn(3, ':');
    let hour: i64 = hms.next()?.parse().ok()?;
    let minute: i64 = hms.next()?.parse().ok()?;
    let second: i64 = hms.next()?.parse().ok()?;
    // Milliseconds: the first three fractional digits, padded.
    let millis: i64 = if fraction.is_empty() {
        0
    } else {
        if !fraction.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        format!("{fraction:0<3}").get(..3)?.parse().ok()?
    };

    let valid = (1..=12).contains(&month)
        && (1..=31).contains(&day)
        && (0..24).contains(&hour)
        && (0..60).contains(&minute)
        && (0..61).contains(&second);
    if !valid {
        return None;
    }
    let days = days_from_civil(year, month, day);
    let seconds = days * 86_400 + hour * 3_600 + minute * 60 + second - offset_minutes * 60;
    Some(seconds * 1_000 + millis)
}

/// Writes `ms` as `YYYY-MM-DDTHH:MM:SS.mmmZ`, which the server reads.
pub fn format_utc(ms: UnixMs) -> String {
    let seconds = ms.div_euclid(1_000);
    let millis = ms.rem_euclid(1_000);
    let days = seconds.div_euclid(86_400);
    let in_day = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{millis:03}Z",
        in_day / 3_600,
        in_day % 3_600 / 60,
        in_day % 60
    )
}

/// Days since 1970-01-01 of a proleptic Gregorian date.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let day_of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// The date of a day number from [`days_from_civil`].
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let mp = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One rounding for every screen: 42 m 40 s is 43 minutes everywhere.
    #[test]
    fn lengths_round_to_the_nearest_minute() {
        let ticks = |seconds: i64| ms_to_ticks(seconds * 1000);
        assert_eq!(ticks_to_minutes(ticks(42 * 60 + 40)), 43);
        assert_eq!(ticks_to_minutes(ticks(42 * 60 + 29)), 42);
        assert_eq!(ticks_to_minutes(-1), 0);
        assert!((ticks_to_seconds(ticks(90)) - 90.0).abs() < f64::EPSILON);
    }

    #[test]
    fn server_timestamps_read_to_the_millisecond() {
        // 2026-11-27T22:54:12.769Z, checked against `date -u -d @1795820052`.
        let ms = 1_795_820_052_769;
        assert_eq!(parse_utc("2026-11-27T22:54:12.7691920Z"), Some(ms));
        assert_eq!(parse_utc("2026-11-27T22:54:12.769Z"), Some(ms));
        assert_eq!(parse_utc("2026-11-27T23:54:12.769+01:00"), Some(ms));
        assert_eq!(parse_utc("2026-11-27T22:54:12.7"), Some(ms - 69));
        assert_eq!(parse_utc("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_utc("0001-01-01T00:00:00Z").map(|m| m < 0), Some(true));
        assert_eq!(parse_utc("yesterday"), None);
        assert_eq!(parse_utc("2026-13-01T00:00:00Z"), None);
    }
}
