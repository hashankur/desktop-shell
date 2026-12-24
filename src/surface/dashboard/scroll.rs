mod thumb;

use std::sync::Mutex;

use amane::{Column, Padding, Rectangle, Service, Size, Stack, Start, Widget};

use crate::theme::{Theme, dash};

/*
 * where the list was last drawn and how far it goes, for the keys, which
 * come from outside the view that works it out
 */
static DRAWN: Mutex<(f32, f32)> = Mutex::new((0.0, 0.0));

/*
 * how far the notifications are scrolled, in pixels from the newest, or the
 * sender whose group was just opened or folded, which is brought to the top
 * until the wheel moves the list again. only one surface is open at a time,
 * so this starts over at the top every time the dashboard opens
 */
#[derive(Default)]
pub struct Scrolled {
    offset: f32,
    reveal: Option<String>,
}

impl Service for Scrolled {
    fn new() -> Self {
        Self::default()
    }

    // only changes through the wheel and the groups' heads
    fn listen() {}
}

pub fn reset() {
    let scrolled = Scrolled::read();
    let moved = scrolled.offset != 0.0 || scrolled.reveal.is_some();

    drop(scrolled);

    if moved {
        let mut scrolled = Scrolled::write();

        scrolled.offset = 0.0;
        scrolled.reveal = None;
    }

    thumb::flash();
}

/*
 * the group's place in the list is only known while the list is drawn, and a
 * view can't write, so this only names it; the view works out where it is
 */
pub fn reveal(sender: &str) {
    if Scrolled::read().reveal.as_deref() != Some(sender) {
        Scrolled::write().reveal = Some(sender.to_string());
    }

    thumb::flash();
}

// the sender to bring to the top, if one was just opened or folded
pub fn revealing() -> Option<String> {
    Scrolled::read().reveal.clone()
}

/*
 * the list in a window no taller than `room`, the wheel moving it. only as
 * tall as the list when it fits, so the space under a short one still closes
 * the dashboard. `top` is where the group being revealed starts, when there
 * is one. the list goes up by a negative padding, not a translate: a
 * clip trims hit areas where the layout put them, not where a transform
 * draws them, so a moved list would take clicks where it no longer is
 */
pub fn view(list: Column, width: f32, room: f32, top: Option<f32>, theme: &Theme) -> Rectangle {
    let content = match Widget::height(&list) {
        Size::Fixed(height) => height,
        Size::Parent => 0.0,
    };

    let shown = content.min(room.max(0.0));
    let farthest = (content - shown).max(0.0);

    // folding, unfolding and clearing change the list's height, so it is kept in range here
    let offset = top
        .unwrap_or_else(|| Scrolled::read().offset)
        .clamp(0.0, farthest);

    *DRAWN
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = (offset, farthest);

    let window = Rectangle::new()
        .width(width)
        .height(shown)
        .clip()
        .padding(Padding {
            top: -offset,
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
        })
        .align_child(Start, Start)
        .on_scroll(move |scroll| step(scroll.y, offset, farthest))
        .child(list);

    let frame = Rectangle::new().width(width).height(shown);

    if farthest <= 0.0 {
        return frame.child(window);
    }

    let thumb = thumb::view(offset, shown, content, width, theme);

    frame.child(Stack::new(vec![
        Box::new(thumb) as Box<dyn Widget>,
        Box::new(window),
    ]))
}

// the arrow keys, a few lines at a time
pub fn key(lines: f32) {
    let (drawn, farthest) = *DRAWN
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    step(lines, drawn, farthest);
}

/*
 * while a group is being revealed the list stands where the view put it, so
 * the wheel goes on from there and lets the group go
 */
fn step(lines: f32, drawn: f32, farthest: f32) {
    // at either end too, where the line is what says there is no more
    thumb::flash();

    let scrolled = Scrolled::read();
    let revealing = scrolled.reveal.is_some();
    let current = scrolled.offset;

    drop(scrolled);

    let from = if revealing { drawn } else { current };
    let next = moved(from, lines, farthest);

    if revealing || next != current {
        let mut scrolled = Scrolled::write();

        scrolled.offset = next;
        scrolled.reveal = None;
    }
}

// down is positive, and the list never goes past its newest or its oldest
fn moved(current: f32, lines: f32, farthest: f32) -> f32 {
    (current.clamp(0.0, farthest) + lines * dash::SCROLL_LINE).clamp(0.0, farthest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wheel_moves_the_list_within_its_ends() {
        let line = dash::SCROLL_LINE;

        assert_eq!(moved(0.0, 2.0, 1000.0), 2.0 * line);
        assert_eq!(moved(0.0, -3.0, 1000.0), 0.0);
        assert_eq!(moved(990.0, 5.0, 1000.0), 1000.0);
    }

    #[test]
    fn a_list_that_got_shorter_starts_from_its_new_end() {
        // scrolled far down, then a group was cleared
        assert_eq!(moved(800.0, -1.0, 300.0), 300.0 - dash::SCROLL_LINE);
    }

    #[test]
    fn touchpad_fractions_move_it_smoothly() {
        assert_eq!(moved(0.0, 0.25, 1000.0), 0.25 * dash::SCROLL_LINE);
    }
}
