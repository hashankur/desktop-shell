use amane::{Center, Parent, Row, Service, Widget};

use super::parts::icon;
use crate::compositor::Desktop;
use crate::icons;
use crate::theme::{Theme, bar, role};

/*
 * the focused app's symbolic icon, when it has one, and its title in the rest
 * of the width. with no window focused it says so, under a screen
 */
pub fn view(theme: &Theme) -> Row {
    let desktop = Desktop::read();

    let focused = desktop
        .focused()
        .map(|focused| (focused.app_id.clone(), focused.title.clone()));

    drop(desktop);

    let color = theme.on_surface_variant;

    let (picture, title) = match focused {
        Some((app_id, title)) => (icons::app(&app_id, color), title),
        None => (
            icons::symbolic("video-display", color),
            String::from("Desktop"),
        ),
    };

    let mut items: Vec<Box<dyn Widget>> = Vec::new();

    if let Some(path) = picture {
        items.push(Box::new(icon(path)));
    }

    items.push(Box::new(role::small(title).color(color).elide()));

    Row::new(items)
        .width(Parent)
        .gap(bar::ITEM_GAP)
        .align(Center)
}
