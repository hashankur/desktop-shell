use amane::{Center, Column, Parent, Pointer, Rectangle, Row, Widget};

use super::note::{self, Click};
use super::notes::{Group, Note};
use super::parts::{glyph, line, small, spacer};
use super::{expand, row, scroll};
use crate::hover;
use crate::theme::{Theme, dash, role, size, space};

/*
 * a sender with more than one thing to say that day, under one icon and a
 * head that names it, counts them, and unfolds or clears them all. folded,
 * the newest shows in full with the next few peeking out under it.
 * unfolded, each one in turn, newest first, with its own time and clear
 */
pub fn view(group: &Group, open: bool, theme: &Theme, monitor: &str, width: f32) -> Rectangle {
    let text_width = row::text_width(width);

    let mut lines: Vec<Box<dyn Widget>> =
        vec![Box::new(head(group, open, theme, monitor, text_width))];

    if open {
        for (index, item) in group.notes.iter().enumerate() {
            // the first sits close under the head, the rest a step apart
            lines.push(Box::new(spacer(if index == 0 {
                space::XS
            } else {
                space::MD
            })));

            lines.push(Box::new(note::entry(item, theme, monitor, text_width)));
        }
    } else if let Some((newest, older)) = group.notes.split_first() {
        // a newest with nothing to open unfolds the group, like everything else here
        let click = if newest.opens {
            Click::Open
        } else {
            Click::Unfold(group.key.clone())
        };

        let content = Column::new(note::content(newest, None, theme, monitor, text_width));

        lines.push(Box::new(note::clickable(
            newest,
            Some(click),
            monitor,
            content.width(text_width),
        )));

        lines.push(Box::new(spacer(space::XS)));
        lines.push(Box::new(peek(
            &group.key, newest, older, theme, monitor, text_width,
        )));
    }

    let icon = group.notes.first().and_then(|newest| newest.icon.as_ref());
    let column = Column::new(lines).width(text_width);

    row::fixed(row::beside_icon(icon, column, theme, width), width)
}

/*
 * the sender and how many, then the newest's time while folded (unfolded,
 * each one has its own), the arrow and the clear. all of it but the clear
 * unfolds, so the small arrow is never the only place to hit
 */
fn head(group: &Group, open: bool, theme: &Theme, monitor: &str, text_width: f32) -> Rectangle {
    let key = hover::key(monitor, &format!("dash/group/{}", group.key));
    let tint = theme.on_surface_variant;

    let mut items: Vec<Box<dyn Widget>> = vec![
        Box::new(
            small(format!("{} · {}", group.who, group.count()), tint).color(hover::mix(
                &key,
                tint,
                theme.primary,
            )),
        ),
        Box::new(Rectangle::new().width(Parent).height(line(size::SM))),
    ];

    if let (false, Some(newest)) = (open, group.notes.first()) {
        items.push(Box::new(row::when(newest, theme)));
    }

    let arrow = if open { "pan-up" } else { "pan-down" };

    if let Some(arrow) = glyph(arrow, dash::ROW_ICON, &key, tint, theme.primary) {
        items.push(Box::new(row::icon_place(arrow)));
    }

    items.push(Box::new(row::clear(
        &format!("dash/group/{}/clear", group.key),
        group.handles(),
        theme,
        monitor,
    )));

    let name = group.key.clone();

    Rectangle::new()
        .width(text_width)
        .height(line(size::SM))
        .cursor(Pointer)
        .on_hover(move |inside| hover::set(&key, inside))
        .on_click(move |_| toggle(&name))
        .child(
            Row::new(items)
                .gap(space::SM)
                .width(text_width)
                .align(Center),
        )
}

// the next few older ones, a line each, then how many more there are; a click unfolds
fn peek(
    group: &str,
    newest: &Note,
    older: &[Note],
    theme: &Theme,
    monitor: &str,
    text_width: f32,
) -> Rectangle {
    let key = hover::key(monitor, &format!("dash/group/{group}/peek"));
    let color = hover::mix(&key, theme.outline, theme.primary);

    let mut lines: Vec<Box<dyn Widget>> = older
        .iter()
        .take(dash::PEEK)
        .map(|item| {
            let text = role::body(peeked(item, newest)).color(color);

            Box::new(row::counted(
                text,
                item.count(),
                size::BASE,
                color,
                text_width,
            )) as Box<dyn Widget>
        })
        .collect();

    let hidden: usize = older.iter().skip(dash::PEEK).map(Note::count).sum();

    if hidden > 0 {
        lines.push(Box::new(small(format!("+{hidden} more"), color)));
    }

    let name = group.to_string();
    let column = Column::new(lines).width(text_width);

    Rectangle::new()
        .width(text_width)
        .height(Widget::height(&column))
        .cursor(Pointer)
        .on_hover(move |inside| hover::set(&key, inside))
        .on_click(move |_| toggle(&name))
        .child(column)
}

// a chat titles every message with the same name, so there the message is what tells them apart
fn peeked<'a>(item: &'a Note, newest: &Note) -> &'a str {
    if item.summary == newest.summary {
        item.body.lines().next().unwrap_or(&item.summary)
    } else {
        &item.summary
    }
}

/*
 * opening or folding a group brings its head to the top of the list, so an
 * opened one starts at its newest and a folded one stays where it was read
 */
pub fn toggle(group: &str) {
    expand::toggle(group);
    scroll::reveal(group);
}
