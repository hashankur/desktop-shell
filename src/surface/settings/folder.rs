use std::fs;
use std::path::{Path, PathBuf};

// how far down a folder's pictures are counted, so a link back up can't loop forever
const DEPTH: usize = 6;

// one folder of the wallpapers: the folders in it, and the pictures directly in it
#[derive(Default)]
pub struct Folder {
    pub path: PathBuf,
    pub folders: Vec<Sub>,
    pub pictures: Vec<PathBuf>,
}

// a folder inside, with how many pictures it holds all told
pub struct Sub {
    pub path: PathBuf,
    pub count: usize,
}

pub fn root() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;

    Some(PathBuf::from(home).join("Pictures/Wallpapers"))
}

/*
 * what is in a folder, by name: its subfolders that hold any picture at all,
 * then the pictures directly in it. hidden entries are left out. one level
 * is read at a time, so a big collection costs only the folder being looked
 * at, and its subfolders are only counted
 */
pub fn scan(path: &Path) -> Folder {
    let mut folder = Folder {
        path: path.to_path_buf(),
        ..Folder::default()
    };

    let Ok(entries) = fs::read_dir(path) else {
        return folder;
    };

    for entry in entries.filter_map(Result::ok) {
        let entry_path = entry.path();

        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }

        if entry_path.is_dir() {
            let count = count(&entry_path, DEPTH);

            if count > 0 {
                folder.folders.push(Sub {
                    path: entry_path,
                    count,
                });
            }
        } else if entry_path.is_file() && is_picture(&entry_path) {
            folder.pictures.push(entry_path);
        }
    }

    folder.folders.sort_by(|a, b| a.path.cmp(&b.path));
    folder.pictures.sort();

    folder
}

fn count(path: &Path, depth: usize) -> usize {
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };

    entries
        .filter_map(Result::ok)
        .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
        .map(|entry| {
            let path = entry.path();

            if path.is_dir() {
                if depth == 0 {
                    0
                } else {
                    count(&path, depth - 1)
                }
            } else {
                usize::from(path.is_file() && is_picture(&path))
            }
        })
        .sum()
}

// the folder the wallpaper in use is in, if it is in the collection; else the top
pub fn start(root: &Path, current: Option<&Path>) -> PathBuf {
    current
        .and_then(Path::parent)
        .filter(|parent| parent.starts_with(root))
        .map_or_else(|| root.to_path_buf(), Path::to_path_buf)
}

// the folder above, none at the top
pub fn parent(root: &Path, path: &Path) -> Option<PathBuf> {
    if path == root {
        return None;
    }

    path.parent()
        .filter(|parent| parent.starts_with(root))
        .map(Path::to_path_buf)
}

// where it is below the top, like "1-5" or "1-5/old"
pub fn label(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}

pub fn is_picture(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            matches!(
                extension.to_ascii_lowercase().as_str(),
                "jpg" | "jpeg" | "png" | "webp"
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(name: &str, files: &[&str]) -> PathBuf {
        let root = std::env::temp_dir().join(format!("yohaku-walls-{name}-{}", std::process::id()));

        let _ = fs::remove_dir_all(&root);

        for file in files {
            let path = root.join(file);

            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "").unwrap();
        }

        root
    }

    #[test]
    fn knows_pictures() {
        assert!(is_picture(Path::new("/a/b.JPG")));
        assert!(is_picture(Path::new("/a/b.webp")));
        assert!(!is_picture(Path::new("/a/b.txt")));
        assert!(!is_picture(Path::new("/a/b.mp4")));
    }

    #[test]
    fn reads_one_level_and_counts_what_is_below() {
        let root = tree(
            "scan",
            &[
                "b.png",
                "a.jpg",
                "notes.txt",
                "1-5/x.png",
                "1-5/deep/y.png",
                "empty/z.txt",
                ".hidden/h.png",
            ],
        );

        let folder = scan(&root);

        assert_eq!(folder.pictures, [root.join("a.jpg"), root.join("b.png")]);
        // "empty" has no picture and ".hidden" is hidden, so only 1-5 shows, counting both its pictures
        assert_eq!(folder.folders.len(), 1);
        assert_eq!(
            (folder.folders[0].path.clone(), folder.folders[0].count),
            (root.join("1-5"), 2)
        );

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_missing_folder_is_empty() {
        let folder = scan(Path::new("/no/such/wallpapers"));

        assert!(folder.folders.is_empty() && folder.pictures.is_empty());
    }

    #[test]
    fn starts_where_the_wallpaper_in_use_is() {
        let root = Path::new("/p/Wallpapers");

        assert_eq!(
            start(root, Some(Path::new("/p/Wallpapers/1-5/a.png"))),
            Path::new("/p/Wallpapers/1-5")
        );
        assert_eq!(start(root, Some(Path::new("/p/Wallpapers/a.png"))), root);
        // one from outside the collection, or none, starts at the top
        assert_eq!(start(root, Some(Path::new("/elsewhere/a.png"))), root);
        assert_eq!(start(root, None), root);
    }

    #[test]
    fn goes_up_to_the_top_and_no_further() {
        let root = Path::new("/p/Wallpapers");

        assert_eq!(
            parent(root, Path::new("/p/Wallpapers/1-5/old")),
            Some(PathBuf::from("/p/Wallpapers/1-5"))
        );
        assert_eq!(
            parent(root, Path::new("/p/Wallpapers/1-5")),
            Some(root.to_path_buf())
        );
        assert_eq!(parent(root, root), None);

        assert_eq!(label(root, Path::new("/p/Wallpapers/1-5/old")), "1-5/old");
    }
}
