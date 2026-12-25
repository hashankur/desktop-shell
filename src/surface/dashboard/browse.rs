use amane::{Key, Service};

use crate::calendar;
use crate::calendar::days::shift_month;
use crate::clock::{Clock, civil_date};

/*
 * how many months from this one the month shows, and the day picked in it,
 * whose events the agenda then lists. only one surface is open at a time,
 * so this starts over on this month every time the dashboard opens
 */
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Browse {
    months: i64,
    // like Clock::days, and always in the month on screen
    day: Option<i64>,
}

impl Service for Browse {
    fn new() -> Self {
        Self::default()
    }

    // only changes through keys and clicks
    fn listen() {}
}

pub fn reset() {
    go(Browse::default());
}

// the year and month on screen
pub fn shown() -> (i64, i64) {
    let months = Browse::read().months;
    let (year, month, _) = civil_date(Clock::read().days());

    shift_month(year, month, months)
}

pub fn picked() -> Option<i64> {
    Browse::read().day
}

// whether the month on screen is this one, with no day picked in it
pub fn at_today() -> bool {
    *Browse::read() == Browse::default()
}

pub fn this_month() -> bool {
    Browse::read().months == 0
}

pub fn step(by: i64) {
    let months = Browse::read().months + by;

    go(Browse { months, day: None });
}

pub fn today() {
    go(Browse::default());
}

/*
 * a click on a day: it is picked, or let go when it already was. one from
 * the month either side brings its month along, and today is where the
 * agenda starts anyway, so it only leads back there
 */
pub fn pick(day: i64) {
    let today = Clock::read().days();

    if day == today {
        return self::today();
    }

    let day = (picked() != Some(day)).then_some(day);

    let months = match day {
        Some(day) => months_between(today, day),
        None => Browse::read().months,
    };

    go(Browse { months, day });
}

// how many months one day's month is after another's
fn months_between(from: i64, to: i64) -> i64 {
    let index = |day: i64| {
        let (year, month, _) = civil_date(day);

        year * 12 + month
    };

    index(to) - index(from)
}

// another month asks the calendar for its events; this month's come with the main fetch
fn go(to: Browse) {
    let from = *Browse::read();

    if from == to {
        return;
    }

    *Browse::write() = to;

    if to.months != from.months && to.months != 0 {
        let (year, month) = shown();

        calendar::want_month(year, month);
    }
}

// left and right move a month, home comes back to this one
pub fn key(key: Key) {
    match key {
        Key::Left => step(-1),
        Key::Right => step(1),
        Key::Home => today(),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::days_from_civil;

    #[test]
    fn counts_months_across_a_year() {
        let from = days_from_civil(2026, 12, 24);

        assert_eq!(months_between(from, days_from_civil(2026, 12, 1)), 0);
        assert_eq!(months_between(from, days_from_civil(2027, 1, 1)), 1);
        assert_eq!(months_between(from, days_from_civil(2026, 11, 30)), -1);
    }
}
