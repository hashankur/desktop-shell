use amane::Service;

use super::handle::Handle;

/*
 * the sender's group, by its key, that is listed in full instead of just its
 * newest, one at a time so an open group never sits among others, and the
 * notifications whose whole body is shown instead of its first lines. only
 * one surface is open at a time, so this starts over, all folded, every
 * time the dashboard opens
 */
#[derive(Default)]
pub struct Expanded {
    sender: Option<String>,
    notes: Vec<Handle>,
}

impl Service for Expanded {
    fn new() -> Self {
        Self::default()
    }

    // only changes through clicks
    fn listen() {}
}

pub fn reset() {
    let open = Expanded::read();
    let any = open.sender.is_some() || !open.notes.is_empty();

    drop(open);

    if any {
        let mut open = Expanded::write();

        open.sender = None;
        open.notes.clear();
    }
}

pub fn is_open(sender: &str) -> bool {
    Expanded::read().sender.as_deref() == Some(sender)
}

// opening one folds whichever was open
pub fn toggle(sender: &str) {
    let next = swap(Expanded::read().sender.as_deref(), sender);

    Expanded::write().sender = next;
}

// a live id stays with a notification its sender replaces, so an unfolded body stays unfolded
pub fn is_note_open(note: Handle) -> bool {
    Expanded::read().notes.contains(&note)
}

pub fn toggle_note(note: Handle) {
    flip(&mut Expanded::write().notes, note);
}

fn swap(open: Option<&str>, sender: &str) -> Option<String> {
    (open != Some(sender)).then(|| sender.to_string())
}

fn flip<T: PartialEq>(open: &mut Vec<T>, item: T) {
    match open.iter().position(|seen| *seen == item) {
        Some(index) => {
            open.remove(index);
        }

        None => open.push(item),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opening_a_sender_folds_the_open_one_and_a_second_click_folds_it() {
        assert_eq!(swap(None, "discord").as_deref(), Some("discord"));
        assert_eq!(swap(Some("discord"), "signal").as_deref(), Some("signal"));
        assert_eq!(swap(Some("signal"), "signal"), None);
    }

    #[test]
    fn a_notification_opens_and_folds_by_id() {
        let mut notes = Vec::new();

        flip(&mut notes, Handle::Live(4));
        flip(&mut notes, Handle::Saved(4));
        assert_eq!(notes, [Handle::Live(4), Handle::Saved(4)]);

        flip(&mut notes, Handle::Live(4));
        assert_eq!(notes, [Handle::Saved(4)]);
    }
}
