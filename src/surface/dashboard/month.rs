mod day;

use amane::{Center, Color, Column, Parent, Pointer, Rectangle, Row, Service, Widget};

use super::browse;
use super::parts::{icon_button, line, small, spacer, text_button};
use crate::calendar::Calendar;
use crate::calendar::days::{GRID_DAYS, grid_start, grid_weeks, per_day};
use crate::clock::{Clock, civil_date, month_name};
use crate::hover;
use crate::tasks::Tasks;
use crate::theme::{Theme, dash, role, size, space};
use day::{Place, number};

const HEADER: [&str; 7] = ["mo", "tu", "we", "th", "fr", "sa", "su"];

/*
 * a month as its weeks under the weekday names, monday first, with the
 * days that fill them up from the months either side. a dot under a day for
 * each thing on it, up to three, fainter for what is on every week, and a
 * ring beside them when a task is due. today is the one filled circle, and
 * a click on another day circles it and lists it below. the month's name
 * sits over it with arrows to move a month either way, and a way back to
 * today once it has moved
 */
pub fn view(theme: &Theme, monitor: &str, width: f32) -> Column {
    let (year, month) = browse::shown();

    let clock = Clock::read();
    let (today, offset) = (clock.days(), clock.offset());
    drop(clock);

    let first = grid_start(year, month);

    let calendar = Calendar::read();
    let counts = if calendar.signed_in() {
        per_day(calendar.month(year, month), first, GRID_DAYS, offset)
    } else {
        Vec::new()
    };
    drop(calendar);

    // the days in the grid with an open task due
    let tasks = Tasks::read();
    let due_days: Vec<i64> = if tasks.ready() {
        tasks
            .tasks()
            .iter()
            .filter(|task| !task.done)
            .filter_map(|task| task.due)
            .filter(|day| (first..first + GRID_DAYS).contains(day))
            .collect()
    } else {
        Vec::new()
    };
    drop(tasks);

    let cell_width = width / 7.0;
    let picked = browse::picked();

    let names: Vec<Box<dyn Widget>> = HEADER
        .iter()
        .map(|name| {
            let name = small(*name, theme.outline);

            Box::new(cell(name, cell_width, line(size::SM))) as Box<dyn Widget>
        })
        .collect();

    let mut rows: Vec<Box<dyn Widget>> = vec![
        Box::new(header(theme, monitor, year, month, width)),
        Box::new(spacer(space::MD)),
        Box::new(Row::new(names)),
    ];

    for week in 0..grid_weeks(year, month) {
        let days: Vec<Box<dyn Widget>> = (0..7)
            .map(|weekday| {
                let index = week * 7 + weekday;
                let day = first + index;
                let (_, day_month, date) = civil_date(day);

                let place = Place {
                    today: day == today,
                    picked: picked == Some(day),
                    outside: day_month != month,
                    weekend: weekday >= 5,
                };

                let count = counts.get(index as usize).copied().unwrap_or_default();
                let due = due_days.contains(&day);
                let key = hover::key(monitor, &format!("dash/month/{day}"));

                // the whole cell takes the click, not just the number
                let cell = cell(
                    number(date, count, due, place, &key, theme),
                    cell_width,
                    dash::CELL,
                )
                .cursor(Pointer)
                .on_hover(move |inside| hover::set(&key, inside))
                .on_click(move |_| browse::pick(day));

                Box::new(cell) as Box<dyn Widget>
            })
            .collect();

        rows.push(Box::new(Row::new(days)));
    }

    Column::new(rows).width(width)
}

// the month's name and year, then the way back to today and the arrows, against the right edge
fn header(theme: &Theme, monitor: &str, year: i64, month: i64, width: f32) -> Row {
    let heading = |text: String, color: Color| role::heading(text).color(color);

    let mut items: Vec<Box<dyn Widget>> = vec![
        Box::new(heading(month_name(month).to_string(), theme.on_surface)),
        Box::new(heading(year.to_string(), theme.outline)),
        Box::new(Rectangle::new().width(Parent).height(line(size::LG))),
    ];

    if !browse::at_today() {
        let key = hover::key(monitor, "dash/month/today");

        items.push(Box::new(text_button("today", key, theme, |_| {
            browse::today()
        })));
    }

    let arrows = [
        ("pan-start", "dash/month/back", -1),
        ("pan-end", "dash/month/on", 1),
    ];

    for (icon, item, by) in arrows {
        let key = hover::key(monitor, item);

        let arrow = icon_button(
            icon,
            dash::ARROW,
            key,
            theme.on_surface_variant,
            theme,
            move |_| browse::step(by),
        );

        if let Some(arrow) = arrow {
            items.push(Box::new(arrow));
        }
    }

    Row::new(items).width(width).gap(space::SM).align(Center)
}

// one place in the grid, its content in the middle
fn cell<W: Widget + 'static>(child: W, width: f32, height: f32) -> Rectangle {
    Rectangle::new()
        .width(width)
        .height(height)
        .align_child(Center, Center)
        .child(child)
}
