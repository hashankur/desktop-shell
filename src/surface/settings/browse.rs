use std::path::PathBuf;

use amane::Service;

use super::rows::{self, Action};
use super::{Page, Settings, folder, thumbs};
use crate::wallpaper::Wallpaper;

/*
 * the appearance page shows one folder of the wallpapers at a time, and
 * these move between them. entering one reads it and asks for the small
 * copies of its pictures, the wallpaper in use first
 */

// the folder holding the wallpaper in use, or the top of the collection
pub fn open() {
    let Some(root) = folder::root() else {
        return;
    };

    let current = Wallpaper::read().path().map(PathBuf::from);

    show(folder::start(&root, current.as_deref()));
}

pub fn enter(path: PathBuf) {
    show(path);
}

// back to the folder above, with the one just left selected
pub fn up() {
    let Some(root) = folder::root() else {
        return;
    };

    let here = Settings::read().folder.path.clone();

    let Some(parent) = folder::parent(&root, &here) else {
        return;
    };

    show(parent);

    let left = rows::rows(Page::Appearance)
        .iter()
        .position(|row| matches!(&row.action, Action::Folder(path) if *path == here));

    if let Some(index) = left {
        super::select(index);
    }
}

fn show(path: PathBuf) {
    let listing = folder::scan(&path);
    let pictures = listing.pictures.clone();

    {
        let mut settings = Settings::write();

        settings.folder = listing;
        settings.selected = 0;
    }

    thumbs::look_up(pictures, Wallpaper::read().path().map(PathBuf::from));
}
