use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use amane::{Color, Notification, Notifications, Service};

use super::super::handle::Handle;
use super::super::icon::icon;
use crate::calendar::agenda::clock_time;
use crate::clock::Clock;
use crate::history::{self, Saved};
use crate::text::plain;
use crate::toast::{age, sender};

// past this many seconds a clock time says more than an age
const HOUR: i64 = 3600;
const DAY: i64 = 24 * HOUR;

// one notification, live or kept, copied out so the service isn't held while drawing
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub handle: Handle,
    // the ones before it that said exactly the same, which it stands for too
    pub repeats: Vec<Handle>,
    pub summary: String,
    pub body: String,
    // how long ago within the hour, then the time it came
    pub when: String,
    pub icon: Option<PathBuf>,
    // each button's key and its label; a kept notification has none
    pub actions: Vec<(String, String)>,
    // whether a click has something to open
    pub opens: bool,
}

impl Note {
    pub fn count(&self) -> usize {
        1 + self.repeats.len()
    }

    pub fn handles(&self) -> Vec<Handle> {
        let mut handles = vec![self.handle];

        handles.extend(&self.repeats);

        handles
    }
}

// a sender's notifications within a day, newest first
#[derive(Debug, PartialEq)]
pub struct Group {
    // told apart from the same sender's group on another day
    pub key: String,
    pub who: String,
    pub notes: Vec<Note>,
}

impl Group {
    pub fn count(&self) -> usize {
        self.notes.iter().map(Note::count).sum()
    }

    pub fn handles(&self) -> Vec<Handle> {
        self.notes.iter().flat_map(Note::handles).collect()
    }
}

// a local day, counted from 1970, and who wrote during it, the newest first
#[derive(Debug, PartialEq)]
pub struct Day {
    pub day: i64,
    pub groups: Vec<Group>,
}

impl Day {
    pub fn handles(&self) -> Vec<Handle> {
        self.groups.iter().flat_map(Group::handles).collect()
    }
}

// a notification with what sorts it: its day and who sent it
struct Item {
    day: i64,
    // what it is grouped by, which is more than its name when it has none
    sender: String,
    who: String,
    note: Note,
}

// every notification, live and kept, by day, then sender, then what it says
pub fn days(tint: Color) -> Vec<Day> {
    let clock = Clock::read();
    let offset = clock.offset();
    drop(clock);

    let mut items: Vec<(SystemTime, Item)> = Notifications::read()
        .list()
        .iter()
        .map(|note| (note.received(), live(note, tint, offset)))
        .collect();

    items.extend(
        history::restored()
            .iter()
            .map(|saved| (saved.received, kept(saved, tint, offset))),
    );

    // stable, so of two that came at once the live one stays first
    items.sort_by_key(|(received, _)| std::cmp::Reverse(*received));

    arrange(items.into_iter().map(|(_, item)| item).collect())
}

fn live(note: &Notification, tint: Color, offset: i64) -> Item {
    let actions = note
        .actions()
        .iter()
        .map(|action| (action.key().to_string(), action.label().to_string()))
        .collect();

    let icon = icon(note.image(), note.icon(), note.app_name(), tint);

    let mut item = item(
        Handle::Live(note.id()),
        note.app_name(),
        (note.summary(), note.body()),
        note.received(),
        icon,
        offset,
    );

    item.note.actions = actions;
    item.note.opens = note.has_default_action();

    item
}

// one from an earlier run: its buttons went with its sender
fn kept(saved: &Saved, tint: Color, offset: i64) -> Item {
    item(
        Handle::Saved(saved.key),
        &saved.app,
        (&saved.summary, &saved.body),
        saved.received,
        icon(&saved.image, &saved.icon, &saved.app, tint),
        offset,
    )
}

fn item(
    handle: Handle,
    app: &str,
    (title, text): (&str, &str),
    received: SystemTime,
    icon: Option<PathBuf>,
    offset: i64,
) -> Item {
    let seconds = received
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64);

    let text = plain(text);
    let (site, text) = site(&text);

    let (summary, body) = match title.trim() {
        // some senders put everything in the body and leave the summary empty
        "" => text.split_once('\n').unwrap_or((text, "")),
        title => (title, text),
    };

    let summary = summary.to_string();

    let who = site.map_or_else(|| sender(app), str::to_string);

    // ones that don't say who sent them have nothing in common but that
    let from = if app.trim().is_empty() && site.is_none() {
        format!("{who}/{summary}")
    } else {
        who.clone()
    };

    Item {
        day: (seconds + offset).div_euclid(DAY),
        sender: from,
        who,
        note: Note {
            handle,
            repeats: Vec::new(),
            summary,
            body: body.to_string(),
            when: when(received, seconds, offset),
            icon,
            actions: Vec::new(),
            opens: false,
        },
    }
}

fn when(received: SystemTime, seconds: i64, offset: i64) -> String {
    let old = SystemTime::now()
        .duration_since(received)
        .is_ok_and(|age| age.as_secs() as i64 >= HOUR);

    if old {
        clock_time(seconds, offset)
    } else {
        age(received)
    }
}

/*
 * a browser puts the site on a line of its own above what the site says.
 * the site is who it's from, more than the browser is, and as part of the
 * body it would take one of the few lines shown
 */
fn site(body: &str) -> (Option<&str>, &str) {
    match body.split_once('\n') {
        Some((first, rest))
            if first.contains('.')
                && !first.ends_with('.')
                && !first.contains(char::is_whitespace) =>
        {
            (Some(first), rest)
        }

        _ => (None, body),
    }
}

/*
 * newest first in, and newest first out at every level: a day, sender or
 * message stands where its newest does. the same words from the same sender
 * on the same day become one, counted
 */
fn arrange(items: Vec<Item>) -> Vec<Day> {
    let mut days: Vec<Day> = Vec::new();

    for item in items {
        let Item {
            day,
            sender,
            who,
            note,
        } = item;

        let groups = match days.iter_mut().position(|seen| seen.day == day) {
            Some(index) => &mut days[index].groups,

            None => {
                days.push(Day {
                    day,
                    groups: Vec::new(),
                });

                let last = days.len() - 1;

                &mut days[last].groups
            }
        };

        let key = format!("{day}/{sender}");

        let Some(group) = groups.iter_mut().find(|group| group.key == key) else {
            groups.push(Group {
                key,
                who,
                notes: vec![note],
            });

            continue;
        };

        let same = group
            .notes
            .iter_mut()
            .find(|seen| seen.summary == note.summary && seen.body == note.body);

        match same {
            Some(seen) => seen.repeats.push(note.handle),
            None => group.notes.push(note),
        }
    }

    days
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    // +05:30, and 2026-12-20 22:00 there
    const OFFSET: i64 = 19_800;
    const EVENING: u64 = 1_797_784_200;

    fn came(key: u64, app: &str, summary: &str, body: &str, hours_ago: u64) -> Item {
        item(
            Handle::Saved(key),
            app,
            (summary, body),
            UNIX_EPOCH + Duration::from_secs(EVENING - hours_ago * 3600),
            None,
            OFFSET,
        )
    }

    #[test]
    fn repeats_become_one_even_with_others_between() {
        let days = arrange(vec![
            came(4, "Zed", "Fix the bar", "done", 0),
            came(3, "Zed", "Other", "done", 1),
            came(2, "Zed", "Fix the bar", "done", 2),
            came(1, "Zed", "Fix the bar", "failed", 3),
        ]);

        let group = &days[0].groups[0];

        assert_eq!((group.notes.len(), group.count()), (3, 4));
        assert_eq!(
            group.notes[0].handles(),
            [Handle::Saved(4), Handle::Saved(2)]
        );
    }

    #[test]
    fn a_day_starts_at_local_midnight_and_splits_a_sender() {
        let days = arrange(vec![
            came(3, "Zed", "late", "", 0),
            came(2, "Zed", "just past midnight", "", 22),
            came(1, "Zed", "just before midnight", "", 23),
        ]);

        assert_eq!(days.len(), 2);
        assert_eq!(days[0].day - days[1].day, 1);
        assert_eq!(days[0].handles().len(), 2);
        assert_ne!(days[0].groups[0].key, days[1].groups[0].key);
    }

    #[test]
    fn senders_come_newest_first_and_nameless_ones_stay_apart() {
        let days = arrange(vec![
            came(5, "Zed", "a", "", 0),
            came(4, "", "bank", "paid", 1),
            came(3, "Zed", "b", "", 2),
            came(2, "", "WakaTime", "goal", 3),
            came(1, "", "bank", "paid again", 4),
        ]);

        let counts: Vec<(&str, usize)> = days[0]
            .groups
            .iter()
            .map(|group| (group.who.as_str(), group.count()))
            .collect();

        assert_eq!(
            counts,
            [("zed", 2), ("notification", 2), ("notification", 1)]
        );
    }

    #[test]
    fn a_site_above_the_message_is_who_sent_it() {
        assert_eq!(
            site("web.whatsapp.com\nsee you"),
            (Some("web.whatsapp.com"), "see you")
        );
        assert_eq!(site("see you.\nbye"), (None, "see you.\nbye"));
        assert_eq!(site("v1.2 is out\nbye"), (None, "v1.2 is out\nbye"));
        assert_eq!(site("example.com"), (None, "example.com"));
    }

    #[test]
    fn an_empty_summary_falls_back_to_the_body() {
        let note = |title, text| {
            let note = came(1, "app", title, text, 0).note;

            (note.summary, note.body)
        };

        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());

        assert_eq!(
            note("Standup", "in 5 minutes"),
            pair("Standup", "in 5 minutes")
        );
        assert_eq!(
            note("  ", "first line\nsecond"),
            pair("first line", "second")
        );
        assert_eq!(note("", "<b>bold</b> start"), pair("bold start", ""));
        assert_eq!(note("", ""), pair("", ""));
    }

    #[test]
    fn an_old_one_says_the_time_it_came() {
        assert_eq!(came(1, "Zed", "a", "", 0).note.when, "22:00");
    }
}
