mod actions;
mod view;

use amane::{Key, Service};

use super::{Kind, Surface};

pub use view::view;

/*
 * which action is chosen, and whether it has been picked and now waits for
 * its confirmation. only one surface is open at a time, so this starts over
 * every time the power surface opens
 */
#[derive(Default, PartialEq)]
pub struct Power {
    selected: usize,
    pending: bool,
}

impl Service for Power {
    fn new() -> Self {
        Self::default()
    }

    // only changes through keys and clicks
    fn listen() {}
}

pub fn reset() {
    set(Power::default());
}

// a write redraws the surface, so only a real change is written
fn set(next: Power) {
    if *Power::read() != next {
        *Power::write() = next;
    }
}

// picking an action: lock runs at once, the rest wait for enter
fn choose(index: usize) {
    let Some(action) = actions::ALL.get(index).copied() else {
        return;
    };

    if action.needs_confirm() {
        set(Power {
            selected: index,
            pending: true,
        });

        return;
    }

    run(action);
}

// each action's label and what it does, for the launcher's command list
pub fn commands() -> impl Iterator<Item = (&'static str, &'static str)> {
    actions::ALL
        .iter()
        .map(|action| (action.label(), action.description()))
}

/*
 * an action picked from the launcher. it goes through the power surface
 * like a click would: lock runs at once, anything else opens the surface
 * already waiting for its confirmation, so a stray enter can't power off
 */
pub fn start(label: &str) {
    let Some(index) = actions::ALL
        .iter()
        .position(|action| action.label() == label)
    else {
        return;
    };

    if actions::ALL[index].needs_confirm() {
        Surface::open(Kind::Power);
    }

    choose(index);
}

fn run(action: actions::Action) {
    // closed first, so the surface's fade doesn't hold the screen while the action starts
    Surface::close();

    action.run();
}

// the first escape cancels a waiting confirmation; true when it did, so the surface stays open
pub fn escape() -> bool {
    let power = Power::read();
    let (selected, was_pending) = (power.selected, power.pending);
    drop(power);

    set(Power {
        selected,
        pending: false,
    });

    was_pending
}

pub fn key(key: Key) {
    let power = Power::read();
    let (selected, pending) = (power.selected, power.pending);

    // choosing and running write, and close the surface
    drop(power);

    let count = actions::ALL.len();

    let select = |selected: usize| {
        set(Power {
            selected,
            pending: false,
        })
    };

    match key {
        Key::Right if !pending => select((selected + 1) % count),

        Key::Left if !pending => select((selected + count - 1) % count),

        Key::Enter if pending => run(actions::ALL[selected]),

        Key::Enter => choose(selected),

        _ => {}
    }
}
