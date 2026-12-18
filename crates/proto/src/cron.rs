//! Schedules of five cron fields, read in UTC: minute, hour, day of the month, month, day of the week (0 or 7 is Sunday).
//! Numbers only, with `*`, lists, ranges and steps; no names like MON and no @daily. As in classic cron, a day counts
//! when it fits both day fields, except when both are restricted (neither starts with `*`): then one of them is enough.

/// One schedule as sets of bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Schedule {
    minutes: u64,
    hours: u64,
    days: u64,
    months: u64,
    weekdays: u64,
    any_day: bool,
    any_weekday: bool,
}

impl Schedule {
    pub fn parse(text: &str) -> Option<Self> {
        let fields: Vec<&str> = text.split_ascii_whitespace().collect();
        let [minute, hour, day, month, weekday] = fields[..] else { return None };
        let weekdays = field(weekday, 0, 7)?;
        Some(Self {
            minutes: field(minute, 0, 59)?,
            hours: field(hour, 0, 23)?,
            days: field(day, 1, 31)?,
            months: field(month, 1, 12)?,
            weekdays: (weekdays | weekdays >> 7) & 0x7f,
            any_day: day.starts_with('*'),
            any_weekday: weekday.starts_with('*'),
        })
    }

    /// Whether it runs in this minute, counted from 1970 in UTC.
    pub fn matches(&self, minute: i64) -> bool {
        let time = minute.rem_euclid(1440);
        has(self.hours, time / 60) && has(self.minutes, time % 60) && self.on(minute.div_euclid(1440))
    }

    fn on(&self, day: i64) -> bool {
        let (month, date) = civil(day);
        // 1970-01-01 was a Thursday.
        let (by_date, by_weekday) = (has(self.days, date), has(self.weekdays, (day + 4).rem_euclid(7)));
        has(self.months, month) && if self.any_day || self.any_weekday { by_date && by_weekday } else { by_date || by_weekday }
    }

    /// The first minute after `minute` that it runs in. None when that is more than five years away, like on February 30.
    pub fn next(&self, minute: i64) -> Option<i64> {
        let first = minute + 1;
        let start = first.div_euclid(1440);
        (start..start + 5 * 366).filter(|day| self.on(*day)).find_map(|day| {
            let times = (0..1440).filter(|t| has(self.hours, t / 60) && has(self.minutes, t % 60));
            times.map(|t| day * 1440 + t).find(|m| *m >= first)
        })
    }
}

fn has(set: u64, n: i64) -> bool {
    set >> n & 1 == 1
}

/// `*`, `5`, `1-5`, `*/15`, `10-50/20` or `5/15` (from 5 to the end), as a list with commas.
fn field(text: &str, min: u32, max: u32) -> Option<u64> {
    let mut set = 0;
    for item in text.split(',') {
        let (range, step) = match item.split_once('/') {
            Some((range, step)) => (range, Some(number(step)?)),
            None => (item, None),
        };
        let (low, high) = match range.split_once('-') {
            _ if range == "*" => (min, max),
            Some((low, high)) => (number(low)?, number(high)?),
            None => (number(range)?, if step.is_some() { max } else { number(range)? }),
        };
        let step = step.unwrap_or(1);
        if low < min || high > max || low > high || step == 0 || step > max {
            return None;
        }
        set |= (low..=high).step_by(step as usize).fold(0, |s, n| s | 1 << n);
    }
    Some(set)
}

fn number(text: &str) -> Option<u32> {
    (1..=2).contains(&text.len()).then_some(())?;
    text.bytes().all(|b| b.is_ascii_digit()).then(|| text.parse().ok())?
}

fn civil(day: i64) -> (i64, i64) {
    let (_, month, day) = ymd(day);
    (month, day)
}

/// Year, month and day of the month of a day counted from 1970, after Howard Hinnant's `civil_from_days`.
pub fn ymd(day: i64) -> (i64, i64, i64) {
    let z = day + 719_468;
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (z.div_euclid(146_097) * 400 + yoe + i64::from(month <= 2), month, doy - (153 * mp + 2) / 5 + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Minutes since 1970 of a time in UTC, the other way round than `civil`.
    fn at(y: i64, m: i64, d: i64, h: i64, mi: i64) -> i64 {
        let y = if m <= 2 { y - 1 } else { y };
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let doy = (153 * if m > 2 { m - 3 } else { m + 9 } + 2) / 5 + d - 1;
        let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
        (days * 24 + h) * 60 + mi
    }

    fn runs(text: &str, minute: i64) -> bool {
        Schedule::parse(text).unwrap().matches(minute)
    }

    #[test]
    fn reads_the_calendar_right() {
        assert_eq!(at(1970, 1, 1, 0, 0), 0);
        assert_eq!(at(2026, 12, 18, 0, 0), 1_797_552_000 / 60, "a Friday");
        for day in [0, 59, 790, 11_016, 11_017, 20_805, 47_541] {
            let (m, d) = civil(day);
            let y = (1970..2200).find(|y| at(*y, m, d, 0, 0) == day * 1440);
            assert!(y.is_some(), "day {day} is {m}/{d}");
        }
        assert_eq!(civil(at(2028, 2, 29, 0, 0) / 1440), (2, 29));
        for (y, m, d) in [(1970, 1, 1), (2026, 12, 19), (2027, 1, 1), (2027, 2, 28), (2028, 2, 29), (2100, 3, 1)] {
            assert_eq!(ymd(at(y, m, d, 0, 0) / 1440), (y, m, d));
        }
    }

    #[test]
    fn takes_stars_lists_ranges_and_steps() {
        let friday = at(2026, 12, 18, 10, 0);
        assert!(runs("* * * * *", friday) && runs("* * * * *", friday + 7));
        for (text, minutes) in [
            ("*/15 * * * *", vec![0, 15, 30, 45]),
            ("5,7,9 * * * *", vec![5, 7, 9]),
            ("1-10/3 * * * *", vec![1, 4, 7, 10]),
            ("50/5 * * * *", vec![50, 55]),
            ("0-4,58-59 * * * *", vec![0, 1, 2, 3, 4, 58, 59]),
        ] {
            let found: Vec<i64> = (0..60).filter(|m| runs(text, friday + m)).collect();
            assert_eq!(found, minutes, "{text}");
        }
        assert!(runs("0 10 18 12 5", friday) && !runs("0 11 18 12 5", friday) && !runs("0 10 18 11 *", friday));
        assert!(runs("0 10 * * 5", friday) && runs("0 10 * * 1-5", friday) && !runs("0 10 * * 0,6", friday));
        assert!(runs("0 0 * * 0", at(2026, 12, 20, 0, 0)) && runs("0 0 * * 7", at(2026, 12, 20, 0, 0)), "Sunday is 0 and 7");
    }

    #[test]
    fn two_restricted_day_fields_mean_either_of_them() {
        // The 13th or a Friday.
        let s = "0 0 13 * 5";
        assert!(runs(s, at(2026, 12, 18, 0, 0)), "a Friday");
        assert!(runs(s, at(2026, 12, 13, 0, 0)), "a Sunday the 13th");
        assert!(!runs(s, at(2026, 12, 14, 0, 0)));
        // A star in front makes it both: odd days that are Fridays.
        assert!(!runs("0 0 */2 * 5", at(2026, 12, 18, 0, 0)) && runs("0 0 */2 * 5", at(2026, 12, 11, 0, 0)));
        assert!(runs("0 0 13 * *", at(2026, 12, 13, 0, 0)) && !runs("0 0 13 * *", at(2026, 12, 18, 0, 0)));
    }

    #[test]
    fn finds_the_next_run() {
        let now = at(2026, 12, 18, 10, 7);
        let next = |text: &str| Schedule::parse(text).unwrap().next(now);
        assert_eq!(next("* * * * *"), Some(now + 1));
        assert_eq!(next("7 10 * * *"), Some(at(2026, 12, 19, 10, 7)), "never the minute itself");
        assert_eq!(next("0 3 * * *"), Some(at(2026, 12, 19, 3, 0)));
        assert_eq!(next("30 23 31 12 *"), Some(at(2026, 12, 31, 23, 30)));
        assert_eq!(next("0 0 1 1 *"), Some(at(2027, 1, 1, 0, 0)));
        assert_eq!(next("0 0 29 2 *"), Some(at(2028, 2, 29, 0, 0)));
        assert_eq!(next("0 0 31 2 *"), None, "February 30 never comes");
        assert_eq!(next("0 0 31 4,6 *"), None);
    }

    #[test]
    fn refuses_anything_else() {
        for text in [
            "", "* * * *", "* * * * * *", "60 * * * *", "* 24 * * *", "* * 0 * *", "* * 32 * *", "* * * 0 *", "* * * 13 *", "* * * * 8",
            "5-1 * * * *", "*/0 * * * *", "*/60 * * * *", "a * * * *", "* * * * MON", "@daily", "1,,2 * * * *", "-1 * * * *", "1- * * * *",
            "+5 * * * *", "005 * * * *", "* * * * 1/", "*/ * * * *", "1-2-3 * * * *", "*-5 * * * *", "1.5 * * * *", "* * * JAN *",
        ] {
            assert_eq!(Schedule::parse(text), None, "{text:?}");
        }
        assert!(Schedule::parse(" 0  3 * *\t* ").is_some(), "spaces between fields");
    }
}
