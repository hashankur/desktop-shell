use std::str::Lines;

use crate::calendar::agenda::duration;
use crate::google::jq;

// the weekly limit's length, in seconds
pub const WEEK: i64 = 7 * 24 * 60 * 60;

/*
 * one limit: how much of it is used and when it starts over, in seconds
 * since 1970 (0 when the reply didn't say). a window is only counted from
 * the first message in it, so one past its reset is unused, whatever the
 * last reading was
 */
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Window {
    pub percent: f32,
    pub resets: i64,
}

impl Window {
    // how much is used at `now`, from 0 to 1
    pub fn used(&self, now: i64) -> f32 {
        if self.resets > 0 && self.resets <= now {
            return 0.0;
        }

        (self.percent / 100.0).clamp(0.0, 1.0)
    }

    /*
     * how far through a window of `span` seconds it is, from 0 to 1, for
     * telling whether the use is ahead of the time. none when the reset
     * time is unknown or has passed
     */
    pub fn elapsed(&self, now: i64, span: i64) -> Option<f32> {
        if self.resets <= now || span <= 0 {
            return None;
        }

        Some((1.0 - (self.resets - now) as f32 / span as f32).clamp(0.0, 1.0))
    }

    // the time left until it starts over, like "1h 38m"; none once it has
    pub fn until_reset(&self, now: i64) -> Option<String> {
        (self.resets > now).then(|| duration((self.resets - now + 59) / 60))
    }
}

// a share from 0 to 1 as a whole percent
pub fn percent(used: f32) -> String {
    format!("{}%", (used * 100.0).round())
}

// the 5 hour session and the weekly limit; a plan without a weekly one has none
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Usage {
    pub session: Window,
    pub week: Option<Window>,
}

/*
 * the reset times come out of jq as seconds, so no date parsing is needed
 * here. a time in any other zone than utc, or a missing one, reads as 0
 */
const FILTER: &str = r#"
def at: try (sub("\\.[0-9]+"; "") | sub("\\+00:00$"; "Z") | fromdateiso8601) catch "";
[.five_hour, .seven_day][] | (.utilization // ""), ((.resets_at // "") | at)
"#;

pub fn parse(reply: &str) -> Option<Usage> {
    let text = jq(FILTER, reply)?;
    let mut lines = text.lines();

    Some(Usage {
        session: window(&mut lines)?,
        week: window(&mut lines),
    })
}

// two lines: the percent used, then the reset time
fn window(lines: &mut Lines) -> Option<Window> {
    let percent = lines.next()?.parse::<f32>().ok().filter(|p| p.is_finite());
    let resets = lines.next()?.parse::<i64>().unwrap_or(0);

    Some(Window {
        percent: percent?,
        resets,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_both_limits() {
        let reply = r#"{
            "five_hour": {"utilization": 56.0, "resets_at": "2026-11-27T17:30:00.121327+00:00"},
            "seven_day": {"utilization": 47.5, "resets_at": "2026-12-01T07:00:00.121346+00:00"}
        }"#;

        let usage = parse(reply).unwrap();

        assert_eq!(usage.session.percent, 56.0);
        assert_eq!(usage.session.resets, 1_795_800_600);
        assert_eq!(usage.week.map(|week| week.percent), Some(47.5));
        assert_eq!(usage.week.map(|week| week.resets), Some(1_796_108_400));
    }

    #[test]
    fn a_plan_without_a_weekly_limit_has_none() {
        let reply = r#"{"five_hour": {"utilization": 3, "resets_at": null}, "seven_day": null}"#;

        let usage = parse(reply).unwrap();

        assert_eq!(usage.session.resets, 0);
        assert_eq!(usage.week, None);
    }

    #[test]
    fn a_reply_without_the_session_is_nothing() {
        assert_eq!(parse(r#"{"error": "unauthorized"}"#), None);
        assert_eq!(parse("not json"), None);
    }

    #[test]
    fn a_window_past_its_reset_is_unused() {
        let window = Window {
            percent: 80.0,
            resets: 1_000,
        };

        assert_eq!(window.used(999), 0.8);
        assert_eq!(window.used(1_000), 0.0);
        assert_eq!(window.until_reset(1_000), None);
    }

    #[test]
    fn says_how_far_through_the_week_it_is() {
        let window = Window {
            percent: 10.0,
            resets: WEEK,
        };

        assert_eq!(window.elapsed(0, WEEK), Some(0.0));
        assert_eq!(window.elapsed(WEEK / 2, WEEK), Some(0.5));
        assert_eq!(window.elapsed(WEEK, WEEK), None);
        assert_eq!(Window::default().elapsed(5, WEEK), None);
    }

    #[test]
    fn says_how_long_is_left() {
        let window = Window {
            percent: 10.0,
            resets: 10_000,
        };

        assert_eq!(
            window.until_reset(10_000 - 98 * 60).as_deref(),
            Some("1h 38m")
        );
        assert_eq!(window.until_reset(10_000 - 30).as_deref(), Some("1m"));
    }

    #[test]
    fn rounds_to_a_whole_percent() {
        assert_eq!(percent(0.0), "0%");
        assert_eq!(percent(0.564), "56%");
        assert_eq!(percent(0.476), "48%");
        assert_eq!(percent(1.0), "100%");
    }

    #[test]
    fn use_over_the_limit_stops_at_full() {
        let window = Window {
            percent: 140.0,
            resets: 0,
        };

        assert_eq!(window.used(5), 1.0);
    }
}
