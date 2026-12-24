use amane::{Center, Color, End, Parent, Rectangle, Row, Start, Widget};

use crate::text::shorten;
use crate::theme::{Theme, list, role, space};

/*
 * the one large element: what is typed, with a caret, or the ghost word
 * before anything is. `rest` is what would complete the typed text to the
 * chosen row, shown after the caret in the ghost's tone
 */
pub fn query_line(
    query: &str,
    rest: Option<&str>,
    placeholder: &str,
    size: f32,
    chars: usize,
    theme: &Theme,
    height: f32,
) -> Rectangle {
    // thin, so it isn't read as a letter of the word beside it
    let caret = Rectangle::new()
        .width(list::CARET_WIDTH)
        .height(size * list::CARET_HEIGHT)
        .fill(theme.primary);

    let large = |text: String, color: Color| role::query(text, size).color(color);

    let mut items: Vec<Box<dyn Widget>> = Vec::new();

    if query.is_empty() {
        items.push(Box::new(caret));
        items.push(Box::new(Rectangle::new().width(space::XS).height(1.0)));
        items.push(Box::new(large(placeholder.to_string(), theme.outline)));
    } else {
        items.push(Box::new(large(tail(query, chars), theme.on_surface)));
        items.push(Box::new(caret));

        // only as much of the completion as the line has room left for
        let room = chars.saturating_sub(query.chars().count());

        if let Some(rest) = rest.filter(|_| room > 0) {
            items.push(Box::new(large(shorten(rest, room), theme.outline)));
        }
    }

    Rectangle::new()
        .width(Parent)
        .height(height)
        .align_child(Start, End)
        .child(Row::new(items).align(Center))
}

// the part of a long query that still fits, marked with an ellipsis
fn tail(text: &str, limit: usize) -> String {
    let count = text.chars().count();

    if count <= limit {
        return text.to_string();
    }

    let kept: String = text.chars().skip(count - limit.saturating_sub(1)).collect();

    format!("…{kept}")
}
