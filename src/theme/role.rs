use amane::{Text, Weight};

use super::{MONO, SANS, size, weight};

/*
 * the kinds of text a surface is made of: each is a font, a size and a
 * weight from the scale, and the caller adds the colour. a surface asks
 * for a role instead of choosing a size, so a role looks alike everywhere
 */

fn set(text: impl Into<String>, font: &str, size: f32, weight: Weight) -> Text {
    Text::new(text).font(font).size(size).weight(weight)
}

// small words around a value: a label, a hint, a meta line
pub fn label(text: impl Into<String>) -> Text {
    set(text, SANS, size::SM, weight::MEDIUM)
}

// the smallest text, only for a unit after a bar value
pub fn unit(text: impl Into<String>) -> Text {
    set(text, SANS, size::XS, weight::MEDIUM)
}

// numbers that change in place or line up in a column, in the mono so they don't shift
pub fn figure(text: impl Into<String>) -> Text {
    set(text, MONO, size::SM, weight::MEDIUM)
}

// small text in the sans: the bar's values and titles
pub fn small(text: impl Into<String>) -> Text {
    set(text, SANS, size::SM, weight::MEDIUM)
}

// running text
pub fn body(text: impl Into<String>) -> Text {
    set(text, SANS, size::BASE, weight::MEDIUM)
}

// a line of a list
pub fn row(text: impl Into<String>) -> Text {
    set(text, SANS, size::MD, weight::MEDIUM)
}

// a block's heading
pub fn heading(text: impl Into<String>) -> Text {
    set(text, SANS, size::LG, weight::SEMIBOLD)
}

// a title
pub fn title(text: impl Into<String>) -> Text {
    set(text, SANS, size::XL, weight::SEMIBOLD)
}

// the large element of a surface, never light
pub fn display(text: impl Into<String>) -> Text {
    set(text, SANS, size::DISPLAY, weight::BOLD)
}

// what is typed into a surface, large and light so the caret and the letters read as one line
pub fn query(text: impl Into<String>, size: f32) -> Text {
    set(text, SANS, size, weight::LIGHT)
}
