use amane::{Center, Column, Rectangle, Row, Widget};

use crate::calendar::days::Count;
use crate::hover;
use crate::theme::{Theme, dash, faded, role, size, weight};

// where a day falls, which picks its colours
#[derive(Clone, Copy)]
pub struct Place {
    pub today: bool,
    pub picked: bool,
    pub outside: bool,
    pub weekend: bool,
}

// a day's number, with today's circle behind it or the picked one's around it, over its dots
pub fn number(
    date: i64,
    count: Count,
    due: bool,
    place: Place,
    key: &str,
    theme: &Theme,
) -> Column {
    let color = if place.picked {
        theme.primary
    } else if place.outside {
        theme.outline_variant
    } else if place.weekend {
        theme.outline
    } else {
        theme.on_surface_variant
    };

    let text = role::figure(date.to_string())
        .size(size::BASE)
        .color(if place.today {
            theme.on_primary
        } else {
            hover::mix(key, color, theme.primary)
        })
        .weight(if place.today || place.picked {
            weight::BOLD
        } else {
            weight::MEDIUM
        });

    let mark = Rectangle::new()
        .width(dash::MARK)
        .height(dash::MARK)
        .radius(dash::MARK / 2.0)
        .align_child(Center, Center)
        .child(text);

    let mark = if place.today {
        mark.fill(theme.primary)
    } else if place.picked {
        mark.border(dash::PICK_BORDER, theme.primary)
    } else {
        mark
    };

    let dots = dots(count, due, place.outside, theme);

    // an empty row still holds the dots' height, so every number sits at the same place
    let dots = Rectangle::new()
        .width(dash::MARK)
        .height(dash::DOT)
        .align_child(Center, Center)
        .child(Row::new(dots).gap(dash::DOT_GAP));

    Column::new(vec![Box::new(mark), Box::new(dots)])
        .gap(dash::MARK_GAP)
        .align(Center)
}

// what comes once first, then what is routine, fainter, then the ring for a task, three in all
fn dots(count: Count, due: bool, outside: bool, theme: &Theme) -> Vec<Box<dyn Widget>> {
    let opacity = if outside {
        dash::OUTSIDE_DOT_OPACITY
    } else {
        dash::DOT_OPACITY
    };

    let bright = faded(theme.on_surface_variant, opacity);
    let faint = faded(theme.on_surface_variant, opacity * dash::ROUTINE_DOT);

    let room = dash::DOTS - usize::from(due);
    let once = count.once.min(room);
    let routine = count.routine.min(room - once);

    let dot = || {
        Rectangle::new()
            .width(dash::DOT)
            .height(dash::DOT)
            .radius(dash::DOT / 2.0)
    };

    let ring = due.then(|| dot().border(dash::RING_BORDER, bright));

    std::iter::repeat_n(bright, once)
        .chain(std::iter::repeat_n(faint, routine))
        .map(|color| dot().fill(color))
        .chain(ring)
        .map(|dot| Box::new(dot) as Box<dyn Widget>)
        .collect()
}
