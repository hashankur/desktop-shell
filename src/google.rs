mod credentials;
pub mod encode;
mod http;
mod login;

use std::sync::{Mutex, PoisonError};

pub use credentials::Credentials;
pub use http::{Failure, access_token, get, send};
pub use login::start as login;

/*
 * signing in to google and talking to its apis, shared by everything that
 * reads the account: one sign-in, one set of tokens in state
 */

pub const CALENDAR: &str = "https://www.googleapis.com/auth/calendar.readonly";
pub const TASKS: &str = "https://www.googleapis.com/auth/tasks";

// what a sign-in asks for: reading the calendar, and reading and changing tasks
const SCOPES: [&str; 2] = [CALENDAR, TASKS];

/*
 * how many times this run has signed in or out. a fetch takes seconds, and
 * one that was out while the account changed must not bring the old one's
 * data back, so it keeps what it got only if the number is still the same.
 * the lock is held while it does, so a change of account can't land halfway
 */
static ACCOUNT: Mutex<u64> = Mutex::new(0);

pub fn account() -> u64 {
    *ACCOUNT.lock().unwrap_or_else(PoisonError::into_inner)
}

// keeps what a fetch brought, unless the account changed since it started
pub fn while_same<T>(account: u64, keep: impl FnOnce() -> T) -> Option<T> {
    let current = ACCOUNT.lock().unwrap_or_else(PoisonError::into_inner);

    (*current == account).then(keep)
}

// signs in or out: whatever is being fetched for the account before is dropped
pub fn change_account<T>(change: impl FnOnce() -> T) -> T {
    let mut current = ACCOUNT.lock().unwrap_or_else(PoisonError::into_inner);

    *current += 1;

    change()
}

// a finished sign-in, told to everything that waits on one
fn signed_in() {
    crate::calendar::signed_in();
    crate::tasks::signed_in();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fetch_from_before_the_account_changed_is_dropped() {
        let before = account();

        assert_eq!(while_same(before, || "kept"), Some("kept"));

        change_account(|| ());

        assert_eq!(while_same(before, || "kept"), None);
        assert_eq!(while_same(account(), || "kept"), Some("kept"));
    }
}
