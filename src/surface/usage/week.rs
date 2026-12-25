use amane::{Center, Column, End, Parent, Pointer, Rectangle, Row, Widget};

use super::go;
use super::view::spent;
use crate::calendar::days::weekday_name;
use crate::hover;
use crate::theme::{Theme, line, role, size, space, usage};
use crate::usage::Usage;

pub const DAYS: i64 = 7;

/*
 * the seven days the day on screen is among, oldest first, each with its
 * time in all. they're counted back from today, not from a monday, so today
 * always ends the row and the first page is never mostly empty
 */
pub fn totals(state: &Usage, today: i64, back: i64) -> Vec<(i64, u64)> {
    days(today, back)
        .map(|day| (day, state.total(day)))
        .collect()
}

fn days(today: i64, back: i64) -> impl Iterator<Item = i64> {
    let last = today - back.div_euclid(DAYS) * DAYS;

    last - DAYS + 1..=last
}

/*
 * a bar per day on one baseline, as tall as its time against the longest of
 * the seven, over the day's name. the day on screen is the accent; the
 * pointer spells out another's time over its bar, and a click goes to it
 */
pub fn view(
    totals: &[(i64, u64)],
    day: i64,
    today: i64,
    width: f32,
    theme: &Theme,
    monitor: &str,
) -> Row {
    let most = totals.iter().map(|(_, total)| *total).max().unwrap_or(0);
    let cell = width / DAYS as f32;

    let bars = totals
        .iter()
        .map(|&(each, total)| {
            let part = total as f32 / most.max(1) as f32;
            let key = hover::key(monitor, &format!("usage/{each}"));
            let content = bar(each, total, part, each == day, theme, &key);

            Box::new(
                Rectangle::new()
                    .width(cell)
                    .height(Widget::height(&content))
                    .cursor(Pointer)
                    .on_hover(move |inside| hover::set(&key, inside))
                    .on_click(move |_| go(today - each))
                    .child(content),
            ) as Box<dyn Widget>
        })
        .collect();

    Row::new(bars).width(width)
}

fn bar(day: i64, total: u64, part: f32, picked: bool, theme: &Theme, key: &str) -> Column {
    let amount = hover::amount(key);

    let bar_color = hover::mix_selected(key, picked, theme.outline, theme.primary);
    let name_color = hover::mix_selected(key, picked, theme.on_surface_variant, theme.primary);

    // the large element already says the picked day's time
    let said = if picked { 0.0 } else { amount };

    let time = centred(
        line(size::SM),
        role::label(spent(total)).color(theme.on_surface),
    )
    .opacity(said);

    // a day with nothing still has its place on the baseline
    let height = (usage::BAR_HEIGHT * part).max(usage::BAR_LEAST);

    let mark = Rectangle::new()
        .width(usage::BAR_WIDTH)
        .height(height)
        .radius_top_left(usage::BAR_RADIUS.min(height))
        .radius_top_right(usage::BAR_RADIUS.min(height))
        .fill(bar_color);

    let mark = Rectangle::new()
        .width(Parent)
        .height(usage::BAR_HEIGHT)
        .align_child(Center, End)
        .child(mark);

    Column::new(vec![
        Box::new(time) as Box<dyn Widget>,
        Box::new(mark),
        Box::new(centred(
            line(size::SM),
            role::label(weekday_name(day)).color(name_color),
        )),
    ])
    .width(Parent)
    .gap(space::XS)
}

fn centred(height: f32, child: impl Widget + 'static) -> Rectangle {
    Rectangle::new()
        .width(Parent)
        .height(height)
        .align_child(Center, Center)
        .child(child)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn today_ends_the_first_seven_and_each_page_follows_on() {
        assert_eq!(
            days(100, 0).collect::<Vec<_>>(),
            (94..=100).collect::<Vec<_>>()
        );
        assert_eq!(days(100, 6).last(), Some(100));
        assert_eq!(days(100, 7).last(), Some(93));
        assert_eq!(days(100, 13).next(), Some(87));
    }
}
