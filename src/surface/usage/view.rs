use amane::{Column, End, Monitor, Padding, Parent, Rectangle, Row, Service, Size, Start, Widget};

use super::{apps, back, week};
use crate::calendar::agenda::duration;
use crate::calendar::days::past_heading;
use crate::clock::Clock;
use crate::theme::{Theme, grid, role, space, usage};
use crate::usage::Usage;

const HINTS: [&str; 3] = ["←→ day", "↑↓ week", "esc close"];

/*
 * bottom left, on the grid's first four columns, where the launcher sits:
 * the day's time in all as the one large element, the apps it went to,
 * then the week around it, which is also how to get to another day. every
 * part keeps its height however little there is, so nothing moves from day to day
 */
pub fn view(theme: &Theme, monitor: &Monitor) -> Rectangle {
    let width = grid::span(usage::COLUMNS, monitor.width as f32);

    let today = Clock::read().days();
    let back = back();
    let day = today - back;

    let state = Usage::read();
    let total = state.total(day);
    let used = state.apps(day);
    let week = week::totals(&state, today, back);
    drop(state);

    let column = Column::new(vec![
        Box::new(role::display(spent(total)).color(theme.on_surface)) as Box<dyn Widget>,
        Box::new(
            role::label(past_heading(day, today).to_uppercase()).color(theme.on_surface_variant),
        ),
        Box::new(spacer(space::LG)),
        Box::new(apps::view(&used, total, width, theme)),
        Box::new(spacer(space::LG)),
        Box::new(week::view(&week, day, today, width, theme, &monitor.name)),
        Box::new(spacer(space::LG)),
        Box::new(hints(theme)),
    ])
    .width(width);

    let height = match Widget::height(&column) {
        Size::Fixed(height) => height,
        Size::Parent => 0.0,
    };

    /*
     * a click anywhere on the surface closes it through the scrim below, so
     * the block takes its own clicks and does nothing with them
     */
    let block = Rectangle::new()
        .width(width)
        .height(height)
        .on_click(|_| {})
        .child(column);

    Rectangle::new()
        .width(Parent)
        .height(Parent)
        .padding(Padding::from(grid::MARGIN))
        .align_child(Start, End)
        .child(block)
}

// "3h 12m"; less than a minute isn't nothing, so it says so
pub fn spent(seconds: u64) -> String {
    match seconds {
        1..60 => String::from("<1m"),
        _ => duration((seconds / 60) as i64),
    }
}

pub fn spacer(height: f32) -> Rectangle {
    Rectangle::new().width(Parent).height(height)
}

fn hints(theme: &Theme) -> Row {
    let items = HINTS
        .iter()
        .map(|hint| Box::new(role::label(*hint).color(theme.outline)) as Box<dyn Widget>)
        .collect();

    Row::new(items).gap(space::LG)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_less_than_a_minute_but_not_for_nothing() {
        assert_eq!(spent(0), "0m");
        assert_eq!(spent(59), "<1m");
        assert_eq!(spent(60), "1m");
        assert_eq!(spent(3 * 3600 + 12 * 60 + 40), "3h 12m");
    }
}
