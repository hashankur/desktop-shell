use amane::{Rectangle, Row, Service, children};

use super::parts::clickable;
use crate::clock::Clock;
use crate::hover;
use crate::surface::{Kind, Surface};
use crate::theme::{Theme, bar, role};

/*
 * the date and then the time, set alike, at the size of the rest of the bar, with the
 * am/pm small and quiet after the time. a click opens the dashboard, where
 * the day is laid out in full
 */
pub fn view(theme: &Theme, monitor: &str) -> Rectangle {
    let key = hover::key(monitor, "clock");

    let time_color = hover::mix(&key, theme.on_surface, theme.primary);
    let quiet_color = hover::mix(&key, theme.on_surface_variant, theme.primary);

    let clock = Clock::read();
    let ((time, period), date) = (clock.time(), clock.date());
    drop(clock);

    let bright = |text: String| role::small(text).color(time_color);

    let time = Row::new(children![
        bright(time),
        role::unit(period).color(quiet_color),
    ])
    .gap(bar::ITEM_GAP)
    .align(amane::End);

    // bottom-aligned like the am/pm; the date is the time's font and size, so
    // the two share a baseline
    let row = Row::new(children![bright(date), time])
        .gap(bar::DATE_GAP)
        .align(amane::End);

    clickable(row, key, |_| Surface::toggle(Kind::Dashboard))
}
