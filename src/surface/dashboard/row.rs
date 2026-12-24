use std::path::PathBuf;

use amane::{
    Center, Color, Column, End, Image, Rectangle, Row, Size, Start, Text, Widget, children,
};

use super::handle::Handle;
use super::notes::Note;
use super::parts::{button, glyph, line, small, text_button};
use crate::hover;
use crate::icons;
use crate::theme::{Theme, dash, role, size, space};

// the pieces a notification's row and a group's share, so the two line up

// the text column beside the icon
pub fn text_width(width: f32) -> f32 {
    (width - dash::ICON - space::MD).max(0.0)
}

// the time it came, in the figures the agenda's hours are set in
pub fn when(note: &Note, theme: &Theme) -> Text {
    role::figure(note.when.as_str()).color(theme.on_surface_variant)
}

// a small cross; its own click is the innermost, so it never also opens the notification
pub fn clear(item: &str, handles: Vec<Handle>, theme: &Theme, monitor: &str) -> Rectangle {
    let key = hover::key(monitor, item);
    let action = move |_| Handle::clear(&handles);

    let cross = glyph(
        "window-close",
        dash::ROW_ICON,
        &key,
        theme.outline,
        theme.primary,
    );

    match cross {
        Some(cross) => button(icon_place(cross), key, action),
        None => text_button("clear", key, theme, action),
    }
}

// a row's icon at the end of a wider place, so there is more to hit and its edge meets the column's
pub fn icon_place(icon: Rectangle) -> Rectangle {
    Rectangle::new()
        .width(dash::ROW_ICON + space::SM)
        .height(line(size::SM))
        .align_child(End, Center)
        .child(icon)
}

// a line of text cut to its room, and right after it how many times it came, when more than once
pub fn counted(text: Text, count: usize, size: f32, tint: Color, width: f32) -> Row {
    let times = (count > 1).then(|| small(format!("×{count}"), tint));

    let taken = match times.as_ref().map(Widget::width) {
        Some(Size::Fixed(width)) => width + space::SM,
        _ => 0.0,
    };

    let room = (width - taken).max(0.0);

    let natural = match Widget::width(&text) {
        Size::Fixed(natural) => natural.min(room),
        Size::Parent => room,
    };

    let mut items: Vec<Box<dyn Widget>> = vec![Box::new(
        Rectangle::new()
            .width(natural)
            .height(line(size))
            .align_child(Start, Center)
            .child(text.elide()),
    )];

    if let Some(times) = times {
        items.push(Box::new(times));
    }

    Row::new(items).gap(space::SM).align(Center)
}

// the icon, or a quiet bell for a sender that has none, then the text
pub fn beside_icon(icon: Option<&PathBuf>, text: Column, theme: &Theme, width: f32) -> Row {
    let place = Rectangle::new()
        .width(dash::ICON)
        .height(dash::ICON)
        .align_child(Center, Center);

    let place = match icon {
        Some(path) => place.fill(Image::contain(path.clone())),

        None => match icons::symbolic("preferences-system-notifications", theme.outline) {
            Some(bell) => place.child(
                Rectangle::new()
                    .width(dash::BELL)
                    .height(dash::BELL)
                    .fill(Image::contain(bell)),
            ),
            None => place,
        },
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
