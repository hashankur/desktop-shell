mod commands;
mod history;
mod task;

use amane::{Apps, DesktopApp, Key, Monitor, Rectangle, Service};

use super::list::{self, Entry, Group, Outcome, Spec};
use super::{Kind, Surface, search};
use crate::theme::Theme;

// how many results fit the surface's fixed list
const RESULTS: usize = 9;

fn entry(app: &DesktopApp) -> Entry {
    Entry {
        // apps are told apart by name, which is what the pins and recents store
        id: app.name().to_string(),
        name: app.name().to_string(),
        description: app.description().unwrap_or_default().to_string(),
    }
}

/*
 * what the list shows. an empty query shows the pinned apps, then the
 * recent ones; a query shows the best matches, and one starting with >
 * lists commands instead. amane's app scan starts empty and takes a few
 * seconds, so an empty list says so instead of looking broken
 */
fn groups(query: &str) -> Vec<Group> {
    if let Some(rest) = query.strip_prefix(commands::PREFIX) {
        return commands::groups(rest);
    }

    let apps = Apps::read();
    let apps = apps.list();

    if apps.is_empty() {
        return vec![Group {
            label: "apps are loading",
            entries: Vec::new(),
        }];
    }

    if query.is_empty() {
        return resting(apps);
    }

    let mut scored: Vec<(f32, &DesktopApp)> = apps
        .iter()
        .filter_map(|app| search::score(query, app.name()).map(|score| (score, app)))
        .collect();

    scored.sort_by(|a, b| b.0.total_cmp(&a.0));

    let entries: Vec<Entry> = scored
        .into_iter()
        .take(RESULTS)
        .map(|(_, app)| entry(app))
        .collect();

    let label = if entries.is_empty() {
        "nothing matches"
    } else {
        "matches"
    };

    vec![Group { label, entries }]
}

// pinned, then recent without the pinned ones; the first apps alphabetically when there is neither
fn resting(apps: &[DesktopApp]) -> Vec<Group> {
    let find = |name: &String| apps.iter().find(|app| app.name() == name.as_str());

    let pinned_names = history::pinned();

    let pinned: Vec<Entry> = pinned_names.iter().filter_map(find).map(entry).collect();

    let recent: Vec<Entry> = history::recent()
        .iter()
        .filter(|name| !pinned_names.contains(name))
        .filter_map(find)
        .map(entry)
        .take(RESULTS.saturating_sub(pinned.len()))
        .collect();

    let mut groups = Vec::new();

    if !pinned.is_empty() {
        groups.push(Group {
            label: "pinned",
            entries: pinned.into_iter().take(RESULTS).collect(),
        });
    }

    if !recent.is_empty() {
        groups.push(Group {
            label: "recent",
            entries: recent,
        });
    }

    if groups.is_empty() {
        groups.push(Group {
            label: "apps",
            entries: apps.iter().take(RESULTS).map(entry).collect(),
        });
    }

    groups
}

// a query starting with > makes the launcher a command list
fn commanding(query: &str) -> bool {
    query.starts_with(commands::PREFIX)
}

// a query that is writing a task, not looking for something
fn tasking(query: &str) -> bool {
    query
        .strip_prefix(commands::PREFIX)
        .is_some_and(|command| task::words(command).is_some())
}

// what would finish the typed name, or command, as the chosen row's
fn completion(query: &str, groups: &[Group]) -> Option<String> {
    if tasking(query) {
        return None;
    }

    let typed = query
        .strip_prefix(commands::PREFIX)
        .map_or(query, str::trim_start);

    if typed.is_empty() {
        return None;
    }

    let entry = list::chosen(groups)?;

    search::rest(typed, &entry.name).map(str::to_string)
}

pub fn view(theme: &Theme, monitor: &Monitor) -> Rectangle {
    let query = list::query();

    let found = groups(&query);
    let completion = completion(&query, &found);

    let mut hints = if commanding(&query) {
        vec!["↵ run", "esc close"]
    } else {
        vec!["↵ open", "> commands", "tab clipboard", "esc close"]
    };

    if completion.is_some() {
        hints.insert(1, "→ complete");
    }

    let spec = if tasking(&query) {
        Spec {
            placeholder: "task",
            groups: found,
            hints: &["↵ add or tick", "end with a date: sat, 20 nov", "esc close"],
            pick: commands::run,
            long_query: true,
            aligned: false,
            completion,
            beside: None,
        }
    } else if commanding(&query) {
        Spec {
            placeholder: "apps",
            groups: found,
            hints: &hints,
            pick: commands::run,
            long_query: false,
            aligned: true,
            completion,
            beside: None,
        }
    } else {
        Spec {
            placeholder: "apps",
            groups: found,
            hints: &hints,
            pick: launch,
            long_query: false,
            aligned: true,
            completion,
            beside: None,
        }
    };

    list::view(theme, monitor, spec)
}

// starts the app, remembers it, and closes the surface
fn launch(name: &str) {
    if let Some(app) = Apps::read().list().iter().find(|app| app.name() == name) {
        app.launch();
    }

    history::record(name);

    Surface::close();
}

pub fn key(key: Key) {
    // right takes the completion into the query
    if key == Key::Right {
        let query = list::query();

        if let Some(rest) = completion(&query, &groups(&query)) {
            list::set_query(&format!("{query}{rest}"));
        }

        return;
    }

    match list::handle(key, |query| list::count(&groups(query))) {
        Outcome::Enter => {
            let query = list::query();

            if let Some(entry) = list::picked(groups(&query)) {
                if commanding(&query) {
                    commands::run(&entry.id);
                } else {
                    launch(&entry.id);
                }
            }
        }

        Outcome::Tab => Surface::open(Kind::Clipboard),

        Outcome::Edited | Outcome::Ignored => {}
    }
}
