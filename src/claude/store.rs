use std::fs;
use std::path::PathBuf;
use std::time::UNIX_EPOCH;

use super::usage::{Usage, Window};
use crate::files;
use crate::theme;

fn path() -> PathBuf {
    theme::state_folder().join("claude")
}

// the last limits, so a restart or a reload starts with them
pub fn load() -> Option<Usage> {
    decode(&fs::read_to_string(path()).ok()?)
}

pub fn save(usage: &Usage) {
    // a failed write loses only the head start after a restart
    let _ = files::write_atomic(&path(), &encode(usage));
}

// when the file was last written, in seconds since 1970: when limits were last fetched
pub fn fetched_at() -> Option<i64> {
    let modified = fs::metadata(path()).ok()?.modified().ok()?;

    i64::try_from(modified.duration_since(UNIX_EPOCH).ok()?.as_secs()).ok()
}

/*
 * one window per line, tab separated: "session" or "week", the percent
 * used, the reset time
 */
fn encode(usage: &Usage) -> String {
    let line =
        |name: &str, window: &Window| format!("{name}\t{}\t{}\n", window.percent, window.resets);

    let mut text = line("session", &usage.session);

    if let Some(week) = &usage.week {
        text.push_str(&line("week", week));
    }

    text
}

fn decode(text: &str) -> Option<Usage> {
    let find = |name: &str| {
        text.lines().find_map(|line| {
            let mut fields = line.split('\t');

            (fields.next()? == name).then_some(())?;

            Some(Window {
                percent: fields.next()?.parse().ok()?,
                resets: fields.next()?.parse().ok()?,
            })
        })
    };

    Some(Usage {
        session: find("session")?,
        week: find("week"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_back_what_it_wrote() {
        let usage = Usage {
            session: Window {
                percent: 56.0,
                resets: 100,
            },
            week: Some(Window {
                percent: 47.5,
                resets: 200,
            }),
        };

        assert_eq!(decode(&encode(&usage)), Some(usage));

        let without = Usage {
            week: None,
            ..usage
        };

        assert_eq!(decode(&encode(&without)), Some(without));
    }

    #[test]
    fn a_damaged_file_is_nothing() {
        assert_eq!(decode(""), None);
        assert_eq!(decode("session\tmany\t1\n"), None);
        assert_eq!(decode("week\t1\t2\n"), None);
    }
}
