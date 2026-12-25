use amane::{Center, Column, Parent, Rectangle, Row, Start, Text, Widget};

use super::view::{spacer, spent};
use crate::theme::{Theme, line, role, size, space, usage};
use crate::usage::name;

fn row_height() -> f32 {
    line(size::MD) + usage::SHARE
}

/*
 * the apps a day went to, the most used first: a name, its time, and a
 * thin line under them filled to its share of the whole day, so the lines
 * together come to one. the ones that don't fit are counted in a last line.
 *
 * every row is laid out, used or not: amane knows a hovered item by its
 * position among the window's rectangles, so with fewer above them the week's
 * bars would never hear the pointer leave after a click
 */
pub fn view(used: &[(String, u64)], total: u64, width: f32, theme: &Theme) -> Rectangle {
    let gaps = space::MD * usage::ROWS as f32;
    let height = row_height() * usage::ROWS as f32 + gaps + line(size::SM);

    let mut items: Vec<Box<dyn Widget>> = Vec::new();

    for index in 0..usage::ROWS {
        let row = match used.get(index) {
            Some((app, seconds)) => {
                let part = *seconds as f32 / total.max(1) as f32;

                row(&name(app), &spent(*seconds), width, part, theme)
            }
            None if index == 0 => blank("nothing counted", width, theme),
            None => blank("", width, theme),
        };

        items.push(Box::new(row));
        items.push(Box::new(spacer(space::MD)));
    }

    if let Some(rest) = rest(used) {
        items.push(Box::new(role::label(rest).color(theme.outline)));
    }

    Rectangle::new()
        .width(Parent)
        .height(height)
        .align_child(Start, Start)
        .child(Column::new(items).width(Parent))
}

fn row(name: &str, time: &str, width: f32, part: f32, theme: &Theme) -> Column {
    let name = role::row(name).color(theme.on_surface).elide();

    lines(name, time, share(width, part, theme), theme)
}

// a row's place with no app in it, the same rectangles with nothing drawn
fn blank(note: &str, width: f32, theme: &Theme) -> Column {
    let note = role::label(note).color(theme.on_surface_variant).elide();

    lines(note, "", share(width, 0.0, theme).opacity(0.0), theme)
}

fn lines(name: Text, time: &str, share: Rectangle, theme: &Theme) -> Column {
    let words = Row::new(vec![
        Box::new(name) as Box<dyn Widget>,
        Box::new(role::figure(time).color(theme.on_surface_variant)),
    ])
    .width(Parent)
    .gap(space::MD)
    .align(Center);

    Column::new(vec![
        Box::new(
            Rectangle::new()
                .width(Parent)
                .height(line(size::MD))
                .align_child(Start, Center)
                .child(words),
        ) as Box<dyn Widget>,
        Box::new(share),
    ])
    .width(Parent)
}

fn share(width: f32, part: f32, theme: &Theme) -> Rectangle {
    Rectangle::new()
        .width(width)
        .height(usage::SHARE)
        .fill(theme.outline_variant)
        .child(
            Rectangle::new()
                .width(width * part.min(1.0))
                .height(usage::SHARE)
                .fill(theme.on_surface_variant),
        )
}

// "4 more · 23m", for the apps past the last row
fn rest(used: &[(String, u64)]) -> Option<String> {
    let more = used.get(usage::ROWS..).filter(|more| !more.is_empty())?;
    let seconds: u64 = more.iter().map(|(_, seconds)| seconds).sum();

    Some(format!("{} more · {}", more.len(), spent(seconds)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_only_what_does_not_fit() {
        let used: Vec<(String, u64)> = (0..usage::ROWS + 2)
            .map(|index| (index.to_string(), 90))
            .collect();

        assert_eq!(rest(&used).as_deref(), Some("2 more · 3m"));
        assert_eq!(rest(&used[..usage::ROWS]), None);
        assert_eq!(rest(&[]), None);
    }
}
