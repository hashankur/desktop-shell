use std::path::PathBuf;

use amane::{
    Button, Center, Column, Image, Notifications, Parent, Pointer, Rectangle, Row, Size, Start,
    Widget, children,
};

use super::body::body;
use super::expand;
use super::handle::Handle;
use super::notes::Note;
use super::parts::{line, small, spacer, text_button};
use crate::hover;
use crate::theme::{Theme, dash, role, size, space, weight};

/*
 * a notification from a sender with no others: its icon, who and when, then
 * what every notification shows (see `content`). "clear" takes it alone
 */
pub fn single(note: &Note, sender: &str, theme: &Theme, monitor: &str, width: f32) -> Rectangle {
    let text_width = text_width(width);

    let mut lines: Vec<Box<dyn Widget>> = vec![Box::new(top(
        Some(sender),
        note,
        theme,
        monitor,
        text_width,
    ))];

    lines.extend(content(note, theme, monitor, text_width));

    let row = beside_icon(
        note.icon.as_ref(),
        Column::new(lines).width(text_width),
        width,
    );

    clickable(note.handle, monitor, fixed(row, width))
}

// the text column beside the icon
pub fn text_width(width: f32) -> f32 {
    (width - dash::ICON - space::MD).max(0.0)
}

/*
 * who sent it, when, and its own clear. one in a group leaves out who, since
 * the group's head says it
 */
pub fn top(who: Option<&str>, note: &Note, theme: &Theme, monitor: &str, text_width: f32) -> Row {
    let handle = note.handle;
    let tint = theme.on_surface_variant;

    // its own click is the innermost, so it never also opens the notification
    let clear = {
        let key = hover::key(monitor, &format!("dash/note/{}/clear", handle.tag()));

        text_button("clear", key, theme, move |_| handle.dismiss())
    };

    let mut items: Vec<Box<dyn Widget>> = Vec::new();

    if let Some(who) = who {
        items.push(Box::new(small(who, tint)));
    }

    items.push(Box::new(
        Rectangle::new().width(Parent).height(line(size::SM)),
    ));
    items.push(Box::new(small(note.age.as_str(), tint)));
    items.push(Box::new(clear));

    Row::new(items)
        .gap(space::MD)
        .width(text_width)
        .align(Center)
}

/*
 * the summary, the body cut after a couple of lines with a way to unfold
 * it, and the buttons it asked for
 */
pub fn content(note: &Note, theme: &Theme, monitor: &str, text_width: f32) -> Vec<Box<dyn Widget>> {
    let handle = note.handle;
    let tag = handle.tag();
    let key = key(handle, monitor);

    let summary = role::row(note.summary.as_str())
        .weight(weight::SEMIBOLD)
        .color(hover::mix(&key, theme.on_surface, theme.primary))
        .elide();

    let mut lines: Vec<Box<dyn Widget>> = vec![Box::new(summary)];

    if !note.body.is_empty() {
        let open = expand::is_note_open(handle);
        let (text, more) = body(&note.body, text_width, open, theme);

        lines.push(Box::new(text));

        // a body that fits in the folded lines has nothing to open
        if more {
            let key = hover::key(monitor, &format!("dash/note/{tag}/more"));
            let name = if open { "less" } else { "more" };

            lines.push(Box::new(text_button(name, key, theme, move |_| {
                expand::toggle_note(handle)
            })));
        }
    }

    if !note.actions.is_empty() {
        lines.push(Box::new(spacer(space::XS)));
        lines.push(Box::new(actions(note, theme, monitor)));
    }

    lines
}

/*
 * a click runs its default action and closes the dashboard, or dismisses a
 * kept one; a right click dismisses it. the summary brightens under the pointer
 */
pub fn clickable(handle: Handle, monitor: &str, child: impl Widget + 'static) -> Rectangle {
    let key = key(handle, monitor);

    Rectangle::new()
        .width(Widget::width(&child))
        .height(Widget::height(&child))
        .cursor(Pointer)
        .on_hover(move |inside| hover::set(&key, inside))
        .on_click(move |button| match button {
            Button::Left => handle.click(),
            Button::Right | Button::Middle => handle.dismiss(),
        })
        .child(child)
}

// the icon, or the space it would take, then the text
pub fn beside_icon(icon: Option<&PathBuf>, text: Column, width: f32) -> Row {
    let place = Rectangle::new().width(dash::ICON).height(dash::ICON);

    let place = match icon {
        Some(path) => place.fill(Image::contain(path.clone())),
        None => place,
    };

    Row::new(children![place, text])
        .width(width)
        .gap(space::MD)
        .align(Start)
}

// a row in a box its own height, so the list can measure it
pub fn fixed(row: Row, width: f32) -> Rectangle {
    let height = match Widget::height(&row) {
        Size::Fixed(height) => height,
        Size::Parent => 0.0,
    };

    Rectangle::new().width(width).height(height).child(row)
}

fn key(handle: Handle, monitor: &str) -> String {
    hover::key(monitor, &format!("dash/note/{}", handle.tag()))
}

// the buttons a notification asks for, as small text that turns primary under the pointer
fn actions(note: &Note, theme: &Theme, monitor: &str) -> Row {
    // a kept notification has none, its sender is gone
    let Handle::Live(id) = note.handle else {
        return Row::new(Vec::new());
    };

    let tag = note.handle.tag();

    let items: Vec<Box<dyn Widget>> = note
        .actions
        .iter()
        .enumerate()
        .map(|(index, (target, name))| {
            let key = hover::key(monitor, &format!("dash/note/{tag}/action/{index}"));
            let target = target.clone();

            Box::new(text_button(&name.to_lowercase(), key, theme, move |_| {
                Notifications::invoke(id, &target)
            })) as Box<dyn Widget>
        })
        .collect();

    Row::new(items).gap(space::MD).align(Center)
}
