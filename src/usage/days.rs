use std::collections::BTreeMap;

use crate::theme::usage::KEEP_DAYS;

// local day, counted since 1970 like Clock::days -> app id -> seconds
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Days {
    days: BTreeMap<i64, BTreeMap<String, u64>>,
}

impl Days {
    pub fn is_empty(&self) -> bool {
        self.days.is_empty()
    }

    pub fn add(&mut self, day: i64, app: &str, seconds: u64) {
        *self
            .days
            .entry(day)
            .or_default()
            .entry(app.to_string())
            .or_default() += seconds;
    }

    pub fn merge(&mut self, other: Days) {
        for (day, app, seconds) in other.iter() {
            self.add(day, app, seconds);
        }
    }

    // keeps today and the days before it that can still be looked at
    pub fn forget_before(&mut self, today: i64) {
        self.days.retain(|day, _| today - day < KEEP_DAYS);
    }

    pub fn total(&self, day: i64) -> u64 {
        self.days.get(&day).map_or(0, |apps| apps.values().sum())
    }

    // the most used first, and by name when even, so rows never swap for nothing
    pub fn apps(&self, day: i64) -> Vec<(String, u64)> {
        let mut apps: Vec<(String, u64)> = self
            .days
            .get(&day)
            .map(|apps| {
                apps.iter()
                    .map(|(app, seconds)| (app.clone(), *seconds))
                    .collect()
            })
            .unwrap_or_default();

        apps.sort_by_key(|(_, seconds)| std::cmp::Reverse(*seconds));

        apps
    }

    pub fn iter(&self) -> impl Iterator<Item = (i64, &str, u64)> {
        self.days.iter().flat_map(|(day, apps)| {
            apps.iter()
                .map(|(app, seconds)| (*day, app.as_str(), *seconds))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_up_by_day_and_app() {
        let mut days = Days::default();

        days.add(10, "editor", 5);
        days.add(10, "browser", 20);
        days.add(10, "editor", 5);
        days.add(11, "editor", 7);

        assert_eq!(days.total(10), 30);
        assert_eq!(days.total(12), 0);
        assert_eq!(
            days.apps(10),
            [(String::from("browser"), 20), (String::from("editor"), 10)]
        );
    }

    #[test]
    fn merges_onto_what_is_there() {
        let mut days = Days::default();
        let mut fresh = Days::default();

        days.add(10, "editor", 5);
        fresh.add(10, "editor", 5);
        fresh.add(11, "editor", 1);
        days.merge(fresh);

        assert_eq!((days.total(10), days.total(11)), (10, 1));
    }

    #[test]
    fn forgets_what_is_too_old_to_look_at() {
        let mut days = Days::default();

        days.add(100 - KEEP_DAYS, "editor", 5);
        days.add(100 - KEEP_DAYS + 1, "editor", 5);
        days.forget_before(100);

        assert_eq!(days.total(100 - KEEP_DAYS), 0);
        assert_eq!(days.total(100 - KEEP_DAYS + 1), 5);
    }
}
