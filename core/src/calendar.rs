//! Proleptic Gregorian calendar arithmetic, in days since 1970-01-01.
//!
//! The standard library has no calendar, and the core needs only two
//! conversions: an instant git reports into a date and time
//! (`Approved-at`, a decision entry's `date` and filename), and a decision
//! entry's `date` back into an instant, to check it against the filename.
//! Howard Hinnant's algorithms, exact for every date with a four-digit year.
//!
//! It also writes and reads the two times a test plan's results compare: a test plan's
//! `Approved-time` (`test-plan.md` §5) and a JUnit report's `timestamp`
//! (`test-results.md` §2.5).

/// Days since 1970-01-01 → (year, month, day).
pub fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097); // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11], March-based
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32; // [1, 12]
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// (year, month, day) → days since 1970-01-01, or `None` for a day that does
/// not exist (`2026-02-30`, month 13).
pub fn days_from_civil(year: i64, month: u32, day: u32) -> Option<i64> {
    if !(1..=12).contains(&month) || day == 0 {
        return None;
    }
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400); // [0, 399]
    let mp = i64::from(if month > 2 { month - 3 } else { month + 9 }); // [0, 11]
    let doy = (153 * mp + 2) / 5 + i64::from(day) - 1; // [0, 365]
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy; // [0, 146096]
    let days = era * 146_097 + doe - 719_468;
    // A day past the end of its month lands in the next one.
    (civil_from_days(days) == (year, month, day)).then_some(days)
}

/// Seconds since the epoch → `YYYY-MM-DDThh:mm:ssZ`, in UTC: an `Approved-time` value.
pub fn utc_time(seconds: i64) -> String {
    let (year, month, day) = civil_from_days(seconds.div_euclid(86_400));
    let of_day = seconds.rem_euclid(86_400);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        of_day / 3600,
        of_day / 60 % 60,
        of_day % 60
    )
}

/// `YYYY-MM-DDThh:mm:ssZ`, exactly as [`utc_time`] writes it → seconds since the epoch.
/// `None` for any other form, and for a day or a time that does not exist.
pub fn parse_utc_time(value: &str) -> Option<i64> {
    let stamp = value.strip_suffix('Z')?;
    (stamp.len() == 19).then_some(())?;
    parse_timestamp(value).ok()
}

/// Why a JUnit `timestamp` gives no time (`test-results.md` §2.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimestampProblem {
    /// A date and a time of day, and no zone: local time of an unknown place.
    NoZone,
    /// Not a date and a time of the form §2.5 reads.
    Malformed,
}

/// A JUnit `timestamp` → seconds since the epoch, in UTC, a fraction of a second cut
/// off (`test-results.md` §2.5): `YYYY-MM-DDThh:mm:ss`, an optional `.` and digits,
/// then `Z` or `±hh:mm`. A value with no zone is [`TimestampProblem::NoZone`]: no zone
/// is ever assumed.
pub fn parse_timestamp(value: &str) -> Result<i64, TimestampProblem> {
    use TimestampProblem::{Malformed, NoZone};
    let bytes = value.as_bytes();
    if bytes.len() < 19 || !value.is_ascii() {
        return Err(Malformed);
    }
    let digits = |range: std::ops::Range<usize>| -> Result<u32, TimestampProblem> {
        let part = &value[range];
        if part.bytes().all(|b| b.is_ascii_digit()) {
            part.parse().map_err(|_| Malformed)
        } else {
            Err(Malformed)
        }
    };
    if bytes[4] != b'-' || bytes[7] != b'-' || bytes[10] != b'T' {
        return Err(Malformed);
    }
    if bytes[13] != b':' || bytes[16] != b':' {
        return Err(Malformed);
    }
    let (year, month, day) = (digits(0..4)?, digits(5..7)?, digits(8..10)?);
    let (hour, minute, second) = (digits(11..13)?, digits(14..16)?, digits(17..19)?);
    if hour > 23 || minute > 59 || second > 59 {
        return Err(Malformed);
    }
    let days = days_from_civil(i64::from(year), month, day).ok_or(Malformed)?;
    let mut rest = &value[19..];
    if let Some(fraction) = rest.strip_prefix('.') {
        let length = fraction.bytes().take_while(u8::is_ascii_digit).count();
        if length == 0 {
            return Err(Malformed);
        }
        rest = &fraction[length..];
    }
    let offset = match rest.as_bytes() {
        [] => return Err(NoZone),
        [b'Z'] => 0,
        [sign @ (b'+' | b'-'), _, _, b':', _, _] => {
            let hours = digits(value.len() - 5..value.len() - 3)?;
            let minutes = digits(value.len() - 2..value.len())?;
            if hours > 23 || minutes > 59 {
                return Err(Malformed);
            }
            let minutes = i64::from(hours * 60 + minutes);
            if *sign == b'-' { -minutes } else { minutes }
        }
        _ => return Err(Malformed),
    };
    let local = days * 86_400 + i64::from(hour * 3600 + minute * 60 + second);
    Ok(local - offset * 60)
}

#[cfg(test)]
mod tests {
    use super::{
        TimestampProblem, civil_from_days, days_from_civil, parse_timestamp, parse_utc_time,
        utc_time,
    };

    #[test]
    fn a_utc_time_is_written_and_read_back() {
        for seconds in [0, 1_798_194_612, 1_798_243_199, -1] {
            assert_eq!(parse_utc_time(&utc_time(seconds)), Some(seconds));
        }
        assert_eq!(utc_time(1_798_194_612), "2026-12-25T10:30:12Z");
        for other in [
            "2026-12-25T10:30:12.000Z",
            "2026-12-25T10:30:12+00:00",
            "2026-12-25T10:30:12",
            "2026-12-25 10:30:12Z",
            "2026-02-30T10:30:12Z",
            "2026-12-25T24:00:00Z",
            "",
        ] {
            assert_eq!(parse_utc_time(other), None, "{other}");
        }
    }

    #[test]
    fn a_timestamp_is_read_in_utc_with_its_fraction_cut_off() {
        let at = parse_utc_time("2026-12-21T09:50:20Z").unwrap();
        assert_eq!(parse_timestamp("2026-12-21T09:50:20.338Z"), Ok(at));
        assert_eq!(parse_timestamp("2026-12-21T09:50:20.999Z"), Ok(at));
        assert_eq!(parse_timestamp("2026-12-21T11:50:20+02:00"), Ok(at));
        assert_eq!(parse_timestamp("2026-12-21T04:20:20.5-05:30"), Ok(at));
        assert_eq!(
            parse_timestamp("2026-12-21T09:50:20"),
            Err(TimestampProblem::NoZone)
        );
        assert_eq!(
            parse_timestamp("2026-12-21T09:50:20.338"),
            Err(TimestampProblem::NoZone)
        );
        for bad in [
            "",
            "yesterday",
            "2026-12-21",
            "2026-12-21 09:50:20Z",
            "2026-12-21T09:50:20.Z",
            "2026-12-21T09:50:20+0200",
            "2026-12-21T09:50:20 UTC",
            "2026-13-21T09:50:20Z",
            "2026-12-21T09:60:20Z",
            "2026-12-21T09:50:20+24:00",
        ] {
            assert_eq!(
                parse_timestamp(bad),
                Err(TimestampProblem::Malformed),
                "{bad}"
            );
        }
    }

    #[test]
    fn the_two_conversions_are_inverse() {
        for days in -800_000..800_000 {
            let (year, month, day) = civil_from_days(days);
            assert_eq!(days_from_civil(year, month, day), Some(days), "day {days}");
        }
    }

    #[test]
    fn days_that_do_not_exist_are_none() {
        for (year, month, day) in [
            (2026, 2, 29),
            (2100, 2, 29),
            (2026, 4, 31),
            (2026, 13, 1),
            (2026, 0, 1),
            (2026, 1, 0),
        ] {
            assert_eq!(
                days_from_civil(year, month, day),
                None,
                "{year}-{month}-{day}"
            );
        }
        assert!(days_from_civil(2024, 2, 29).is_some());
        assert!(days_from_civil(2000, 2, 29).is_some());
        assert_eq!(days_from_civil(1970, 1, 1), Some(0));
    }
}
