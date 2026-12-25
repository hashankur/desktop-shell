mod query;
mod view;

use amane::{Key, Service};

pub use view::{Beside, Spec, list_height, view};

// one row: `id` is what picking it hands back, `name` and `description` are what it shows
#[derive(Clone, PartialEq)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub description: String,
}

// a label over a run of entries: pinned, recent, matches
pub struct Group {
    pub label: &'static str,
    pub entries: Vec<Entry>,
}

/*
 * the query and the chosen row of whichever list surface is open. only one
 * surface is open at a time, so they share this and opening one starts it over
 */
#[derive(Default, PartialEq)]
pub struct ListState {
    query: String,
    selected: usize,
}

impl Service for ListState {
    fn new() -> Self {
        Self::default()
    }

    // only changes through keys
    fn listen() {}
}

pub fn reset() {
    set(ListState::default());
}

// a write redraws the surface, so only a real change is written
fn set(next: ListState) {
    if *ListState::read() != next {
        *ListState::write() = next;
    }
}

pub fn query() -> String {
    ListState::read().query.clone()
}

// puts text in the query, as if typed, with the first row chosen
pub fn set_query(text: &str) {
    set(ListState {
        query: text.to_string(),
        selected: 0,
    });
}

// what a key did beyond editing the query and moving the selection
#[derive(Debug, PartialEq)]
pub enum Outcome {
    Edited,
    Enter,
    Tab,
    Ignored,
}

/*
 * typing goes straight to the search, up and down move the selection and
 * wrap; enter and tab are the surface's to act on. `count` says how many
 * rows a query shows, which the wrap needs
 */
pub fn handle(key: Key, count: impl Fn(&str) -> usize) -> Outcome {
    let state = ListState::read();
    let (mut query, mut selected) = (state.query.clone(), state.selected);

    // counting reads other services, so nothing is held while it does
    drop(state);

    match key {
        Key::Character(letter) => {
            query.push(letter);
            selected = 0;
        }

        // a leading space would search for nothing
        Key::Space if !query.is_empty() => {
            query.push(' ');
            selected = 0;
        }

        Key::Backspace => {
            query.pop();
            selected = 0;
        }

        Key::Down | Key::Up => {
            let rows = count(&query);

            if rows == 0 {
                return Outcome::Ignored;
            }

            let by = if key == Key::Down { 1 } else { rows - 1 };

            selected = (selected + by) % rows;
        }

        Key::Enter => return Outcome::Enter,

        Key::Tab => return Outcome::Tab,

        _ => return Outcome::Ignored,
    }

    set(ListState { query, selected });

    Outcome::Edited
}

// the chosen row of the groups the list shows
pub fn picked(groups: Vec<Group>) -> Option<Entry> {
    let selected = ListState::read().selected;

    groups
        .into_iter()
        .flat_map(|group| group.entries)
        .nth(selected)
}

// the chosen row, without taking the groups
pub fn chosen(groups: &[Group]) -> Option<&Entry> {
    let selected = selected();

    groups.iter().flat_map(|group| &group.entries).nth(selected)
}

// which row is chosen, counted down through every group
pub fn selected() -> usize {
    ListState::read().selected
}

pub fn count(groups: &[Group]) -> usize {
    groups.iter().map(|group| group.entries.len()).sum()
}
