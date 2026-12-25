mod event;
mod plan;

use amane::{Column, Service, Widget};

use super::parts::{label, line, small};
use super::{browse, task};
use crate::calendar::days::{GRID_DAYS, grid_weeks, past_heading};
use crate::calendar::{Calendar, Event, agenda};
use crate::clock::Clock;
use crate::tasks::{Task, Tasks};
use crate::theme::{Theme, dash, size, space};
use event::Standing;
use plan::Span;

/*
 * the days under the month: today and the next days that have something
 * on, the day picked in the month, or the start of the month browsed to.
 * each event has its hours and its title, and each task due its tick. the
 * next event with an hour is the accent and says how soon; what's over
 * today has gone quiet. tasks gone by come last, on their own, until
 * they're done or moved to today. it stops at a few days and lines, saying
 * how many more a day has, so a busy week can't run off the screen. none
 * until the calendar is signed in
 */
pub fn view(theme: &Theme, monitor: &str, width: f32) -> Option<Column> {
    let clock = Clock::read();
    let (now, offset, today) = (clock.now(), clock.offset(), clock.days());
    drop(clock);

    let (year, month) = browse::shown();
    let calendar = Calendar::read();

    if !calendar.signed_in() {
        return None;
    }

    let tasks = Tasks::read();
    let due: &[Task] = if tasks.ready() { tasks.tasks() } else { &[] };

    let events = calendar.month(year, month);
    let next = agenda::next_timed(events, now, offset);

    let span = if browse::at_today() {
        Span::Ahead(today)
    } else if let Some(day) = browse::picked() {
        Span::Day(day)
    } else {
        Span::Month(year, month)
    };

    let late: Vec<&Task> = match span {
        Span::Ahead(_) => due
            .iter()
            .filter(|task| task.due.is_some_and(|day| day < today))
            .collect(),
        _ => Vec::new(),
    };

    let main_list = tasks.default_list().map(|list| list.id.as_str());

    let task_line = |task: &Task| -> Box<dyn Widget> {
        let list = if Some(task.list.as_str()) == main_list {
            ""
        } else {
            tasks.list_title(&task.list)
        };

        Box::new(task::entry(task, list, today, theme, monitor))
    };

    let event_line = |event: &Event, day: i64| -> Box<dyn Widget> {
        let standing = Standing {
            // a day looked back at is all over, so only today has a difference to show
            over: day == today && event.end <= now,
            next: next == Some(event),
            clock: (now, offset),
        };

        event::entry(event, day, standing, theme, monitor, width)
    };

    // tasks gone by keep their lines even when the days could fill them all
    let late_lines = late.len().min(dash::LATE_LINES);
    let mut left = lines(span, year, month).saturating_sub(late_lines);
    let mut groups: Vec<Box<dyn Widget>> = Vec::new();

    for day in plan::days(span, events, due, offset) {
        if left == 0 {
            break;
        }

        let rows: Vec<Box<dyn Widget>> = day
            .events
            .iter()
            .map(|event| event_line(event, day.day))
            .chain(day.tasks.iter().map(|task| task_line(task)))
            .collect();

        let title = past_heading(day.day, today);

        let shown = rows.len().clamp(1, left);

        left -= shown;
        groups.push(group(&title, rows, shown, theme, width));
    }

    if groups.is_empty() {
        // a month still on its way, or one that can't be fetched, isn't an empty one
        let empty = if browse::this_month() || calendar.has_month(year, month) {
            "nothing on this month"
        } else {
            "not loaded yet"
        };

        groups.push(Box::new(small(empty, theme.on_surface_variant)));
    }

    if !late.is_empty() {
        let rows = late.iter().map(|task| task_line(task)).collect();

        groups.push(group("overdue", rows, late_lines, theme, width));
    }

    drop(tasks);
    drop(calendar);

    Some(Column::new(groups).width(width).gap(space::MD))
}

// how many lines fit: more under a month whose grid has fewer weeks, and for a day that is listed alone
fn lines(span: Span, year: i64, month: i64) -> usize {
    let weeks = (GRID_DAYS / 7 - grid_weeks(year, month)) as f32 * dash::CELL;

    let headings = match span {
        Span::Day(_) => (dash::AGENDA_DAYS - 1) as f32 * (line(size::SM) + space::XS + space::MD),
        _ => 0.0,
    };

    let freed = weeks + headings;

    dash::AGENDA_LINES + (freed / (line(size::BASE) + space::XS)) as usize
}

// a heading over its lines, the ones past `shown` as a count, unless it's one, which takes no more room itself
fn group(
    title: &str,
    mut rows: Vec<Box<dyn Widget>>,
    shown: usize,
    theme: &Theme,
    width: f32,
) -> Box<dyn Widget> {
    let more = match rows.len().saturating_sub(shown) {
        1 => 0,
        more => more,
    };

    rows.truncate(rows.len() - more);

    if rows.is_empty() {
        rows.push(Box::new(small("nothing on", theme.on_surface_variant)));
    }

    if more > 0 {
        rows.push(Box::new(small(format!("+{more} more"), theme.outline)));
    }

    rows.insert(0, Box::new(label(title, theme)));

    Box::new(Column::new(rows).width(width).gap(space::XS))
}
