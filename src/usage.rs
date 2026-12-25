mod days;
mod names;
mod store;

use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use amane::Service;

use crate::clock::{Clock, SECONDS_PER_DAY, utc_now};
use crate::compositor::Desktop;
use crate::lock;

pub use names::name;

use days::Days;

// how often the focused app is looked at; the time since the last look goes to it
const POLL: Duration = Duration::from_secs(5);

// how often what was counted is kept and shown, since the surface only shows minutes
const KEEP: Duration = Duration::from_secs(60);

// set by an idle daemon through ipc while nobody is at the machine, since amane can't tell
static AWAY: AtomicBool = AtomicBool::new(false);

/*
 * how long each app had the focus, per local day, for the usage surface.
 * only app ids and seconds are kept, never a window's title, and only on
 * this machine. time locked, suspended or away isn't counted
 */
#[derive(Default)]
pub struct Usage {
    days: Days,
}

impl Service for Usage {
    fn new() -> Self {
        Self {
            days: store::load(),
        }
    }

    fn listen() {
        let mut looked = Instant::now();
        let mut kept = Instant::now();
        let mut before: Option<String> = None;
        let mut fresh = Days::default();

        loop {
            thread::sleep(POLL);

            // the clock behind this stops in a suspend; the cap is for a machine too busy to look
            let passed = looked.elapsed().min(POLL * 2);
            looked = Instant::now();

            let app = Desktop::read()
                .focused()
                .map(|focused| focused.app_id.clone())
                .filter(|app| !app.is_empty());

            // someone switched apps, so they're back, even if the idle daemon never said so
            if app != before {
                AWAY.store(false, Ordering::Relaxed);
            }

            let today = (utc_now() + Clock::read().offset()).div_euclid(SECONDS_PER_DAY);

            if let Some(app) = &app
                && !AWAY.load(Ordering::Relaxed)
                && !lock::locked()
            {
                fresh.add(today, app, passed.as_secs_f32().round() as u64);
            }

            before = app;

            if kept.elapsed() >= KEEP {
                kept = Instant::now();
                keep(std::mem::take(&mut fresh), today);
            }
        }
    }
}

impl Usage {
    // each app's seconds on a day, the most used first
    pub fn apps(&self, day: i64) -> Vec<(String, u64)> {
        self.days.apps(day)
    }

    pub fn total(&self, day: i64) -> u64 {
        self.days.total(day)
    }
}

// nothing counted is nothing written, so an idle machine redraws and saves nothing
fn keep(fresh: Days, today: i64) {
    if fresh.is_empty() {
        return;
    }

    let mut usage = Usage::write();

    usage.days.merge(fresh);
    usage.days.forget_before(today);

    let text = store::encode(&usage.days);
    drop(usage);

    store::save(&text);
}

/*
 * `amane ipc call usage away` stops the counting and `back` goes on with
 * it, for an idle daemon's timeout and resume. none for anything else
 */
pub fn ipc(argument: &str) -> Option<String> {
    let away = match argument {
        "away" => true,
        "back" => false,
        _ => return None,
    };

    AWAY.store(away, Ordering::Relaxed);

    Some(String::from("ok"))
}
