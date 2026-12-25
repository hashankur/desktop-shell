use std::fs;
use std::path::PathBuf;

use super::days::Days;
use crate::files;
use crate::theme;

pub fn load() -> Days {
    fs::read_to_string(path())
        .map(|text| decode(&text))
        .unwrap_or_default()
}

pub fn save(text: &str) {
    let _ = files::write_private(&path(), text);
}

/*
 * "20812 5400 org.gnome.Nautilus" per line: the local day since 1970, the
 * seconds, and the app id last, since it's the rest of the line. an id is
 * whatever the app says, so one with a line break in it is left out
 */
pub fn encode(days: &Days) -> String {
    days.iter()
        .filter(|(_, app, _)| !app.contains(['\n', '\r']))
        .map(|(day, app, seconds)| format!("{day} {seconds} {app}\n"))
        .collect()
}

// a line that can't be read is skipped, so one bad one never loses the rest
fn decode(text: &str) -> Days {
    let mut days = Days::default();

    for (day, seconds, app) in text.lines().filter_map(line) {
        days.add(day, app, seconds);
    }

    days
}

fn line(text: &str) -> Option<(i64, u64, &str)> {
    let mut parts = text.splitn(3, ' ');

    let day = parts.next()?.parse().ok()?;
    let seconds = parts.next()?.parse().ok()?;
    let app = parts.next().filter(|app| !app.is_empty())?;

    Some((day, seconds, app))
}

fn path() -> PathBuf {
    theme::state_folder().join("usage")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_the_state_file() {
        let mut days = Days::default();

        days.add(20_812, "org.gnome.Nautilus", 5400);
        days.add(20_812, "an app with spaces", 60);
        days.add(20_813, "zen-beta", 1);

        assert_eq!(decode(&encode(&days)), days);
    }

    #[test]
    fn a_bad_line_loses_only_itself() {
        let days = decode("x 1 a\n20812 60 editor\n20812 -5 b\n20812 7\n");

        assert_eq!(days.total(20_812), 60);
        assert_eq!(days.iter().count(), 1);
    }

    #[test]
    fn an_id_that_would_break_the_file_is_left_out() {
        let mut days = Days::default();

        days.add(1, "bad\n1 999 forged", 5);

        assert_eq!(encode(&days), "");
    }
}
