use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::UNIX_EPOCH;

use amane::Service;

use super::Settings;
use crate::files;
use crate::theme::{self, settings};

// what the appearance page knows about a wallpaper beyond its name
#[derive(Clone, Default, PartialEq)]
pub struct Picture {
    // a small copy for the preview, only set once it is whole on disk: amane remembers a picture it failed to decode
    pub thumb: Option<PathBuf>,

    // the wallpaper's own width and height
    pub size: Option<(u32, u32)>,
}

impl Picture {
    pub fn resolution(&self) -> Option<String> {
        self.size.map(|(width, height)| format!("{width}×{height}"))
    }
}

/*
 * what is left to make, and whether a thread is making it. there is one
 * request at a time: asking for another folder drops what was left of the
 * last, so a long folder you have walked out of stops costing anything
 */
struct Work {
    // a folder's pictures, not yet looked at on disk
    request: Option<Request>,
    // the ones with no small copy yet, next one first
    queue: Vec<PathBuf>,
    running: bool,
}

struct Request {
    pictures: Vec<PathBuf>,
    first: Option<PathBuf>,
}

static WORK: Mutex<Work> = Mutex::new(Work {
    request: None,
    queue: Vec::new(),
    running: false,
});

fn work() -> MutexGuard<'static, Work> {
    WORK.lock().unwrap_or_else(PoisonError::into_inner)
}

// lets the next request start a thread however this one ends
struct Done;

impl Drop for Done {
    fn drop(&mut self) {
        work().running = false;
    }
}

/*
 * finds or makes the small copy and the size of a folder's wallpapers, off
 * the ui thread. the wallpapers are full size, some 8k wide, far too big to
 * decode each time the selection moves, so a copy is kept in yohaku's cache,
 * named after the file's path, size and age so a changed file gets a new
 * one. the ones already cached go to the page at once, the rest one by one
 * at low priority, the wallpaper in use first. only the folder being looked
 * at is made, so a big collection costs nothing until it is opened
 */
pub fn look_up(pictures: Vec<PathBuf>, first: Option<PathBuf>) {
    let mut work = work();

    work.request = Some(Request { pictures, first });
    work.queue.clear();

    // the thread already running picks the new request up
    if work.running {
        return;
    }

    work.running = true;
    drop(work);

    thread::spawn(run);
}

// the selected picture's copy is wanted next, not after the rest of the folder's
pub fn prefer(path: &Path) {
    bring_forward(&mut work().queue, path);
}

fn run() {
    let _done = Done;

    let folder = theme::cache_folder().join("thumbs");

    loop {
        let request = work().request.take();

        if let Some(request) = request {
            let mut cached = HashMap::new();
            let mut missing = Vec::new();

            for path in request.pictures {
                match find(&folder, &path) {
                    Some(picture) => {
                        cached.insert(path, picture);
                    }
                    None => missing.push(path),
                }
            }

            if !cached.is_empty() {
                store(cached);
            }

            let mut work = work();

            // another folder was asked for while this one was looked at, so this one is dropped
            if work.request.is_none() {
                work.queue = order(missing, request.first.as_deref());
            }
        }

        let next = {
            let mut work = work();

            if work.queue.is_empty() {
                if work.request.is_none() {
                    work.running = false;

                    return;
                }

                continue;
            }

            work.queue.remove(0)
        };

        if let Some(picture) = make(&folder, &next) {
            store(HashMap::from([(next, picture)]));
        }
    }
}

// the one in use first, then the rest as they were
fn order(mut missing: Vec<PathBuf>, first: Option<&Path>) -> Vec<PathBuf> {
    if let Some(first) = first {
        bring_forward(&mut missing, first);
    }

    missing
}

fn bring_forward(queue: &mut Vec<PathBuf>, path: &Path) {
    if let Some(index) = queue.iter().position(|queued| queued == path) {
        let queued = queue.remove(index);

        queue.insert(0, queued);
    }
}

// writes only what is new, since a write redraws the surface
fn store(found: HashMap<PathBuf, Picture>) {
    let changed = {
        let settings = Settings::read();

        found
            .iter()
            .any(|(path, picture)| settings.pictures.get(path) != Some(picture))
    };

    if changed {
        Settings::write().pictures.extend(found);
    }
}

fn key(path: &Path) -> Option<String> {
    let meta = fs::metadata(path).ok()?;
    let modified = meta
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_secs();

    let mut hasher = DefaultHasher::new();

    path.hash(&mut hasher);
    modified.hash(&mut hasher);
    meta.len().hash(&mut hasher);

    Some(format!("{:016x}", hasher.finish()))
}

fn find(folder: &Path, path: &Path) -> Option<Picture> {
    let key = key(path)?;
    let thumb = folder.join(format!("{key}.jpg"));

    let size = fs::read_to_string(folder.join(format!("{key}.size")))
        .ok()
        .and_then(|text| parse_size(&text))?;

    thumb.is_file().then_some(Picture {
        thumb: Some(thumb),
        size: Some(size),
    })
}

/*
 * one magick call reads the size and writes the copy; the copy is written
 * aside and moved in, so a decode never sees half a file
 */
fn make(folder: &Path, path: &Path) -> Option<Picture> {
    let key = key(path)?;

    fs::create_dir_all(folder).ok()?;

    let thumb = folder.join(format!("{key}.jpg"));
    let partial = folder.join(format!("{key}.part.jpg"));

    // only the first frame of anything animated
    let mut source = OsString::from(path.as_os_str());
    source.push("[0]");

    let fit = format!("{}x{}^", settings::THUMB_WIDTH, settings::THUMB_HEIGHT);

    let output = Command::new("nice")
        .args(["-n", "19", "magick"])
        .arg(source)
        .args([
            "-format",
            "%w %h",
            "-write",
            "info:-",
            "-thumbnail",
            &fit,
            "-quality",
            "85",
        ])
        .arg(&partial)
        .output()
        .ok()?;

    if !output.status.success() || fs::rename(&partial, &thumb).is_err() {
        let _ = fs::remove_file(&partial);

        return None;
    }

    let size = parse_size(&String::from_utf8_lossy(&output.stdout));

    if let Some((width, height)) = size {
        let _ = files::write_atomic(
            &folder.join(format!("{key}.size")),
            &format!("{width} {height}"),
        );
    }

    Some(Picture {
        thumb: Some(thumb),
        size,
    })
}

fn parse_size(text: &str) -> Option<(u32, u32)> {
    let mut parts = text.split_whitespace();

    let width = parts.next()?.parse().ok()?;
    let height = parts.next()?.parse().ok()?;

    Some((width, height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_size_magick_prints() {
        assert_eq!(parse_size("5120 2850"), Some((5120, 2850)));
        assert_eq!(parse_size("1920 1080\n"), Some((1920, 1080)));
        assert_eq!(parse_size(""), None);
        assert_eq!(parse_size("wide tall"), None);
        assert_eq!(parse_size("1920"), None);
    }

    #[test]
    fn the_wanted_picture_moves_to_the_front_and_the_rest_keep_their_order() {
        let list = |names: &[&str]| names.iter().map(PathBuf::from).collect::<Vec<_>>();

        let mut queue = list(&["a", "b", "c", "d"]);

        bring_forward(&mut queue, Path::new("c"));
        assert_eq!(queue, list(&["c", "a", "b", "d"]));

        // one that is not queued changes nothing
        bring_forward(&mut queue, Path::new("z"));
        assert_eq!(queue, list(&["c", "a", "b", "d"]));

        assert_eq!(
            order(list(&["a", "b"]), Some(Path::new("b"))),
            list(&["b", "a"])
        );
        assert_eq!(order(list(&["a", "b"]), None), list(&["a", "b"]));
    }

    #[test]
    fn writes_the_resolution_with_a_times_sign() {
        let picture = Picture {
            thumb: None,
            size: Some((3840, 1609)),
        };

        assert_eq!(picture.resolution().as_deref(), Some("3840×1609"));
        assert_eq!(Picture::default().resolution(), None);
    }
}
