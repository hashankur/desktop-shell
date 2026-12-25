use std::sync::{Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use amane::{Animation, End, Padding, Rectangle, Service, Start};

use crate::theme::{Theme, dash, space, timing};

// when the line goes, while it is there; the service's thread sleeps until there is something to wait for
static UNTIL: Mutex<Option<Instant>> = Mutex::new(None);
static FLASHED: Condvar = Condvar::new();

/*
 * the line beside the list that says how far down it is. it is only there
 * while the list moves and a moment after, so the column rests without it,
 * and once as the dashboard opens, to say there is more than what shows
 */
pub struct Thumb {
    shown: bool,
    amount: Animation,
}

impl Service for Thumb {
    fn new() -> Self {
        Self {
            shown: false,
            amount: Animation::new(0.0).duration(Duration::from_secs_f32(timing::HOVER)),
        }
    }

    // takes the line away once its time is up
    fn listen() {
        let mut until = UNTIL.lock().unwrap_or_else(PoisonError::into_inner);

        loop {
            let Some(left) = until.map(|until| until.saturating_duration_since(Instant::now()))
            else {
                until = FLASHED.wait(until).unwrap_or_else(PoisonError::into_inner);

                continue;
            };

            if left.is_zero() {
                *until = None;

                // still under the lock, so a move just now can't be hidden by the one before it
                show(false);
            } else {
                until = FLASHED
                    .wait_timeout(until, left)
                    .unwrap_or_else(PoisonError::into_inner)
                    .0;
            }
        }
    }
}

// the list moved: the line shows, and its time starts over
pub fn flash() {
    let mut until = UNTIL.lock().unwrap_or_else(PoisonError::into_inner);

    *until = Some(Instant::now() + Duration::from_secs_f32(timing::THUMB));

    show(true);
    FLASHED.notify_one();
}

// a wheel flashes it many times over, and only the first is a change
fn show(shown: bool) {
    if Thumb::read().shown == shown {
        return;
    }

    let mut thumb = Thumb::write();

    thumb.shown = shown;
    thumb.amount.to(if shown { 1.0 } else { 0.0 });
}

// in the margin past the column, so the rows end where the count above them does
pub fn view(offset: f32, shown: f32, content: f32, width: f32, theme: &Theme) -> Rectangle {
    let (length, down) = place(offset, shown, content);

    Rectangle::new()
        .width(width)
        .height(shown)
        .padding(Padding {
            top: down,
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
        })
        .align_child(End, Start)
        .translate(space::MD + dash::THUMB, 0.0)
        .opacity(Thumb::read().amount.value())
        .child(
            Rectangle::new()
                .width(dash::THUMB)
                .height(length)
                .radius(dash::THUMB / 2.0)
                .fill(theme.outline_variant),
        )
}

// how long the line is, and how far down it starts
fn place(offset: f32, shown: f32, content: f32) -> (f32, f32) {
    let length = (shown * shown / content).max(dash::THUMB_MIN).min(shown);
    let along = offset / (content - shown);

    (length, (shown - length) * along)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_runs_from_end_to_end() {
        // half of the list shows, so the line is half as long
        assert_eq!(place(0.0, 400.0, 800.0), (200.0, 0.0));
        assert_eq!(place(400.0, 400.0, 800.0), (200.0, 200.0));

        // a very long list still has one to see
        assert_eq!(place(0.0, 400.0, 80_000.0).0, dash::THUMB_MIN);
    }
}
