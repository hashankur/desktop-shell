use amane::{
    Button, Center, Column, Notifications, Parent, Pointer, Rectangle, Row, Size, Widget, children,
};

use super::body::{self, body};
use super::handle::Handle;
use super::notes::Note;
use super::parts::{line, small, spacer, text_button};
use super::row::{beside_icon, clear, counted, fixed, icon_place, text_width, when};
use super::{expand, group};
use crate::hover;
use crate::theme::{Theme, role, size, space, weight};

// what a click on a notification does; one with nothing to do takes no clicks
#[derive(Clone)]
pub enum Click {
    // runs its default action and closes the dashboard
    Open,
    // shows the whole body, or folds it again
    Body,
    // unfolds the group it is the newest of
    Unfold(String),
}

/*
 * a notification from a sender with no others that day: its icon, who, when
 * and its clear, then what every notification shows (see `content`)
 */
pub fn single(note: &Note, who: &str, theme: &Theme, monitor: &str, width: f32) -> Rectangle {
    let text_width = text_width(width);

    let mut head: Vec<Box<dyn Widget>> = vec![
        Box::new(small(who, theme.on_surface_variant)),
        Box::new(Rectangle::new().width(Parent).height(line(size::SM))),
    ];

    head.extend(ending(note, theme, monitor));

    let head = Row::new(head)
        .gap(space::SM)
        .width(text_width)
        .align(Center);

    let mut lines: Vec<Box<dyn Widget>> = vec![Box::new(head)];

    lines.extend(content(note, None, theme, monitor, text_width));

    let row = beside_icon(
        note.icon.as_ref(),
        Column::new(lines).width(text_width),
        theme,
        width,
    );

    clickable(note, click(note, text_width), monitor, fixed(row, width))
}

// one of an unfolded group, whose head already says who: its time and clear end its first line
pub fn entry(note: &Note, theme: &Theme, monitor: &str, text_width: f32) -> Rectangle {
    let ending = Row::new(ending(note, theme, monitor))
        .gap(space::SM)
        .align(Center);

    let lines = content(note, Some(ending), theme, monitor, text_width);

    clickable(
        note,
        click(note, text_width),
        monitor,
        Column::new(lines).width(text_width),
    )
}

/*
 * when it came, and its own clear, which takes its repeats too. the place
 * a group has its arrow in is left empty, so every time in the list lines up
 */
fn ending(note: &Note, theme: &Theme, monitor: &str) -> Vec<Box<dyn Widget>> {
    vec![
        Box::new(when(note, theme)),
        Box::new(icon_place(spacer(0.0))),
        Box::new(clear(
            &format!("dash/note/{}/clear", note.handle.tag()),
            note.handles(),
            theme,
            monitor,
        )),
    ]
}

/*
 * the summary, with what ends its line when something does, the body cut
 * after a couple of lines with a way to unfold it, and the buttons it asked for
 */
pub fn content(
    note: &Note,
    ending: Option<Row>,
    theme: &Theme,
    monitor: &str,
    text_width: f32,
) -> Vec<Box<dyn Widget>> {
    let handle = note.handle;
    let tag = handle.tag();
    let key = key(handle, monitor);

    let summary = role::row(note.summary.as_str())
        .weight(weight::SEMIBOLD)
        .color(hover::mix(&key, theme.on_surface, theme.primary));

    let mut lines: Vec<Box<dyn Widget>> = Vec::new();

    match ending {
        None => lines.push(Box::new(counted(
            summary,
            note.count(),
            size::MD,
            theme.outline,
            text_width,
        ))),

        Some(ending) => {
            let taken = match Widget::width(&ending) {
                Size::Fixed(width) => width + space::MD,
                Size::Parent => 0.0,
            };

            let room = (text_width - taken).max(0.0);

            let title = Rectangle::new()
                .width(Parent)
                .height(line(size::MD))
                .child(counted(
                    summary,
                    note.count(),
                    size::MD,
                    theme.outline,
                    room,
                ));

            lines.push(Box::new(
                Row::new(children![title, ending])
                    .width(text_width)
                    .align(Center),
            ));
        }
    }

    if !note.body.is_empty() {
        let open = expand::is_note_open(handle);

        lines.push(Box::new(body(&note.body, text_width, open, theme)));

        // a body that fits in the folded lines has nothing to open
        if body::is_cut(&note.body, text_width) {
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

// what a click on it does by itself, out of a group: its action, else the rest of its body
fn click(note: &Note, text_width: f32) -> Option<Click> {
    if note.opens {
        return Some(Click::Open);
    }

    body::is_cut(&note.body, text_width).then_some(Click::Body)
}

/*
 * a left click never clears: reading an old notification must not cost it.
 * a right click clears it. the summary brightens under the pointer when
 * there is something a left click does
 */
pub fn clickable(
    note: &Note,
    click: Option<Click>,
    monitor: &str,
    child: impl Widget + 'static,
) -> Rectangle {
    let key = key(note.handle, monitor);
    let (handle, repeats, handles) = (note.handle, note.repeats.clone(), note.handles());

    let mut area = Rectangle::new()
        .width(Widget::width(&child))
        .height(Widget::height(&child));

    if click.is_some() {
        area = area
            .cursor(Pointer)
            .on_hover(move |inside| hover::set(&key, inside));
    }

    area.on_click(move |button| match (button, &click) {
        (Button::Right | Button::Middle, _) => Handle::clear(&handles),

        // the ones it stands for are dealt with too
        (Button::Left, Some(Click::Open)) => {
            if !repeats.is_empty() {
                Handle::clear(&repeats);
            }

            handle.open();
        }

        (Button::Left, Some(Click::Body)) => expand::toggle_note(handle),
        (Button::Left, Some(Click::Unfold(name))) => group::toggle(name),
        (Button::Left, None) => {}
    })
    .child(child)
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
