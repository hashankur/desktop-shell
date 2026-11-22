use amane::Weight;

/*
 * the type scale every surface picks from, in the order tailwind sets its
 * own: a few steps, no two a pixel apart, so the same kind of text is the
 * same size wherever it sits. surfaces take a step through a role (see
 * role.rs), not by writing a size and a weight of their own
 */
pub mod size {
    // the bar's units and the am/pm after a time; nothing else goes this small
    pub const XS: f32 = 12.0;
    // labels, hints, meta lines, and the bar's text
    pub const SM: f32 = 14.0;
    // running text: a notification's body, the agenda, the month's numbers, the bar's time
    pub const BASE: f32 = 16.0;
    // a line of a list, an osd label, a notification's summary
    pub const MD: f32 = 18.0;
    // a block's heading: the month's name, the artist, the lock date
    pub const LG: f32 = 22.0;
    // a title: the playing track, a long query
    pub const XL: f32 = 32.0;
    // the large element of a surface: the day, a query, a heading
    pub const DISPLAY: f32 = 88.0;
    // the lock screen's time
    pub const CLOCK: f32 = 230.0;
}

pub mod weight {
    use super::Weight;

    // only for large text typed into or titled, where a thin stroke still reads
    pub const LIGHT: Weight = Weight::Light;
    // the base of every small text: a weight up from regular, so thin strokes hold on the scrim
    pub const MEDIUM: Weight = Weight::Medium;
    // emphasis: a summary, a title, a heading
    pub const SEMIBOLD: Weight = Weight::SemiBold;
    // the biggest text, and today in the month
    pub const BOLD: Weight = Weight::Bold;
}

// how tall a line of text sits, as a multiple of its size, so rows line up whatever is in them
pub const LEADING: f32 = 1.5;
// the display size's lines sit tight, since they are not read as a paragraph
pub const LEADING_DISPLAY: f32 = 1.1;

pub fn line(size: f32) -> f32 {
    size * LEADING
}
