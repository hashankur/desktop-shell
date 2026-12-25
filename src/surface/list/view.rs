use amane::{
    Center, Column, End, Monitor, Padding, Parent, Pointer, Rectangle, Row, Service, Start, Text,
    Widget, children,
};

use super::query::query_line;
use super::{Entry, Group, ListState};
use crate::hover;
use crate::text::shorten;
use crate::theme::{LEADING_DISPLAY, Theme, grid, line, list, role, size, space};

// what a list surface shows: its ghost word, its rows, its key hints, and what picking a row does.
// `long_query` sets what is typed smaller, for a query that is a sentence rather than a name
pub struct Spec<'a> {
    pub placeholder: &'a str,
    pub groups: Vec<Group>,
    pub hints: &'a [&'a str],
    pub pick: fn(&str),
    pub long_query: bool,

    // a wider list with the notes in a column of their own, for notes that are sentences
    pub aligned: bool,

    // what would complete the typed text to the chosen row
    pub completion: Option<String>,

    // something shown beside the list, level with its top, like the clipboard's preview
    pub beside: Option<Beside>,
}

// a block that starts after `column` grid columns and spans `columns`, as tall as the list or shorter
pub struct Beside {
    pub column: u32,
    pub columns: u32,
    pub content: Rectangle,
}

// the list's fixed height, which anything shown beside it keeps to
pub fn list_height() -> f32 {
    line(size::MD) * list::ROWS + space::MD * 2.0
}

/*
 * bottom left, on the grid's first columns, as the design table says.
 * the list has a fixed height, so the query above it stays where it is
 * however many results there are
 */
pub fn view(theme: &Theme, monitor: &Monitor, mut spec: Spec) -> Rectangle {
    let state = ListState::read();
    let (query, selected) = (state.query.clone(), state.selected);
    drop(state);

    let screen = monitor.width as f32;

    let (columns, chars) = if spec.aligned {
        (list::WIDE_COLUMNS, list::WIDE_QUERY_CHARS)
    } else {
        (list::COLUMNS, list::QUERY_CHARS)
    };

    let width = grid::span(columns, screen);

    let name_width = spec.aligned.then(|| grid::span(list::NAME_COLUMNS, screen));

    let (query_size, chars) = if spec.long_query {
        (size::XL, list::LONG_QUERY_CHARS)
    } else {
        (size::DISPLAY, chars)
    };

    let query_height = size::DISPLAY * LEADING_DISPLAY;
    let list_height = list_height();
    let meta_height = line(size::SM);

    let total = query_height + space::LG + list_height + space::MD + meta_height;

    let column = Column::new(children![
        query_line(
            &query,
            spec.completion.as_deref(),
            spec.placeholder,
            query_size,
            chars,
            theme,
            query_height
        ),
        spacer(space::LG),
        results(
            &spec,
            selected,
            theme,
            &monitor.name,
            name_width,
            list_height
        ),
        spacer(space::MD),
        meta(spec.hints, theme, meta_height),
    ])
    .width(width);

    /*
     * a click anywhere on the surface closes it through the scrim below, so
     * the block takes its own clicks and does nothing with them
     */
    let block = Rectangle::new()
        .width(width)
        .height(total)
        .on_click(|_| {})
        .child(column);

    let content = match spec.beside.take() {
        Some(beside) => next_to(block, beside, query_height + space::LG, width, screen),
        None => Row::new(children![block]),
    };

    Rectangle::new()
        .width(Parent)
        .height(Parent)
        .padding(Padding {
            top: grid::MARGIN,
            right: grid::MARGIN,
            bottom: grid::MARGIN,
            left: grid::MARGIN,
        })
        .align_child(Start, End)
        .child(content)
}

// the list block, then the other block from its own grid column, starting `top` down
fn next_to(block: Rectangle, beside: Beside, top: f32, block_width: f32, screen_width: f32) -> Row {
    let start = grid::span(beside.column, screen_width) + grid::GUTTER;

    let gap = Rectangle::new().width(start - block_width).height(1.0);

    let width = grid::span(beside.columns, screen_width);

    let column = Column::new(children![spacer(top), beside.content]).width(width);

    Row::new(children![block, gap, column])
}

fn spacer(height: f32) -> Rectangle {
    Rectangle::new().width(Parent).height(height)
}

// the groups' labels and rows, in a block that is always the same height
fn results(
    spec: &Spec,
    selected: usize,
    theme: &Theme,
    monitor: &str,
    name_width: Option<f32>,
    height: f32,
) -> Rectangle {
    let mut items: Vec<Box<dyn Widget>> = Vec::new();

    let mut index = 0;

    for (position, group) in spec.groups.iter().enumerate() {
        if position > 0 {
            items.push(Box::new(spacer(space::MD)));
        }

        items.push(Box::new(label(group, theme)));

        for entry in &group.entries {
            let chosen = index == selected;

            items.push(Box::new(row(
                entry, index, chosen, spec.pick, theme, monitor, name_width,
            )));

            index += 1;
        }
    }

    Rectangle::new()
        .width(Parent)
        .height(height)
        .clip()
        .child(Column::new(items).width(Parent))
}

fn label(group: &Group, theme: &Theme) -> Text {
    role::label(group.label.to_uppercase()).color(theme.on_surface_variant)
}

// the chosen row and the one under the pointer both turn primary, as every hover does
fn row(
    entry: &Entry,
    index: usize,
    selected: bool,
    pick: fn(&str),
    theme: &Theme,
    monitor: &str,
    name_width: Option<f32>,
) -> Rectangle {
    let key = hover::key(monitor, &format!("list/{index}"));

    let name_color = hover::mix_selected(&key, selected, theme.on_surface, theme.primary);
    let note_color = hover::mix_selected(&key, selected, theme.outline, theme.primary);

    let name = role::row(entry.name.clone()).color(name_color).elide();

    // with a column each, both are cut to their own width; otherwise the note sits at the right
    let items: Vec<Box<dyn Widget>> = match name_width {
        Some(width) => vec![
            Box::new(
                Rectangle::new()
                    .width(width)
                    .height(line(size::MD))
                    .align_child(Start, Center)
                    .child(name),
            ),
            Box::new(
                role::small(entry.description.clone())
                    .color(note_color)
                    .elide(),
            ),
        ],
        None => vec![
            Box::new(name),
            Box::new(
                role::small(shorten(&entry.description, list::DESCRIPTION_CHARS)).color(note_color),
            ),
        ],
    };

    let gap = if name_width.is_some() {
        grid::GUTTER
    } else {
        space::MD
    };

    let target = entry.id.clone();

    Rectangle::new()
        .width(Parent)
        .height(line(size::MD))
        .cursor(Pointer)
        .on_hover(move |inside| hover::set(&key, inside))
        .on_click(move |_| pick(&target))
        .align_child(Start, Center)
        .child(Row::new(items).width(Parent).gap(gap).align(Center))
}

// what the keys do, in the dim text tone
fn meta(hints: &[&str], theme: &Theme, height: f32) -> Rectangle {
    let items: Vec<Box<dyn Widget>> = hints
        .iter()
        .map(|hint| Box::new(role::label(*hint).color(theme.outline)) as Box<dyn Widget>)
        .collect();

    Rectangle::new()
        .width(Parent)
        .height(height)
        .align_child(Start, Center)
        .child(Row::new(items).gap(space::LG))
}
