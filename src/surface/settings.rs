mod actions;
mod browse;
mod folder;
mod preview;
mod rows;
mod thumbs;
mod view;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use amane::{Bluetooth, Key, Network, Scroll, Service};

pub use view::view;

use crate::wallpaper::Wallpaper;

#[derive(Clone, Copy, Default, PartialEq)]
pub enum Page {
    #[default]
    Quick,
    Network,
    Bluetooth,
    Appearance,
}

impl Page {
    pub const ALL: [Page; 4] = [
        Page::Quick,
        Page::Network,
        Page::Bluetooth,
        Page::Appearance,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Page::Quick => "quick",
            Page::Network => "network",
            Page::Bluetooth => "bluetooth",
            Page::Appearance => "appearance",
        }
    }

    fn index(self) -> usize {
        Self::ALL.iter().position(|page| *page == self).unwrap_or(0)
    }

    // the next page along, wrapping at either end
    fn step(self, forward: bool) -> Page {
        let count = Self::ALL.len();
        let index = if forward {
            self.index() + 1
        } else {
            self.index() + count - 1
        };

        Self::ALL[index % count]
    }
}

/*
 * the open page and its selected row, and what settings looks up when it
 * opens: the power profile. the wallpapers are read when the appearance
 * page opens. it opens on the quick page every time, like the other
 * surfaces start over
 */
#[derive(Default)]
pub struct Settings {
    page: Page,
    selected: usize,
    profile: Option<String>,
    // the wallpaper folder being browsed, read when the appearance page opens or a folder is entered
    folder: folder::Folder,
    // the small copy and size of each wallpaper seen, filled in as they are made
    pictures: HashMap<PathBuf, thumbs::Picture>,
}

impl Service for Settings {
    fn new() -> Self {
        Self::default()
    }

    // only changes through keys, clicks and what opening looks up
    fn listen() {}
}

pub fn reset() {
    {
        let mut settings = Settings::write();

        settings.page = Page::Quick;
        settings.selected = 0;
    }

    actions::read_profile();
}

// a bluetooth scan only runs while it can be watched
pub fn leave() {
    if Bluetooth::read().scanning() {
        Bluetooth::stop_scan();
    }
}

fn open_page(page: Page) {
    {
        let mut settings = Settings::write();

        if settings.page == page {
            return;
        }

        settings.page = page;
        settings.selected = 0;
    }

    match page {
        // the list of networks is only as fresh as the last scan
        Page::Network => Network::scan(),

        // the wallpapers open in the folder of the one in use, scrolled to it
        Page::Appearance => {
            browse::open();

            let current = Wallpaper::read().path().map(PathBuf::from);

            let index = rows::rows(page).iter().position(|row| {
                matches!(&row.action, rows::Action::Wallpaper(path) if Some(path) == current.as_ref())
            });

            if let Some(index) = index {
                select(index);
            }
        }

        _ => {}
    }
}

// a page by its name, from ipc; an unknown name leaves the page as it is
pub fn show_page(name: &str) {
    if let Some(page) = Page::ALL.into_iter().find(|page| page.name() == name) {
        open_page(page);
    }
}

fn select(index: usize) {
    if Settings::read().selected != index {
        Settings::write().selected = index;
    }

    prefer(index);
}

// a wallpaper row picked has its small copy made next, not after the rest of its folder
fn prefer(index: usize) {
    if Settings::read().page != Page::Appearance {
        return;
    }

    let rows = rows::rows(Page::Appearance);

    if let Some(rows::Action::Wallpaper(path)) = rows.get(index).map(|row| &row.action) {
        thumbs::prefer(path);
    }
}

// a click on a row picks it and does what enter would
fn choose(index: usize) {
    select(index);

    let page = Settings::read().page;

    if let Some(row) = rows::rows(page).get(index) {
        actions::run(&row.action);
    }
}

// scrolling not yet worth a step, in lines
static SCROLLED: Mutex<f32> = Mutex::new(0.0);

/*
 * the wheel over a level row moves it a step per line, up for more. a
 * touchpad sends many small fractions of a line, so they add up first
 */
fn scroll(index: usize, scroll: Scroll) {
    let lines = {
        let mut scrolled = SCROLLED.lock().unwrap_or_else(PoisonError::into_inner);

        *scrolled += scroll.y;

        let whole = scrolled.trunc();
        *scrolled -= whole;

        whole
    };

    if lines == 0.0 {
        return;
    }

    let page = Settings::read().page;

    if let Some(row) = rows::rows(page).get(index) {
        actions::adjust(&row.action, lines < 0.0);
    }
}

/*
 * left and right turn the page, up and down pick a row, enter acts on it,
 * and minus and plus move a level
 */
pub fn key(key: Key) {
    let (page, selected) = {
        let settings = Settings::read();
        (settings.page, settings.selected)
    };

    let rows = rows::rows(page);
    let last = rows.len().saturating_sub(1);

    // networks and devices come and go, so the list may have shrunk under the selection
    let selected = selected.min(last);

    match key {
        Key::Right | Key::Tab => open_page(page.step(true)),

        Key::Left => open_page(page.step(false)),

        Key::Down => select((selected + 1).min(last)),

        Key::Up => select(selected.saturating_sub(1)),

        Key::Home => select(0),

        Key::End => select(last),

        Key::Enter | Key::Space => {
            if let Some(row) = rows.get(selected) {
                actions::run(&row.action);
            }
        }

        // up a folder, on the wallpapers
        Key::Backspace => {
            if page == Page::Appearance {
                browse::up();
            }
        }

        Key::Character('-' | '_') => {
            if let Some(row) = rows.get(selected) {
                actions::adjust(&row.action, false);
            }
        }

        Key::Character('=' | '+') => {
            if let Some(row) = rows.get(selected) {
                actions::adjust(&row.action, true);
            }
        }

        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_wrap_both_ways() {
        assert_eq!(Page::Quick.step(true).name(), "network");
        assert_eq!(Page::Appearance.step(true).name(), "quick");
        assert_eq!(Page::Quick.step(false).name(), "appearance");
    }
}
