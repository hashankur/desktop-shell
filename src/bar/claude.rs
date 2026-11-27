use amane::{
    Canvas, Cap, Center, Color, End, Line, Rectangle, Row, Service, Shape, Widget, shapes,
};

use super::parts::{hoverable, reading, reveal, ring_in, unit};
use crate::claude::Claude;
use crate::claude::usage::{WEEK, Window, percent};
use crate::clock::Clock;
use crate::hover;
use crate::theme::{self, Theme, bar, role};

/*
 * how much of claude code's 5 hour limit is used, as a ring like the
 * stats' and the percent, with no unit to save the room. the ring turns to
 * the error colour near the limit. under the pointer it adds "5h", the
 * week's share with a track showing how far through the week it is, and
 * how long until the session starts over: "1% 5h  47% week ▬▬|▬  1h 33m
 * to reset". gone when claude code isn't signed in or the numbers are old
 */
pub fn view(theme: &Theme, monitor: &str) -> Option<Rectangle> {
    // read first, so the time left is redrawn every minute
    let clock = Clock::read();
    let now = clock.now();
    drop(clock);

    let claude = Claude::read();
    let usage = claude.usage(now);
    drop(claude);

    let usage = usage?;

    let key = hover::key(monitor, "claude");
    let amount = hover::amount(&key);

    let used = usage.session.used(now);

    // the number alone at rest; the pointer brings what it counts and the rest
    let mut readings: Vec<Box<dyn Widget>> = vec![Box::new(
        role::small(percent(used)).color(theme.on_surface_variant),
    )];

    if let Some(span) = reveal(unit("5h", theme), bar::ITEM_GAP, amount) {
        readings.push(Box::new(span));
    }

    let mut more: Vec<Box<dyn Widget>> = Vec::new();

    if let Some(week) = usage.week {
        more.push(Box::new(week_reading(&week, now, theme)));
    }

    if let Some(left) = usage.session.until_reset(now) {
        more.push(Box::new(reading(left, "to reset", theme)));
    }

    let more = Row::new(more).gap(bar::READING_GAP).align(End);

    if let Some(more) = reveal(more, bar::READING_GAP, amount) {
        readings.push(Box::new(more));
    }

    let row = Row::new(vec![
        Box::new(ring_in(used, limit_color(used, theme), theme)) as Box<dyn Widget>,
        Box::new(Row::new(readings).align(End)),
    ])
    .gap(bar::ITEM_GAP)
    .align(Center);

    Some(hoverable(row, key))
}

// the week's share and its name, then the track
fn week_reading(week: &Window, now: i64, theme: &Theme) -> Row {
    let used = week.used(now);

    Row::new(vec![
        Box::new(reading(percent(used), "week", theme)) as Box<dyn Widget>,
        Box::new(track(used, week.elapsed(now, WEEK), theme)),
    ])
    .gap(bar::ITEM_GAP)
    .align(Center)
}

// the error colour near the limit, the accent otherwise
fn limit_color(used: f32, theme: &Theme) -> Color {
    if used >= theme::claude::HIGH {
        theme.error
    } else {
        theme.primary
    }
}

/*
 * a line filled to how much is used, with a mark across it at how far
 * through the window the time is: use short of the mark is under pace, past
 * it is ahead. no mark when the window's end isn't known
 */
fn track(used: f32, elapsed: Option<f32>, theme: &Theme) -> Canvas {
    let (width, height) = (theme::claude::TRACK, theme::claude::TRACK_HEIGHT);

    // the round caps reach half a stroke past each end, so the line is kept inside
    let (start, end) = (bar::RING_STROKE / 2.0, width - bar::RING_STROKE / 2.0);
    let at = |share: f32| start + (end - start) * share.clamp(0.0, 1.0);
    let middle = height / 2.0;

    let mut shapes = shapes![
        Line::new()
            .from(start, middle)
            .to(end, middle)
            .stroke(bar::RING_STROKE, theme.outline_variant)
            .cap(Cap::Round)
    ];

    // a line of no length has nothing to draw
    if used > 0.0 {
        shapes.push(Box::new(
            Line::new()
                .from(start, middle)
                .to(at(used), middle)
                .stroke(bar::RING_STROKE, limit_color(used, theme))
                .cap(Cap::Round),
        ));
    }

    if let Some(elapsed) = elapsed {
        shapes.push(Box::new(
            Line::new()
                .from(at(elapsed), 0.0)
                .to(at(elapsed), height)
                .stroke(theme::claude::TRACK_MARK, theme.on_surface),
        ));
    }

    Canvas::new().width(width).height(height).shapes(shapes)
}
