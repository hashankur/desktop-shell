use amane::{Rectangle, Text};

use crate::theme::{Theme, dash, role};

/*
 * the body wrapped to the column. folded, it is cut after a few lines, with
 * a "…" where it was; open, after many more, so one long message can't
 * push the rest off the screen. a wrapped text with no line limit can't
 * report its height, so every height is measured
 */
pub fn body(text: &str, width: f32, open: bool, theme: &Theme) -> Rectangle {
    let lines = if open {
        dash::BODY_LINES_OPEN
    } else {
        dash::BODY_LINES
    };

    let shown = wrapped(text, lines).color(theme.on_surface_variant).elide();

    Rectangle::new()
        .width(width)
        .height(shown.height_in(width))
        .child(shown)
}

// whether there is more than the folded body shows, which is when there is something to open
pub fn is_cut(text: &str, width: f32) -> bool {
    !text.is_empty()
        && wrapped(text, usize::MAX).height_in(width)
            > wrapped(text, dash::BODY_LINES).height_in(width)
}

fn wrapped(text: &str, lines: usize) -> Text {
    role::body(text).wrap().max_lines(lines)
}
