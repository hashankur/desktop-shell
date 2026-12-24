use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::store::clean;
use super::{List, Task, api};
use crate::files;
use crate::theme;

// something done to the tasks here that google hasn't been told yet
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Done {
        list: String,
        id: String,
        done: bool,
    },
    Due {
        list: String,
        id: String,
        due: i64,
    },
    Add {
        local: String,
        list: String,
        title: String,
        due: Option<i64>,
    },
}

/*
 * the changes google hasn't taken yet, oldest first. they are kept in state
 * until it has, so one made while offline, or while the sign-in has run out,
 * is sent later instead of lost, over a restart too. none before the file
 * has been read
 */
static WAITING: Mutex<Option<Vec<Change>>> = Mutex::new(None);

fn path() -> PathBuf {
    theme::state_folder().join("tasks-waiting")
}

fn with<T>(act: impl FnOnce(&mut Vec<Change>) -> T) -> T {
    let mut waiting: MutexGuard<Option<Vec<Change>>> =
        WAITING.lock().unwrap_or_else(PoisonError::into_inner);

    act(waiting.get_or_insert_with(|| decode(&fs::read_to_string(path()).unwrap_or_default())))
}

fn save(waiting: &[Change]) {
    if waiting.is_empty() {
        let _ = fs::remove_file(path());
        return;
    }

    if let Err(error) = files::write_private(&path(), &encode(waiting)) {
        eprintln!("yohaku: failed to keep the task changes waiting: {error}");
    }
}

pub fn push(change: Change) {
    with(|waiting| {
        merge(waiting, change);
        save(waiting);
    });
}

pub fn waiting() -> Vec<Change> {
    with(|waiting| waiting.clone())
}

// whether it still waits: signing out or a newer change of the same task takes it away
pub fn holds(change: &Change) -> bool {
    with(|waiting| waiting.contains(change))
}

// google took it, or never will
pub fn settle(change: &Change) {
    with(|waiting| {
        waiting.retain(|kept| kept != change);
        save(waiting);
    });
}

pub fn clear() {
    with(|waiting| {
        waiting.clear();
        save(waiting);
    });
}

// only the last tick of a task matters, and its last date, so each takes the place of an earlier one
fn merge(waiting: &mut Vec<Change>, change: Change) {
    match &change {
        Change::Done { id, .. } => {
            waiting.retain(|kept| !matches!(kept, Change::Done { id: other, .. } if other == id));
        }

        Change::Due { id, .. } => {
            waiting.retain(|kept| !matches!(kept, Change::Due { id: other, .. } if other == id));
        }

        Change::Add { .. } => {}
    }

    waiting.push(change);
}

// google's tasks with what it hasn't been told yet on top, in the order they show
pub fn overlay(tasks: &mut Vec<Task>, lists: &[List]) {
    apply(tasks, &waiting());
    api::sort(tasks, lists);
}

fn apply(tasks: &mut Vec<Task>, waiting: &[Change]) {
    for change in waiting {
        match change {
            Change::Done { id, done, .. } => {
                if let Some(task) = tasks.iter_mut().find(|task| task.id == *id) {
                    task.done = *done;
                }
            }

            Change::Due { id, due, .. } => {
                if let Some(task) = tasks.iter_mut().find(|task| task.id == *id) {
                    task.due = Some(*due);
                }
            }

            Change::Add {
                local,
                list,
                title,
                due,
            } => tasks.push(Task {
                id: local.clone(),
                list: list.clone(),
                title: title.clone(),
                due: *due,
                // google puts a new task first in its list
                position: String::new(),
                done: false,
            }),
        }
    }
}

/*
 * one per line, tab separated: "done", 1 or 0, list, id; "due", day, list,
 * id; or "add", its id here, list, due day (empty for none), title
 */
fn encode(waiting: &[Change]) -> String {
    waiting
        .iter()
        .map(|change| match change {
            Change::Done { list, id, done } => {
                format!(
                    "done\t{}\t{}\t{}\n",
                    u8::from(*done),
                    clean(list),
                    clean(id)
                )
            }

            Change::Due { list, id, due } => {
                format!("due\t{due}\t{}\t{}\n", clean(list), clean(id))
            }

            Change::Add {
                local,
                list,
                title,
                due,
            } => {
                let due = due.map(|day| day.to_string()).unwrap_or_default();

                format!("add\t{local}\t{}\t{due}\t{}\n", clean(list), clean(title))
            }
        })
        .collect()
}

// a line that can't be read is left out
fn decode(text: &str) -> Vec<Change> {
    text.lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();

            match fields.as_slice() {
                ["done", done, list, id] => Some(Change::Done {
                    list: list.to_string(),
                    id: id.to_string(),
                    done: *done == "1",
                }),

                ["due", due, list, id] => Some(Change::Due {
                    list: list.to_string(),
                    id: id.to_string(),
                    due: due.parse().ok()?,
                }),

                ["add", local, list, due, title] => Some(Change::Add {
                    local: local.to_string(),
                    list: list.to_string(),
                    title: title.to_string(),
                    due: due.parse().ok(),
                }),

                _ => None,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tick(id: &str, done: bool) -> Change {
        Change::Done {
            list: String::from("main"),
            id: id.to_string(),
            done,
        }
    }

    fn moved(id: &str, due: i64) -> Change {
        Change::Due {
            list: String::from("main"),
            id: id.to_string(),
            due,
        }
    }

    fn added(title: &str, due: Option<i64>) -> Change {
        Change::Add {
            local: format!("local:{title}"),
            list: String::from("main"),
            title: title.to_string(),
            due,
        }
    }

    fn task(id: &str) -> Task {
        Task {
            id: id.to_string(),
            list: String::from("main"),
            title: id.to_string(),
            due: None,
            position: String::from("1"),
            done: false,
        }
    }

    #[test]
    fn survives_the_state_file() {
        let waiting = [
            tick("a", true),
            tick("b", false),
            moved("a", 20_446),
            added("buy milk", Some(20_445)),
            added("someday", None),
        ];

        assert_eq!(decode(&encode(&waiting)), waiting);
        assert_eq!(decode("done\t1\nnonsense\ndue\tsoon\tmain\ta\n\n"), []);
    }

    #[test]
    fn the_last_tick_of_a_task_replaces_the_one_before() {
        let mut waiting = vec![tick("a", true), added("milk", None), tick("b", true)];

        merge(&mut waiting, tick("a", false));

        assert_eq!(
            waiting,
            [added("milk", None), tick("b", true), tick("a", false)]
        );
    }

    #[test]
    fn the_last_date_of_a_task_replaces_the_one_before_and_leaves_its_tick() {
        let mut waiting = vec![moved("a", 10), tick("a", true), moved("b", 10)];

        merge(&mut waiting, moved("a", 11));

        assert_eq!(waiting, [tick("a", true), moved("b", 10), moved("a", 11)]);
    }

    #[test]
    fn a_moved_task_shows_its_new_date() {
        let mut tasks = vec![task("a"), task("b")];

        apply(&mut tasks, &[moved("a", 11), moved("gone", 11)]);

        let due: Vec<Option<i64>> = tasks.iter().map(|task| task.due).collect();

        assert_eq!(due, [Some(11), None]);
    }

    #[test]
    fn two_new_tasks_with_one_title_both_wait() {
        let mut waiting = Vec::new();

        merge(&mut waiting, added("milk", None));
        merge(&mut waiting, added("milk", None));

        assert_eq!(waiting.len(), 2);
    }

    #[test]
    fn what_waits_shows_over_what_google_sent() {
        let mut tasks = vec![task("a"), task("b")];

        apply(
            &mut tasks,
            &[tick("b", true), added("milk", None), tick("gone", true)],
        );

        let shown: Vec<(&str, bool)> = tasks
            .iter()
            .map(|task| (task.id.as_str(), task.done))
            .collect();

        assert_eq!(shown, [("a", false), ("b", true), ("local:milk", false)]);
    }
}
