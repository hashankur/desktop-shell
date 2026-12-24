mod gather;

pub use gather::{Group, Note};

use amane::{Center, Column, Notifications, Parent, Rectangle, Row, Service, Size, Widget};

use super::handle::Handle;
use super::parts::{label, line, small, spacer, text_button};
use super::{expand, group, note, row, scroll};
use crate::calendar::days::past_heading;
use crate::clock::Clock;
use crate::history;
use crate::hover;
use crate::theme::{Theme, role, size, space};

/*
 * how many are waiting, then each day's, today first, headed like the
 * agenda's days. within a day each sender has one place, newest first,
 * folded into a group so a chatty app never takes the whole column. a list
 * taller than `room` scrolls under the count. none while another daemon
 * holds the notifications, so it never shows a false zero
 */
pub fn view(theme: &Theme, monitor: &str, width: f32, room: f32) -> Option<Column> {
    if !Notifications::read().running() {
        return None;
    }

    let days = gather::days(theme.on_surface_variant);
    let count = days
        .iter()
        .flat_map(|day| &day.groups)
        .map(Group::count)
        .sum();

    let mut column: Vec<Box<dyn Widget>> = vec![
        Box::new(header(count, theme, monitor, width)),
        Box::new(spacer(space::MD)),
    ];

    if count == 0 {
        column.push(Box::new(small("nothing new", theme.on_surface_variant)));

        return Some(Column::new(column).width(width));
    }

    let today = Clock::read().days();
    let several = days.len() > 1;

    let mut list = List::default();

    // the group just opened or folded, to bring it to the top
    let revealing = scroll::revealing();
    let mut top = None;

    for (index, day) in days.iter().enumerate() {
        if index > 0 {
            list.space(space::LG);
        }

        let day_top = list.height;

        // one day's own clear is the same as clear all, so it only shows among others
        list.push(heading(
            past_heading(day.day, today),
            several.then(|| day.handles()),
            theme,
            monitor,
            width,
        ));

        list.space(space::SM);

        for (index, sender) in day.groups.iter().enumerate() {
            if index > 0 {
                list.space(space::MD + space::SM);
            }

            // the first of a day keeps the day's name in sight
            if revealing.as_ref() == Some(&sender.key) {
                top = Some(if index == 0 { day_top } else { list.height });
            }

            list.push(match sender.notes.as_slice() {
                [only] => note::single(only, &sender.who, theme, monitor, width),
                _ => group::view(sender, expand::is_open(&sender.key), theme, monitor, width),
            });
        }
    }

    // the count and clear all stay put while the list under them scrolls
    let above = line(size::LG) + space::MD;

    column.push(Box::new(scroll::view(
        Column::new(list.items).width(width),
        width,
        room - above,
        top,
        theme,
    )));

    Some(Column::new(column).width(width))
}

// the rows so far and how far down they reach, which is where the next one starts
#[derive(Default)]
struct List {
    items: Vec<Box<dyn Widget>>,
    height: f32,
}

impl List {
    fn push(&mut self, item: Rectangle) {
        if let Size::Fixed(height) = Widget::height(&item) {
            self.height += height;
        }

        self.items.push(Box::new(item));
    }

    fn space(&mut self, height: f32) {
        self.push(spacer(height));
    }
}

/*
 * the block's name and count, set like the month's name and year. clearing
 * asks nothing first; what it took can be brought back until the dashboard
 * opens again, so the way back stands where the pointer already is
 */
fn header(count: usize, theme: &Theme, monitor: &str, width: f32) -> Row {
    let mut items: Vec<Box<dyn Widget>> = vec![Box::new(
        role::heading("Notifications").color(theme.on_surface),
    )];

    if count > 0 {
        items.push(Box::new(
            role::heading(count.to_string()).color(theme.outline),
        ));
    }

    items.push(Box::new(
        Rectangle::new().width(Parent).height(line(size::LG)),
    ));

    let cleared = history::cleared_count();

    if cleared > 0 {
        let key = hover::key(monitor, "dash/undo");

        items.push(Box::new(text_button(
            &format!("undo clear {cleared}"),
            key,
            theme,
            |_| history::undo(),
        )));

        // a step more than the row's gap, so a hurried undo never lands on clear all
        items.push(Box::new(Rectangle::new().width(space::SM).height(0.0)));
    }

    if count > 0 {
        let key = hover::key(monitor, "dash/clear");

        items.push(Box::new(text_button("clear all", key, theme, |_| {
            history::clear_all()
        })));
    }

    Row::new(items).width(width).gap(space::SM).align(Center)
}

// a day's name, and what clears that day alone
fn heading(
    name: String,
    clears: Option<Vec<Handle>>,
    theme: &Theme,
    monitor: &str,
    width: f32,
) -> Rectangle {
    let mut items: Vec<Box<dyn Widget>> = vec![
        Box::new(label(&name, theme)),
        Box::new(Rectangle::new().width(Parent).height(line(size::SM))),
    ];

    if let Some(handles) = clears {
        let key = hover::key(monitor, &format!("dash/day/{name}/clear"));

        items.push(Box::new(text_button("clear", key, theme, move |_| {
            Handle::clear(&handles)
        })));
    }

    row::fixed(Row::new(items).width(width).align(Center), width)
}
