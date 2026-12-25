use amane::{Center, Color, Image, Parent, Rectangle, Row, Start, Widget};

use super::parts::{button, line, small, text_button};
use crate::hover;
use crate::icons;
use crate::tasks::{self, Task, due};
use crate::theme::{Theme, dash, role, size, space};

/*
 * a task in the agenda: its tick where an event's hours go, its title a
 * step quieter than an event's, and at the end how late it is, or which
 * list it's on when that isn't the main one. the tick ticks it off at
 * google, or back on until the next fetch drops it. how late it is offers
 * to move it to today under the pointer, there and at google
 */
pub fn entry(task: &Task, list: &str, today: i64, theme: &Theme, monitor: &str) -> Row {
    let late = !task.done && task.due.is_some_and(|day| day < today);

    let key = hover::key(monitor, &format!("dash/task/{}", task.id));

    let ring = hover::mix(&key, theme.outline, theme.primary);

    let id = task.id.clone();
    let tick = button(tick(task.done, ring, theme), key, move |_| {
        tasks::toggle(&id)
    });

    let time = Rectangle::new()
        .width(dash::TIME)
        .height(line(size::BASE))
        .align_child(Start, Center)
        .child(tick);

    let title_color = if task.done {
        theme.outline
    } else {
        theme.on_surface_variant
    };

    let title = role::body(task.title.clone()).color(title_color).elide();

    let trailing: Box<dyn Widget> = match task.due {
        _ if task.done => Box::new(small("done", theme.outline)),
        Some(day) if late => Box::new(age(task, day, today, theme, monitor)),
        _ => Box::new(small(list, theme.outline)),
    };

    Row::new(vec![Box::new(time), Box::new(title), trailing])
        .width(Parent)
        .gap(space::MD)
        .align(Center)
}

// "46d late", which turns into what a click on it does
fn age(task: &Task, day: i64, today: i64, theme: &Theme, monitor: &str) -> Rectangle {
    let key = hover::key(monitor, &format!("dash/late/{}", task.id));
    let id = task.id.clone();

    let text = if hover::within(&format!("dash/late/{}", task.id)) {
        String::from("move to today")
    } else {
        due::label(day, today)
    };

    text_button(&text, key, theme, move |_| tasks::move_to(&id, today))
}

// an empty ring, or a filled one with a check once done
fn tick(done: bool, ring: Color, theme: &Theme) -> Rectangle {
    let mark = Rectangle::new()
        .width(dash::TICK)
        .height(dash::TICK)
        .radius(dash::TICK / 2.0)
        .align_child(Center, Center);

    if !done {
        return mark.border(dash::TICK_BORDER, ring);
    }

    let mark = mark.fill(theme.outline_variant);

    match icons::symbolic("object-select", theme.on_surface_variant) {
        Some(path) => mark.child(
            Rectangle::new()
                .width(dash::CHECK)
                .height(dash::CHECK)
                .fill(Image::contain(path)),
        ),
        None => mark,
    }
}
