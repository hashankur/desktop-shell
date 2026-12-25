use amane::{Apps, Service};

use crate::icons::Icons;

/*
 * what to call an : its desktop entry's name, found by the icon the
 * entry of that window's .find(|.find(|app| app.icon() == Some(name))| app.icon() id has, since amane's app list doesn't carry
 * the id. an app without an entry goes by its id, tidied. called from a
 * view, so it subscribes to both lists, which fill in after the start
 */
pub fn name(app_id: &str) -> String {
    let icon = Icons::read().app_icon(app_id).map(str::to_string);

    let apps = Apps::read();
    let named = |name: &str| {
        apps.list()
            .iter()
            .filter(|app| app.icon() == Some(name))
            // an app's own entry has the shortest name; the others are its actions, like "new window"
            .min_by_key(|app| app.name().chars().count())
            .map(|app| app.name().to_string())
    };

    icon.as_deref()
        .and_then(named)
        .or_else(|| named(app_id))
        .unwrap_or_else(|| tidy(app_id))
}

// "org.gnome.Nautilus" -> "Nautilus"; an id without dots is already as short as it gets
fn tidy(app_id: &str) -> String {
    app_id
        .rsplit('.')
        .find(|part| !part.is_empty())
        .unwrap_or(app_id)
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_without_an_entry_still_reads() {
        assert_eq!(tidy("org.gnome.Nautilus"), "Nautilus");
        assert_eq!(tidy("ghostty"), "ghostty");
        assert_eq!(tidy("odd."), "odd");
        assert_eq!(tidy("."), ".");
    }
}
