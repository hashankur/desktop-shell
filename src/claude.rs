mod api;
mod store;
pub mod usage;

use std::sync::atomic::{AtomicI64, Ordering};
use std::thread;
use std::time::Duration;

use amane::Service;

use crate::backoff::Backoff;
use crate::clock::utc_now;

pub use usage::Usage;

// how often the limits are fetched again
const REFRESH: Duration = Duration::from_secs(5 * 60);

// a reading this old, in seconds, is no longer shown: the numbers would only mislead
const HIDE_AFTER: i64 = 60 * 60;

// when the limits were last fetched, in seconds since 1970; 0 before the first
static FETCHED: AtomicI64 = AtomicI64::new(0);

/*
 * how much of claude code's plan limits are used: the 5 hour session and
 * the week. it starts with what the last fetch saved, and a failed fetch
 * keeps it, but it isn't shown once it's an hour old, so a signed-out or
 * long-idle claude code shows nothing instead of old numbers
 */
#[derive(Default)]
pub struct Claude {
    usage: Option<Usage>,
}

impl Service for Claude {
    fn new() -> Self {
        let usage = store::load();

        if usage.is_some() {
            FETCHED.store(store::fetched_at().unwrap_or(0), Ordering::Relaxed);
        }

        Self { usage }
    }

    // fetches at once unless the saved limits are fresh, then every interval, sooner after a failure
    fn listen() {
        let age = store::fetched_at().map_or(i64::MAX, |at| utc_now() - at);

        if age < REFRESH.as_secs() as i64 {
            thread::sleep(REFRESH - Duration::from_secs(age.max(0) as u64));
        }

        let mut backoff = Backoff::default();

        loop {
            backoff.note(fetch_now());

            thread::sleep(backoff.wait(REFRESH));
        }
    }
}

impl Claude {
    // the limits to show at `now`: none until there's a fetch to show, or when the last is old
    pub fn usage(&self, now: i64) -> Option<Usage> {
        let age = now - FETCHED.load(Ordering::Relaxed);

        self.usage.filter(|_| age < HIDE_AFTER)
    }
}

// a failed fetch changes nothing; whether it worked
fn fetch_now() -> bool {
    let Some(usage) = api::usage(utc_now()) else {
        return false;
    };

    store::save(&usage);
    FETCHED.store(utc_now(), Ordering::Relaxed);

    // a write redraws every window that reads this, so only a real change is written
    if Claude::read().usage != Some(usage) {
        Claude::write().usage = Some(usage);
    }

    true
}
