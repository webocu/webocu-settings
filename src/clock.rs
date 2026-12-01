//! The time at the top of the rail and the date at its foot, in the web panel's formats
//! (settings.js formatTime, formatDate; by default "24h": 14:05 and "wday": Sunday). The TV's UTC offset comes from its system service when
//! the app can read it (a jailed app may not see the zone file); otherwise from localtime_r.

use crate::strings::nth;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Parts {
    pub year: i64,
    pub month: u32, // 0..11
    pub day: u32,
    pub weekday: u32, // 0 = Sunday
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

/// Civil date of a count of days since 1970-01-01 (Howard Hinnant's algorithm).
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m - 1, d)
}

/// The wall clock `secs` after the epoch, `offset_min` minutes east of UTC.
pub fn parts_at(secs: i64, offset_min: i32) -> Parts {
    let t = secs + offset_min as i64 * 60;
    let days = t.div_euclid(86_400);
    let rem = t.rem_euclid(86_400);
    let (year, month, day) = civil(days);
    Parts {
        year,
        month,
        day,
        weekday: (days + 4).rem_euclid(7) as u32,
        hour: (rem / 3600) as u32,
        minute: (rem % 3600 / 60) as u32,
        second: (rem % 60) as u32,
    }
}

fn utc_now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Milliseconds until the wall clock's next second (when the bands may change).
pub fn ms_to_next_second() -> i32 {
    let ms = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.subsec_millis()).unwrap_or(0);
    1000 - ms as i32
}

/// The offset localtime_r reports for now, in minutes east of UTC.
pub fn libc_offset() -> i32 {
    unsafe {
        let t = utc_now() as libc::time_t;
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&t, &mut tm).is_null() {
            return 0;
        }
        (tm.tm_gmtoff / 60) as i32
    }
}

pub fn now(offset_min: Option<i32>) -> Parts {
    parts_at(utc_now(), offset_min.unwrap_or_else(libc_offset))
}

/// The time in a format of Settings -> Clock (settings.js formatTime): "24h" 09:05, "24hn" 9:05,
/// "12h" 9:05 AM; "off" is no text.
pub fn time_text(p: &Parts, format: &str) -> String {
    match format {
        "off" => String::new(),
        "24hn" => format!("{}:{:02}", p.hour, p.minute),
        "12h" => {
            let h = if p.hour.is_multiple_of(12) { 12 } else { p.hour % 12 };
            format!("{h}:{:02} {}", p.minute, if p.hour < 12 { "AM" } else { "PM" })
        }
        _ => format!("{:02}:{:02}", p.hour, p.minute),
    }
}

/// The date in a format of Settings -> Clock (settings.js formatDate), with the language's names.
pub fn date_text(p: &Parts, format: &str) -> String {
    let (d, m, y) = (p.day, p.month as usize, p.year);
    let mon = || nth("months.short", m);
    let wd = || nth("days.short", p.weekday as usize);
    match format {
        "off" => String::new(),
        "wday" => nth("days.long", p.weekday as usize),
        "mdy" => format!("{:02}/{d:02}/{y}", m + 1),
        "ymd" => format!("{y}-{:02}-{d:02}", m + 1),
        "dmon" => format!("{d} {}", mon()),
        "dmonwd" => format!("{d} {}, {}", mon(), wd()),
        "dm" => format!("{d:02}.{:02}", m + 1),
        "wdaydm" => format!("{}, {d} {}", wd(), mon()),
        "wdaynum" => format!("{} {d:02}.{:02}", wd(), m + 1),
        "dlong" => format!("{d} {}", nth("months.long", m)),
        _ => format!("{d:02}.{:02}.{y}", m + 1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_moments() {
        // 2026-11-30 12:34:56 UTC is a Monday.
        let p = parts_at(1_796_042_096, 0);
        assert_eq!((p.year, p.month, p.day, p.weekday), (2026, 10, 30, 1));
        assert_eq!((p.hour, p.minute, p.second), (12, 34, 56));
        assert_eq!(time_text(&p, "24h"), "12:34");
        assert_eq!(date_text(&p, "dmonwd"), "30 Nov, Mon");
        // +3 h crosses nothing; -13 h goes back a day.
        assert_eq!(time_text(&parts_at(1_796_042_096, 180), "24h"), "15:34");
        assert_eq!(date_text(&parts_at(1_796_042_096, -780), "dmonwd"), "29 Nov, Sun");
        // The epoch and a leap day.
        assert_eq!(date_text(&parts_at(0, 0), "dmonwd"), "1 Jan, Thu");
        assert_eq!(date_text(&parts_at(951_782_400, 0), "dmonwd"), "29 Feb, Tue");
    }

    #[test]
    fn every_format() {
        crate::strings::set_language("en");
        let p = parts_at(1_796_042_096 - 12 * 3600 + 9 * 3600 - 29 * 60, 0); // Mon 30 Nov 2026 09:05
        let t: Vec<String> = ["24h", "24hn", "12h", "off"].iter().map(|f| time_text(&p, f)).collect();
        assert_eq!(t, ["09:05", "9:05", "9:05 AM", ""]);
        let d: Vec<String> = crate::prefs::DATE_FORMATS.iter().map(|f| date_text(&p, f)).collect();
        assert_eq!(
            d,
            [
                "",
                "Monday",
                "30.11.2026",
                "11/30/2026",
                "2026-11-30",
                "30 Nov",
                "30 Nov, Mon",
                "30.11",
                "Mon, 30 Nov",
                "Mon 30.11",
                "30 November"
            ]
        );
        assert_eq!(time_text(&parts_at(0, 13 * 60), "12h"), "1:00 PM");
        assert_eq!(time_text(&parts_at(0, 0), "12h"), "12:00 AM");
    }

    #[test]
    fn leading_zeroes() {
        let p = parts_at(3_600 * 9 + 60 * 5, 0);
        assert_eq!(time_text(&p, "24h"), "09:05");
    }
}
