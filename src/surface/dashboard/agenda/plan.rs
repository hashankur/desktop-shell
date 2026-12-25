use crate::calendar::Event;
use crate::calendar::agenda::AHEAD;
use crate::calendar::days::{shift_month, upcoming};
use crate::clock::days_from_civil;
use crate::tasks::Task;
use crate::theme::dash;

// which days the agenda is about
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Span {
    // today, even empty, and the week after it
    Ahead(i64),
    // the one day picked in the month, even empty
    Day(i64),
    // a year and month browsed to, from its first day
    Month(i64, i64),
}

// a day with what is on and the tasks due on it
pub struct Day<'a> {
    pub day: i64,
    pub events: Vec<&'a Event>,
    pub tasks: Vec<&'a Task>,
}

// the days to list, the ones with nothing on left out except where the span starts at one
pub fn days<'a>(span: Span, events: &'a [Event], tasks: &'a [Task], offset: i64) -> Vec<Day<'a>> {
    let due_on = |day: i64| tasks.iter().filter(move |task| task.due == Some(day));

    let (first, ahead) = match span {
        Span::Ahead(today) => (today, AHEAD),
        Span::Day(day) => (day, 0),

        Span::Month(year, month) => {
            let first = days_from_civil(year, month, 1);
            let (next_year, next_month) = shift_month(year, month, 1);

            (first, days_from_civil(next_year, next_month, 1) - first - 1)
        }
    };

    upcoming(events, first, ahead, offset, |day| {
        due_on(day).next().is_some()
    })
    .into_iter()
    .map(|(day, events)| Day {
        day,
        events,
        tasks: due_on(day).collect(),
    })
    .filter(|day| {
        !matches!(span, Span::Month(..)) || !day.events.is_empty() || !day.tasks.is_empty()
    })
    .take(dash::AGENDA_DAYS)
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = 24 * 3600;

    fn event(day: i64) -> Event {
        Event {
            start: day * DAY + 9 * 3600,
            end: day * DAY + 10 * 3600,
            all_day: false,
            title: String::from("standup"),
            uid: String::from("standup"),
            link: String::new(),
        }
    }

    fn task(day: i64) -> Task {
        Task {
            id: String::from("a"),
            list: String::from("main"),
            title: String::from("post the card"),
            due: Some(day),
            position: String::new(),
            done: false,
        }
    }

    // what each listed day has, as its day, events and tasks
    fn listed(span: Span, events: &[Event], tasks: &[Task]) -> Vec<(i64, usize, usize)> {
        days(span, events, tasks, 0)
            .iter()
            .map(|day| (day.day, day.events.len(), day.tasks.len()))
            .collect()
    }

    #[test]
    fn today_is_listed_even_empty() {
        let today = days_from_civil(2026, 12, 24);

        assert_eq!(
            listed(
                Span::Ahead(today),
                &[event(today + 1)],
                &[task(today - 40), task(today + 2)]
            ),
            [(today, 0, 0), (today + 1, 1, 0), (today + 2, 0, 1)]
        );
    }

    #[test]
    fn a_picked_day_is_listed_alone() {
        let day = days_from_civil(2026, 12, 3);
        let events = [event(day), event(day + 1)];

        assert_eq!(listed(Span::Day(day), &events, &[task(day)]), [(day, 1, 1)]);
        assert_eq!(listed(Span::Day(day + 5), &events, &[]), [(day + 5, 0, 0)]);
    }

    #[test]
    fn a_browsed_month_starts_at_its_first_busy_day_and_stays_inside() {
        let first = days_from_civil(2027, 1, 1);
        let events = [event(first - 1), event(first + 3), event(first + 31)];

        assert_eq!(
            listed(Span::Month(2027, 1), &events, &[task(first + 30)]),
            [(first + 3, 1, 0), (first + 30, 0, 1)]
        );
        assert!(listed(Span::Month(2027, 1), &[], &[]).is_empty());
    }
}
