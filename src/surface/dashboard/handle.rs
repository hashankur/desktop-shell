use amane::Notifications;

use crate::history;
use crate::surface::Surface;

/*
 * which notification a row stands for: one in Amane's live list, which has
 * its sender behind it, or one kept from an earlier run, which has not
 */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    Live(u32),
    Saved(u64),
}

impl Handle {
    // for hover keys, which must not mix a live id with a kept one
    pub fn tag(self) -> String {
        match self {
            Self::Live(id) => format!("live-{id}"),
            Self::Saved(key) => format!("saved-{key}"),
        }
    }

    // its default action, which only a live one has, and the dashboard out of the way of what it opens
    pub fn open(self) {
        if let Self::Live(id) = self {
            Notifications::click(id);
            Surface::close();
        }
    }

    // all of them at once, so the kept copies are written once and one undo brings them all back
    pub fn clear(handles: &[Self]) {
        let mut live = Vec::new();
        let mut kept = Vec::new();

        for handle in handles {
            match *handle {
                Self::Live(id) => live.push(id),
                Self::Saved(key) => kept.push(key),
            }
        }

        history::clear(&live, &kept);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_live_id_and_a_kept_key_never_share_a_tag() {
        assert_ne!(Handle::Live(3).tag(), Handle::Saved(3).tag());
    }
}
