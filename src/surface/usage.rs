mod apps;
mod view;
mod week;

use amane::{Key, Service};

use crate::theme::usage::KEEP_DAYS;

pub use view::view;

/*
 * how many days back the day on screen is. only one surface is open at a
 * time, so this starts over on today every time the usage surface opens
 */
#[derive(Default)]
pub struct Browse {
    back: i64,
}

impl Service for Browse {
    fn new() -> Self {
        Self::default()
    }

    // only changes through keys and clicks
    fn listen() {}
}

pub fn reset() {
    go(0);
}

fn back() -> i64 {
    Browse::read().back
}

// never past today, nor to a day that is no longer kept
fn go(back: i64) {
    let back = back.clamp(0, KEEP_DAYS - 1);

    if Browse::read().back != back {
        Browse::write().back = back;
    }
}

// left and right move a day, up and down a week, home comes back to today
pub fn key(key: Key) {
    match key {
        Key::Left => go(back() + 1),
        Key::Right => go(back() - 1),
        Key::Up => go(back() + week::DAYS),
        Key::Down => go(back() - week::DAYS),
        Key::Home => go(0),
        _ => {}
    }
}
