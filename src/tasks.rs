mod api;
pub mod due;
mod ipc;
mod queue;
mod store;

use std::sync::{Condvar, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use amane::Service;

use crate::backoff::Backoff;
use crate::clock::utc_now;
use crate::google::{self, Credentials, Failure};

pub use ipc::ipc;

use queue::Change;

// how often tasks are fetched again
const REFRESH: Duration = Duration::from_secs(15 * 60);

// opening the dashboard fetches again if the last fetch is older than this
const STALE: Duration = Duration::from_secs(5 * 60);

// a task added here that google hasn't given an id yet
const LOCAL: &str = "local:";

#[derive(Clone, Debug, PartialEq)]
pub struct List {
    pub id: String,
    pub title: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Task {
    pub id: String,
    // the id of the list it's in
    pub list: String,
    pub title: String,
    // a local day, like Clock::days; none for a task without a date
    pub due: Option<i64>,
    // google's order within the list, as text that sorts
    pub position: String,
    /*
     * ticked off here since the last fetch. a fetch only brings open
     * tasks, so a ticked one stays, ticked, until the next, and can be
     * unticked until then
     */
    pub done: bool,
}

/*
 * google tasks: every list and its open tasks. like the calendar it starts
 * with what the last fetch saved, and a failed fetch keeps it. changes
 * show at once and go to google on the fetching thread, and wait in state
 * until it takes them (see queue.rs); one it turns down is put right by
 * fetching again. nothing shows until the user has signed in with tasks
 * allowed
 */
#[derive(Default)]
pub struct Tasks {
    lists: Vec<List>,
    tasks: Vec<Task>,
    ready: bool,
}

impl Service for Tasks {
    fn new() -> Self {
        let ready = allowed();
        let (lists, tasks) = if ready {
            let (lists, mut tasks) = store::load();

            queue::overlay(&mut tasks, &lists);

            (lists, tasks)
        } else {
            Default::default()
        };

        Self {
            lists,
            tasks,
            ready,
        }
    }

    /*
     * sends the changes waiting, ones from an earlier run too, then fetches
     * when asked or when the saved tasks are older than the refresh
     * interval, then every interval, or sooner after a failure
     */
    fn listen() {
        let mut fetching = store::fetched_at()
            .and_then(|at| at.elapsed().ok())
            .is_none_or(|age| age >= REFRESH);

        let mut backoff = Backoff::default();

        loop {
            let (all_sent, refused) = send_waiting();
            let fetched = !(fetching || refused) || fetch();

            backoff.note(all_sent && fetched);

            let (lock, signal) = &WAKE;
            let waiting = lock.lock().unwrap_or_else(PoisonError::into_inner);

            let (mut waiting, timeout) = signal
                .wait_timeout_while(waiting, backoff.wait(REFRESH), |asked| {
                    !asked.fetch && !asked.send
                })
                .unwrap_or_else(PoisonError::into_inner);

            fetching = std::mem::take(&mut *waiting).fetch || timeout.timed_out();
        }
    }
}

impl Tasks {
    pub fn ready(&self) -> bool {
        self.ready
    }

    pub fn lists(&self) -> &[List] {
        &self.lists
    }

    // open tasks, and ones ticked off since the last fetch, soonest due first
    pub fn tasks(&self) -> &[Task] {
        &self.tasks
    }

    // a list's name, for saying where a task is
    pub fn list_title(&self, id: &str) -> &str {
        self.lists
            .iter()
            .find(|list| list.id == id)
            .map_or("", |list| list.title.as_str())
    }

    // the list google's apps add to: the first one, "my tasks" unless renamed
    pub fn default_list(&self) -> Option<&List> {
        self.lists.first()
    }
}

// signed in, with tasks among what google granted
fn allowed() -> bool {
    Credentials::load()
        .is_some_and(|credentials| credentials.signed_in() && credentials.granted(google::TASKS))
}

// what the fetching thread is asked to do when it wakes
#[derive(Default)]
struct Asked {
    fetch: bool,
    send: bool,
}

static WAKE: (Mutex<Asked>, Condvar) = (
    Mutex::new(Asked {
        fetch: false,
        send: false,
    }),
    Condvar::new(),
);

// why the last fetch or change failed and when, for the ipc status
static PROBLEM: Mutex<Option<(i64, &'static str)>> = Mutex::new(None);

// wakes the fetching thread, which always sends what waits first
fn wake(fetch: bool) {
    let (lock, signal) = &WAKE;
    let mut asked = lock.lock().unwrap_or_else(PoisonError::into_inner);

    asked.fetch |= fetch;
    asked.send = true;

    drop(asked);
    signal.notify_one();
}

fn problem(what: Option<&'static str>) {
    *PROBLEM.lock().unwrap_or_else(PoisonError::into_inner) = what.map(|what| (utc_now(), what));
}

/*
 * ticks a task off or back on. it shows at once and goes to google after.
 * a task added a moment ago waits for google's id before it can change
 */
pub fn toggle(id: &str) {
    if id.starts_with(LOCAL) {
        return;
    }

    let mut tasks = Tasks::write();

    let Some(task) = tasks.tasks.iter_mut().find(|task| task.id == id) else {
        return;
    };

    task.done = !task.done;

    // queued before the tasks are let go, so a fetch landing now can't undo it on screen
    queue::push(Change::Done {
        list: task.list.clone(),
        id: task.id.clone(),
        done: task.done,
    });

    drop(tasks);
    wake(false);
}

// moves a task to another day, shown at once and sent after like a tick
pub fn move_to(id: &str, day: i64) {
    if id.starts_with(LOCAL) {
        return;
    }

    let mut tasks = Tasks::write();

    let Some(task) = tasks.tasks.iter_mut().find(|task| task.id == id) else {
        return;
    };

    task.due = Some(day);

    queue::push(Change::Due {
        list: task.list.clone(),
        id: task.id.clone(),
        due: day,
    });

    let lists = tasks.lists.clone();
    api::sort(&mut tasks.tasks, &lists);

    drop(tasks);
    wake(false);
}

// adds a task to a list; it shows at once, and google gives it its id after
pub fn add(list: &str, title: &str, due: Option<i64>) {
    let title = title.trim();

    if title.is_empty() || !Tasks::read().ready {
        return;
    }

    // the time tells it from every other one waiting, from an earlier run too
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos());

    let mut tasks = Tasks::write();

    let task = Task {
        id: format!("{LOCAL}{nanos}"),
        list: list.to_string(),
        title: title.to_string(),
        due,
        // google puts a new task first in its list
        position: String::new(),
        done: false,
    };

    queue::push(Change::Add {
        local: task.id.clone(),
        list: task.list.clone(),
        title: task.title.clone(),
        due,
    });

    tasks.tasks.push(task);

    let lists = tasks.lists.clone();
    api::sort(&mut tasks.tasks, &lists);

    drop(tasks);
    wake(false);
}

/*
 * sends every change waiting. one that can work later stays, and one google
 * refuses goes, since it would be refused forever. whether all of them are
 * out of the way, and whether any was refused, which a fetch puts right
 */
fn send_waiting() -> (bool, bool) {
    let (mut all_sent, mut refused) = (true, false);

    if !allowed() {
        return (all_sent, refused);
    }

    for change in queue::waiting() {
        // signing out, or another click on the same task, may have taken it back meanwhile
        if !queue::holds(&change) {
            continue;
        }

        match send(&change) {
            Ok(()) => queue::settle(&change),

            Err((Failure::Later, what)) => {
                problem(Some(what));
                all_sent = false;
            }

            Err((Failure::Refused, what)) => {
                eprintln!("yohaku: google refused a task change: {what}");
                problem(Some(what));
                queue::settle(&change);
                refused = true;
            }
        }
    }

    (all_sent, refused)
}

/*
 * a new task whose reply was lost on the way is sent again and ends up twice,
 * since google has no way to tell them apart; better than not at all
 */
fn send(change: &Change) -> Result<(), (Failure, &'static str)> {
    match change {
        Change::Done { list, id, done } => api::set_done(list, id, *done, utc_now()),
        Change::Due { list, id, due } => api::set_due(list, id, *due, utc_now()),

        Change::Add {
            local,
            list,
            title,
            due,
        } => {
            let id = api::add(list, title, *due, utc_now())?;
            let waiting = Tasks::read().tasks.iter().any(|task| task.id == *local);

            if waiting {
                let mut tasks = Tasks::write();

                if let Some(task) = tasks.tasks.iter_mut().find(|task| task.id == *local) {
                    task.id = id;
                }
            }

            Ok(())
        }
    }
}

/*
 * every list and open task, with the changes still waiting on top, so one
 * that lands before they are sent doesn't undo them on screen. false when it
 * failed; with nothing to fetch, or signed out meanwhile, it didn't
 */
fn fetch() -> bool {
    if !allowed() {
        if Tasks::read().ready {
            Tasks::write().ready = false;
        }

        return true;
    }

    let account = google::account();

    let (lists, tasks) = match api::everything(utc_now()) {
        Ok(fetched) => fetched,
        Err(what) => {
            problem(Some(what));
            return false;
        }
    };

    google::while_same(account, || keep(lists, tasks));

    true
}

fn keep(lists: Vec<List>, tasks: Vec<Task>) {
    problem(None);
    store::save(&lists, &tasks);

    let mut shown = tasks.clone();
    queue::overlay(&mut shown, &lists);

    let current = Tasks::read();
    let changed = current.lists != lists || current.tasks != shown || !current.ready;
    drop(current);

    if changed {
        let mut current = Tasks::write();

        // again now that nothing can click in between
        let mut shown = tasks;
        queue::overlay(&mut shown, &lists);

        *current = Tasks {
            lists,
            tasks: shown,
            ready: true,
        };
    }
}

// asks for a fetch when the dashboard opens, unless one happened recently
pub fn refresh_if_stale() {
    let stale = store::fetched_at()
        .and_then(|at| at.elapsed().ok())
        .is_none_or(|age| age >= STALE);

    if stale && Tasks::read().ready {
        wake(true);
    }
}

// a finished sign-in: tasks show once google says they're allowed, and the first fetch goes now
pub fn signed_in() {
    let ready = allowed();

    if Tasks::read().ready != ready {
        Tasks::write().ready = ready;
    }

    wake(true);
}

// what was never sent goes too: it belongs to the account being left
pub fn sign_out() {
    store::forget();
    queue::clear();
    problem(None);

    *Tasks::write() = Tasks::default();
}
