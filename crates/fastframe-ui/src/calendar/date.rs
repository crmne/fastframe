//! Civil dates in the proleptic Gregorian calendar, with the arithmetic a
//! calendar needs: days in a month, leap years, weekdays and month grids.

use std::fmt;

/// A day of the week.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Weekday {
    /// Monday.
    Monday,
    /// Tuesday.
    Tuesday,
    /// Wednesday.
    Wednesday,
    /// Thursday.
    Thursday,
    /// Friday.
    Friday,
    /// Saturday.
    Saturday,
    /// Sunday, the first day of gpui-kit's week. The default.
    #[default]
    Sunday,
}

impl Weekday {
    /// Every weekday, Monday first.
    pub const ALL: [Weekday; 7] = [
        Self::Monday,
        Self::Tuesday,
        Self::Wednesday,
        Self::Thursday,
        Self::Friday,
        Self::Saturday,
        Self::Sunday,
    ];

    /// Days since Monday: 0 for Monday up to 6 for Sunday.
    #[must_use]
    pub fn days_from_monday(self) -> u8 {
        self as u8
    }

    /// The weekday `days` after Monday, wrapping every seven days.
    #[must_use]
    pub fn from_days_from_monday(days: i64) -> Self {
        Self::ALL[days.rem_euclid(7) as usize]
    }

    /// The English name, such as `Monday`.
    #[must_use]
    pub fn name(self) -> &'static str {
        [
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
            "Sunday",
        ][self as usize]
    }
}

/// Whether `year` is a leap year in the Gregorian calendar.
#[must_use]
pub fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

/// The number of days in `month` (1 to 12) of `year`, or 0 for a month
/// out of range.
#[must_use]
pub fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

/// A calendar date: a year, a month from 1 to 12 and a day of that month.
/// Dates order by time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Date {
    year: i32,
    month: u8,
    day: u8,
}

impl Date {
    /// The date, or `None` when the month or day does not exist.
    #[must_use]
    pub fn new(year: i32, month: u8, day: u8) -> Option<Self> {
        (day >= 1 && day <= days_in_month(year, month)).then_some(Self { year, month, day })
    }

    /// The year.
    #[must_use]
    pub fn year(self) -> i32 {
        self.year
    }

    /// The month, from 1 for January to 12.
    #[must_use]
    pub fn month(self) -> u8 {
        self.month
    }

    /// The day of the month, from 1.
    #[must_use]
    pub fn day(self) -> u8 {
        self.day
    }

    /// The date `days` days after 1 January 1970 (before it, if negative).
    #[must_use]
    pub fn from_days_since_epoch(days: i64) -> Self {
        // Howard Hinnant's `civil_from_days`.
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = (doy - (153 * mp + 2) / 5 + 1) as u8;
        let month = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
        let year = (yoe + era * 400 + i64::from(month <= 2)) as i32;
        Self { year, month, day }
    }

    /// Days since 1 January 1970, negative before it.
    #[must_use]
    pub fn days_since_epoch(self) -> i64 {
        // Howard Hinnant's `days_from_civil`.
        let month = i64::from(self.month);
        let year = i64::from(self.year) - i64::from(month <= 2);
        let era = year.div_euclid(400);
        let yoe = year.rem_euclid(400);
        let doy = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5
            + i64::from(self.day)
            - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    /// The day of the week.
    #[must_use]
    pub fn weekday(self) -> Weekday {
        // 1 January 1970 was a Thursday, three days after a Monday.
        Weekday::from_days_from_monday(self.days_since_epoch() + 3)
    }

    /// The date `days` days later (earlier, if negative).
    #[must_use]
    pub fn add_days(self, days: i64) -> Self {
        Self::from_days_since_epoch(self.days_since_epoch() + days)
    }

    /// The same day `months` months later (earlier, if negative), on the
    /// month's last day when it is shorter: 31 January plus a month is 28
    /// or 29 February.
    #[must_use]
    pub fn add_months(self, months: i32) -> Self {
        let (year, month) = add_months(self.year, self.month, months);
        let day = self.day.min(days_in_month(year, month));
        Self { year, month, day }
    }

    /// The first day of this date's month.
    #[must_use]
    pub fn first_of_month(self) -> Self {
        Self { day: 1, ..self }
    }

    /// Today's date in UTC, from the system clock, or `None` where there
    /// is no clock to read (the browser). An app that knows the local
    /// date should pass that instead: UTC is a day off near midnight.
    #[must_use]
    pub fn today_utc() -> Option<Self> {
        #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
        {
            let seconds = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .ok()?
                .as_secs();
            Some(Self::from_days_since_epoch((seconds / 86_400) as i64))
        }
        #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
        {
            None
        }
    }
}

impl fmt::Display for Date {
    /// ISO 8601, such as `2024-08-03`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// `(year, month)` moved by `months` months.
pub(crate) fn add_months(year: i32, month: u8, months: i32) -> (i32, u8) {
    let total = i64::from(year) * 12 + i64::from(month) - 1 + i64::from(months);
    (total.div_euclid(12) as i32, total.rem_euclid(12) as u8 + 1)
}

/// The weeks a month grid shows for `month` of `year`, each starting on
/// `first_day`: from the week holding the 1st to the week holding the
/// last day, so four to six weeks, with the neighbouring months' days
/// filling the first and last.
pub(crate) fn month_weeks(year: i32, month: u8, first_day: Weekday) -> Vec<[Date; 7]> {
    let Some(first) = Date::new(year, month, 1) else {
        return Vec::new();
    };
    let offset =
        i64::from((7 + first.weekday().days_from_monday() - first_day.days_from_monday()) % 7);
    let start = first.add_days(-offset);
    let count = offset + i64::from(days_in_month(year, month));
    let weeks = (count + 6) / 7;
    (0..weeks)
        .map(|week| std::array::from_fn(|day| start.add_days(week * 7 + day as i64)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: i32, month: u8, day: u8) -> Date {
        Date::new(year, month, day).unwrap()
    }

    #[test]
    fn leap_years_follow_the_gregorian_rules() {
        assert!(is_leap_year(2024));
        assert!(!is_leap_year(2023));
        assert!(!is_leap_year(1900));
        assert!(is_leap_year(2000));
        assert!(is_leap_year(-4));
    }

    #[test]
    fn months_have_their_days() {
        let days: Vec<u8> = (1..=12).map(|m| days_in_month(2023, m)).collect();
        assert_eq!(days, [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]);
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2024, 13), 0);
        assert!(Date::new(2023, 2, 29).is_none());
        assert!(Date::new(2024, 2, 29).is_some());
        assert!(Date::new(2024, 4, 0).is_none());
    }

    #[test]
    fn days_since_the_epoch_round_trip() {
        assert_eq!(date(1970, 1, 1).days_since_epoch(), 0);
        assert_eq!(date(2000, 3, 1).days_since_epoch(), 11_017);
        assert_eq!(Date::from_days_since_epoch(-1), date(1969, 12, 31));
        for days in (-800_000..800_000).step_by(997) {
            assert_eq!(Date::from_days_since_epoch(days).days_since_epoch(), days);
        }
    }

    #[test]
    fn weekdays_are_known_dates() {
        assert_eq!(date(1970, 1, 1).weekday(), Weekday::Thursday);
        assert_eq!(date(2026, 11, 24).weekday(), Weekday::Tuesday);
        assert_eq!(date(2000, 2, 29).weekday(), Weekday::Tuesday);
        assert_eq!(date(1900, 1, 1).weekday(), Weekday::Monday);
    }

    #[test]
    fn adding_months_clamps_the_day() {
        assert_eq!(date(2024, 1, 31).add_months(1), date(2024, 2, 29));
        assert_eq!(date(2023, 1, 31).add_months(1), date(2023, 2, 28));
        assert_eq!(date(2024, 12, 15).add_months(1), date(2025, 1, 15));
        assert_eq!(date(2024, 1, 15).add_months(-13), date(2022, 12, 15));
        assert_eq!(date(2024, 3, 1).add_days(-1), date(2024, 2, 29));
    }

    #[test]
    fn a_month_grid_starts_on_the_first_day_of_the_week() {
        // November 2026 starts on a Sunday and has 30 days.
        let sunday = month_weeks(2026, 11, Weekday::Sunday);
        assert_eq!(sunday.len(), 5);
        assert_eq!(sunday[0][0], date(2026, 11, 1));
        let monday = month_weeks(2026, 11, Weekday::Monday);
        assert_eq!(monday.len(), 6);
        assert_eq!(monday[0][0], date(2026, 10, 26));
        assert_eq!(monday[5][6], date(2026, 12, 6));
        // February 2026 fills exactly four Sunday-first weeks.
        assert_eq!(month_weeks(2026, 2, Weekday::Sunday).len(), 4);
        // August 2026 needs six.
        assert_eq!(month_weeks(2026, 8, Weekday::Sunday).len(), 6);
    }

    #[test]
    fn dates_display_as_iso() {
        assert_eq!(date(2024, 8, 3).to_string(), "2024-08-03");
        assert_eq!(add_months(2024, 1, -1), (2023, 12));
    }
}
