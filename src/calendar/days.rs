use std::collections::HashMap;

use super::Event;
use super::agenda::{WEEKDAYS, clock_time};
use super::time::DAY;
use crate::clock::{civil_date, days_from_civil};

/*
 * the month and the agenda in local days, counted since 1970 like
 * Clock::days, so a day is the same number in the grid and in the list
 */

// the six weeks any month fits in, which is what is fetched for one
pub const GRID_DAYS: i64 = 42;

// something back within this many days is routine: daily, weekly, every other week
const ROUTINE: i64 = 14;

// 0 is monday; 1970-01-01 was a thursday
pub fn weekday(day: i64) -> i64 {
    (day + 3).rem_euclid(7)
}

// the first day a month's grid shows: the monday on or before its first
pub fn grid_start(year: i64, month: i64) -> i64 {
    let first = days_from_civil(year, month, 1);

    first - weekday(first)
}

// how many weeks of its grid a month reaches into; the ones after are wholly the next month's
pub fn grid_weeks(year: i64, month: i64) -> i64 {
    let (next_year, next_month) = shift_month(year, month, 1);
    let end = days_from_civil(next_year, next_month, 1);

    (end - grid_start(year, month) + 6) / 7
}

// the month `by` months from another, across the turn of a year either way
pub fn shift_month(year: i64, month: i64, by: i64) -> (i64, i64) {
    let index = year * 12 + (month - 1) + by;

    (index.div_euclid(12), index.rem_euclid(12) + 1)
}

// everything on a local day, finished or not: all-day first, then by start
pub fn on_day(events: &[Event], day: i64, offset: i64) -> Vec<&Event> {
    let start = day * DAY - offset;
    let end = start + DAY;

    let mut on: Vec<&Event> = events
        .iter()
        .filter(|event| event.start < end && event.end > start)
        .collect();

    on.sort_by(|a, b| b.all_day.cmp(&a.all_day).then(a.start.cmp(&b.start)));

    on
}

/*
 * today, then the next days that have something on, up to `ahead` days
 * out. today is always there, even empty, so a quiet day says so instead
 * of the list starting at some later date. `also` says whether a day has
 * something besides events, like a task due
 */
pub fn upcoming(
    events: &[Event],
    today: i64,
    ahead: i64,
    offset: i64,
    also: impl Fn(i64) -> bool,
) -> Vec<(i64, Vec<&Event>)> {
    (today..=today + ahead)
        .map(|day| (day, on_day(events, day, offset)))
        .filter(|(day, on)| *day == today || !on.is_empty() || also(*day))
        .collect()
}

// what a day has on, apart by whether it is routine, which the month's dots show quieter
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Count {
    pub once: usize,
    pub routine: usize,
}

/*
 * the uids that come back within a fortnight. google gives every day of a
 * repeat the same uid, so what it repeats by is never asked for; one that
 * comes back monthly or yearly is worth as much notice as one that doesn't
 */
fn routine(events: &[Event], offset: i64) -> Vec<&str> {
    let mut starts: HashMap<&str, Vec<i64>> = HashMap::new();

    for event in events.iter().filter(|event| !event.uid.is_empty()) {
        starts
            .entry(&event.uid)
            .or_default()
            .push((event.start + offset).div_euclid(DAY));
    }

    starts
        .into_iter()
        .filter_map(|(uid, mut days)| {
            days.sort_unstable();

            days.windows(2)
                .any(|pair| matches!(pair, [a, b] if b - a <= ROUTINE))
                .then_some(uid)
        })
        .collect()
}

/*
 * how many events touch each of `count` days from `first`, for the dots
 * under the month's numbers. one that runs over several days counts on
 * each; its end is exclusive, so a thing that ends at midnight isn't on
 * the next day
 */
pub fn per_day(events: &[Event], first: i64, count: i64, offset: i64) -> Vec<Count> {
    let routine = routine(events, offset);
    let mut counts = vec![Count::default(); count.max(0) as usize];

    for event in events {
        let from = (event.start + offset).div_euclid(DAY);
        let to = (event.end.max(event.start + 1) - 1 + offset).div_euclid(DAY);

        for day in from.max(first)..=to.min(first + count - 1) {
            if let Some(slot) = counts.get_mut((day - first) as usize) {
                if routine.contains(&event.uid.as_str()) {
                    slot.routine += 1;
                } else {
                    slot.once += 1;
                }
            }
        }
    }

    counts
}

/*
 * an event's hours in a day's list: "13:00–14:00", "all day", and for one
 * that runs into or out of the day, the end it has there: "to 00:30" or
 * "from 23:00"
 */
pub fn hours(event: &Event, day: i64, offset: i64) -> String {
    let start = day * DAY - offset;
    let end = start + DAY;

    let before = event.start < start;
    let after = event.end > end;

    if event.all_day || (before && after) {
        return String::from("all day");
    }

    if before {
        return format!("to {}", clock_time(event.end, offset));
    }

    if after {
        return format!("from {}", clock_time(event.start, offset));
    }

    format!(
        "{}–{}",
        clock_time(event.start, offset),
        clock_time(event.end, offset)
    )
}

// "mon"
pub fn weekday_name(day: i64) -> &'static str {
    WEEKDAYS
        .get(day.rem_euclid(7) as usize)
        .copied()
        .unwrap_or_default()
}

// a day's heading in the agenda: "today", "tomorrow · fri 13", then "sat 14"
pub fn heading(day: i64, today: i64) -> String {
    let weekday = weekday_name(day);

    let (_, _, date) = civil_date(day);

    match day - today {
        0 => String::from("today"),
        1 => format!("tomorrow · {weekday} {date}"),
        _ => format!("{weekday} {date}"),
    }
}

// the same for a day that may have gone by: "yesterday" too, then "tue 22"
pub fn past_heading(day: i64, today: i64) -> String {
    if today - day == 1 {
        return String::from("yesterday");
    }

    heading(day, today)
}

#[cfg(test)]
mod tests {
    use super::*;

    // +05:30, and thursday 2026-11-12 as a local day
    const OFFSET: i64 = 19_800;

    fn day(year: i64, month: i64, date: i64) -> i64 {
        days_from_civil(year, month, date)
    }

    fn timed(title: &str, on: i64, from_hours: f64, for_minutes: i64) -> Event {
        let start = on * DAY - OFFSET + (from_hours * 3600.0) as i64;

        Event {
            start,
            end: start + for_minutes * 60,
            all_day: false,
            title: title.to_string(),
            uid: title.to_string(),
            link: String::new(),
        }
    }

    fn all_day(title: &str, from: i64, days: i64) -> Event {
        Event {
            start: from * DAY - OFFSET,
            end: (from + days) * DAY - OFFSET,
            all_day: true,
            title: title.to_string(),
            uid: title.to_string(),
            link: String::new(),
        }
    }

    #[test]
    fn grids_start_on_the_monday_before_the_first() {
        // november 2026 starts on a sunday, so its grid starts in october
        assert_eq!(grid_start(2026, 11), day(2026, 10, 26));
        // june 2026 starts on a monday, which is the grid's first day
        assert_eq!(grid_start(2026, 6), day(2026, 6, 1));
        assert_eq!(weekday(grid_start(2027, 1)), 0);
    }

    #[test]
    fn a_grid_ends_with_the_months_last_week() {
        // tuesday the 1st to thursday the 31st
        assert_eq!(grid_weeks(2026, 12), 5);
        // sunday the 1st to monday the 30th
        assert_eq!(grid_weeks(2026, 11), 6);
        // four weeks exactly, monday to sunday
        assert_eq!(grid_weeks(2027, 2), 4);
    }

    #[test]
    fn months_shift_across_years() {
        assert_eq!(shift_month(2026, 12, 1), (2027, 1));
        assert_eq!(shift_month(2027, 1, -1), (2026, 12));
        assert_eq!(shift_month(2026, 11, -23), (2024, 12));
        assert_eq!(shift_month(2026, 11, 0), (2026, 11));
    }

    #[test]
    fn counts_a_long_event_on_every_day_it_covers() {
        let today = day(2026, 11, 12);
        let events = [
            all_day("trip", today, 3),
            timed("standup", today, 9.5, 30),
            // late last night into today
            timed("late", today - 1, 23.0, 90),
            // ends exactly at midnight, so not on the next day
            timed("evening", today + 3, 22.0, 120),
        ];

        let counts: Vec<usize> = per_day(&events, today - 1, 6, OFFSET)
            .iter()
            .map(|count| count.once)
            .collect();

        assert_eq!(counts, [1, 3, 1, 1, 1, 0]);
    }

    #[test]
    fn tells_routine_from_what_comes_once() {
        let today = day(2026, 11, 12);
        let events = [
            timed("standup", today, 9.5, 30),
            timed("standup", today + 1, 9.5, 30),
            timed("retro", today, 15.0, 60),
            timed("retro", today + 14, 15.0, 60),
            timed("rent", today, 8.0, 10),
            timed("rent", today + 30, 8.0, 10),
            timed("dentist", today, 11.0, 30),
        ];

        let counts = per_day(&events, today, 31, OFFSET);

        assert_eq!(
            counts[0],
            Count {
                once: 2,
                routine: 2
            }
        );
        assert_eq!(
            counts[30],
            Count {
                once: 1,
                routine: 0
            }
        );
    }

    #[test]
    fn writes_an_events_hours_for_its_day() {
        let today = day(2026, 11, 12);

        assert_eq!(
            hours(&timed("x", today, 13.0, 60), today, OFFSET),
            "13:00–14:00"
        );
        assert_eq!(hours(&all_day("x", today, 1), today, OFFSET), "all day");
        assert_eq!(
            hours(&timed("x", today - 1, 23.0, 90), today, OFFSET),
            "to 00:30"
        );
        assert_eq!(
            hours(&timed("x", today, 23.0, 90), today, OFFSET),
            "from 23:00"
        );
        assert_eq!(
            hours(&timed("x", today - 1, 12.0, 48 * 60), today, OFFSET),
            "all day"
        );
    }

    #[test]
    fn lists_today_then_the_next_days_with_something_on() {
        let today = day(2026, 11, 12);
        let events = [
            timed("review", today + 1, 13.0, 60),
            timed("dentist", today + 3, 9.0, 30),
            timed("far", today + 9, 9.0, 30),
        ];

        let days: Vec<i64> = upcoming(&events, today, 7, OFFSET, |day| day == today + 5)
            .iter()
            .map(|(day, _)| day - today)
            .collect();

        assert_eq!(days, [0, 1, 3, 5]);
    }

    #[test]
    fn heads_each_day() {
        let today = day(2026, 11, 12);

        assert_eq!(heading(today, today), "today");
        assert_eq!(heading(today + 1, today), "tomorrow · fri 13");
        assert_eq!(heading(today + 2, today), "sat 14");
    }
}
