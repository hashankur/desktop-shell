use amane::{Center, Color, Parent, Rectangle, Row, Start, Widget, children};

use super::super::parts::{button, line, small};
use crate::calendar::days::hours;
use crate::calendar::{Event, agenda};
use crate::hover;
use crate::surface::Surface;
use crate::theme::{Theme, dash, role, size, space};
use crate::tools;

// the countdown to one further off than this is a weekday, which the day's heading already says
const DAY: i64 = 24 * 3600;

/*
 * where an event stands: over, the next one, or neither; and the clock it
 * is read against, as now and the offset from utc
 */
#[derive(Clone, Copy)]
pub struct Standing {
    pub over: bool,
    pub next: bool,
    pub clock: (i64, i64),
}

/*
 * a line of the agenda: the hours in their own column, the title, and for
 * the next one how soon it is. a click opens its page in google calendar,
 * and the dashboard goes out of its way
 */
pub fn entry(
    event: &Event,
    day: i64,
    standing: Standing,
    theme: &Theme,
    monitor: &str,
    width: f32,
) -> Box<dyn Widget> {
    let (now, offset) = standing.clock;

    let (quiet, loud): (Color, Color) = if standing.next {
        (theme.primary, theme.primary)
    } else if standing.over {
        (theme.outline, theme.outline)
    } else {
        (theme.on_surface_variant, theme.on_surface)
    };

    // a repeat has one uid for all its days, and a long event one start for all of its own
    let key = hover::key(
        monitor,
        &format!("dash/event/{day}/{}/{}", event.start, event.uid),
    );

    let time = Rectangle::new()
        .width(dash::TIME)
        .height(line(size::BASE))
        .align_child(Start, Center)
        .child(role::figure(hours(event, day, offset)).color(quiet));

    let title = role::body(event.title.as_str())
        .color(hover::mix(&key, loud, theme.primary))
        .elide();

    let countdown = if standing.next && event.start - now < DAY {
        agenda::countdown(event, now, offset)
    } else {
        String::new()
    };

    let row = Row::new(children![time, title, small(countdown, quiet)])
        .width(Parent)
        .gap(space::MD)
        .align(Center);

    let place = Rectangle::new()
        .width(width)
        .height(line(size::BASE))
        .child(row);

    if event.link.is_empty() {
        return Box::new(place);
    }

    let link = event.link.clone();

    Box::new(button(place, key, move |_| {
        tools::open(&link);
        Surface::close();
    }))
}
