use amane::{Center, Column, Parent, Rectangle, Row, Widget};

use super::handle::Handle;
use super::notes::Note;
use super::parts::{button, line, small, spacer, text_button};
use super::{expand, note, scroll};
use crate::hover;
use crate::theme::{Theme, dash, role, size, space};

/*
 * a sender with more than one notification, under one icon and a head that
 * names it, counts them, and holds what acts on all of them: unfolding and
 * clearing. folded, the newest shows in full with the next few summaries
 * peeking out under it, and there is no clear for it alone. unfolded, each
 * one in turn, newest first, with its own age and clear
 */
pub fn view(
    sender: &str,
    notes: &[Note],
    open: bool,
    theme: &Theme,
    monitor: &str,
    width: f32,
) -> Option<Rectangle> {
    let newest = notes.first()?;
    let text_width = note::text_width(width);

    let mut lines: Vec<Box<dyn Widget>> = vec![Box::new(head(
        sender, notes, open, theme, monitor, text_width,
    ))];

    if open {
        for (index, item) in notes.iter().enumerate() {
            // the first sits close under the head, the rest a step apart
            lines.push(Box::new(spacer(if index == 0 {
                space::SM
            } else {
                space::MD
            })));

            let mut parts: Vec<Box<dyn Widget>> =
                vec![Box::new(note::top(None, item, theme, monitor, text_width))];

            parts.extend(note::content(item, theme, monitor, text_width));

            lines.push(Box::new(note::clickable(
                item.handle,
                monitor,
                Column::new(parts).width(text_width),
            )));
        }
    } else {
        let content = Column::new(note::content(newest, theme, monitor, text_width));

        lines.push(Box::new(note::clickable(
            newest.handle,
            monitor,
            content.width(text_width),
        )));

        if let Some(peek) = peek(
            sender,
            notes.get(1..).unwrap_or_default(),
            theme,
            monitor,
            text_width,
        ) {
            lines.push(Box::new(spacer(space::XS)));
            lines.push(Box::new(peek));
        }
    }

    let column = Column::new(lines).width(text_width);

    Some(note::fixed(
        note::beside_icon(newest.icon.as_ref(), column, width),
        width,
    ))
}

/*
 * the sender and how many, then the newest's age while folded (unfolded,
 * each one has its own), then unfolding and clearing them all. "clear 3"
 * says it takes the whole group, where a lone one's "clear" takes one
 */
fn head(
    sender: &str,
    notes: &[Note],
    open: bool,
    theme: &Theme,
    monitor: &str,
    text_width: f32,
) -> Row {
    let count = notes.len();
    let tint = theme.on_surface_variant;

    let mut items: Vec<Box<dyn Widget>> = vec![
        Box::new(small(format!("{sender} · {count}"), tint)),
        Box::new(Rectangle::new().width(Parent).height(line(size::SM))),
    ];

    if let (false, Some(newest)) = (open, notes.first()) {
        items.push(Box::new(small(newest.age.as_str(), tint)));
    }

    let toggle = {
        let key = hover::key(monitor, &format!("dash/group/{sender}"));
        let name = sender.to_string();
        let text = if open { "show less" } else { "show all" };

        text_button(text, key, theme, move |_| toggle(&name))
    };

    let clear = {
        let key = hover::key(monitor, &format!("dash/group/{sender}/clear"));
        let handles: Vec<Handle> = notes.iter().map(|item| item.handle).collect();

        text_button(&format!("clear {count}"), key, theme, move |_| {
            Handle::dismiss_all(&handles)
        })
    };

    items.push(Box::new(toggle));
    items.push(Box::new(clear));

    Row::new(items)
        .gap(space::MD)
        .width(text_width)
        .align(Center)
}

// the older ones' summaries, a line each in the quietest tone, as a stack behind the newest; a click unfolds
fn peek(
    sender: &str,
    older: &[Note],
    theme: &Theme,
    monitor: &str,
    text_width: f32,
) -> Option<Rectangle> {
    if older.is_empty() {
        return None;
    }

    let key = hover::key(monitor, &format!("dash/group/{sender}/peek"));
    let color = hover::mix(&key, theme.outline, theme.primary);

    let lines: Vec<Box<dyn Widget>> = older
        .iter()
        .take(dash::PEEK)
        .map(|item| {
            Box::new(role::body(item.summary.as_str()).color(color).elide()) as Box<dyn Widget>
        })
        .collect();

    let name = sender.to_string();

    Some(button(
        Column::new(lines).width(text_width),
        key,
        move |_| toggle(&name),
    ))
}

/*
 * opening or folding a group brings its head to the top of the list, so an
 * opened one starts at its newest and a folded one stays where it was read
 */
fn toggle(sender: &str) {
    expand::toggle(sender);
    scroll::reveal(sender);
}
