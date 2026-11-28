use std::env;
use std::path::Path;
use std::sync::OnceLock;

use amane::{Color, Monitor, Parent, Rectangle};

use crate::theme::toast;

// which corner of the screen the wash sits in; the shader wants it as 0 or 1 on each axis
pub enum Corner {
    TopRight,
    BottomRight,
    BottomLeft,
}

impl Corner {
    fn at(&self) -> (f32, f32) {
        match self {
            Corner::TopRight => (1.0, 0.0),
            Corner::BottomRight => (1.0, 1.0),
            Corner::BottomLeft => (0.0, 1.0),
        }
    }
}

/*
 * how big the window is for text this big, measured from the screen's corner
 * to the text's far corner: a few times the text, but never past the screen
 */
pub fn window(text: (f32, f32), monitor: &Monitor) -> (f32, f32) {
    let width = (text.0 * toast::REACH_X).min(monitor.width as f32);
    let height = (text.1 * toast::REACH_Y).min(monitor.height as f32);

    (width.max(text.0), height.max(text.1))
}

/*
 * an uneven pool of dark in the screen's corner, like ink let into wet paper:
 * dense over the text and gone before the window's edges, so there is no edge
 * to see over a light window. it is a shader, and the rectangle is the whole
 * window. nothing in it is random at run: the same size of text gets the same shape
 */
pub fn corner(corner: Corner, color: Color, text: (f32, f32)) -> Rectangle {
    let wash = Rectangle::new().width(Parent).height(Parent);

    // a missing file is no wash, not a crash: the shell panics on a shader it can't read
    let Some(path) = shader() else {
        return wash;
    };

    let (x, y) = corner.at();
    let opacity = f32::from(color.alpha()) / 255.0 * toast::SCRIM_OPACITY;

    let rgb = |part: u8| f32::from(part) / 255.0;

    wash.shader(path).shader_values(vec![
        [
            rgb(color.red()),
            rgb(color.green()),
            rgb(color.blue()),
            opacity,
        ],
        [x, y, text.0, text.1],
        [
            text.1 * toast::SWAY,
            text.1 * toast::LOBES,
            toast::SEED,
            toast::ROUNDNESS,
        ],
    ])
}

// the shader lives in this project, next to src
fn shader() -> Option<&'static str> {
    static PATH: OnceLock<Option<String>> = OnceLock::new();

    PATH.get_or_init(|| {
        let home = env::var("HOME").ok()?;
        let path = format!("{home}/.config/amane/yohaku/shaders/wash.wgsl");

        Path::new(&path).is_file().then_some(path)
    })
    .as_deref()
}
