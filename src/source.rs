//! What can be played: video files, DVDs (disc, disc image or VIDEO_TS folder)
//! and network streams.

use std::path::{Path, PathBuf};

use gtk::{gio, glib};

use gtk::prelude::*;

#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    File(PathBuf),
    /// A DVD: drive (/dev/sr0), disc image (.iso, .img) or folder with VIDEO_TS.
    Disc(PathBuf),
    /// An http(s) stream.
    Url(String),
}

/// Disc images are played as DVDs.
fn is_disc_image(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("iso") || e.eq_ignore_ascii_case("img"))
}

/// A folder that holds a DVD (it contains VIDEO_TS, or it is VIDEO_TS).
fn disc_folder(path: &Path) -> Option<PathBuf> {
    if path.join("VIDEO_TS").is_dir() {
        return Some(path.to_owned());
    }
    if path.is_dir() && path.file_name().is_some_and(|n| n.eq_ignore_ascii_case("VIDEO_TS")) {
        return path.parent().map(Path::to_owned);
    }
    None
}

impl Source {
    /// A source from a command-line argument or a dropped file.
    pub fn from_file(file: &gio::File) -> Option<Self> {
        match file.path() {
            Some(path) => Self::from_path(&path),
            None => Self::from_text(&file.uri()),
        }
    }

    pub fn from_path(path: &Path) -> Option<Self> {
        if let Some(folder) = disc_folder(path) {
            return Some(Self::Disc(folder));
        }
        if path.is_dir() {
            return None;
        }
        if is_disc_image(path) || path.starts_with("/dev") {
            return Some(Self::Disc(path.to_owned()));
        }
        Some(Self::File(path.to_owned()))
    }

    /// A typed address: http(s) streams, dvd:// or a local path.
    pub fn from_text(text: &str) -> Option<Self> {
        let text = text.trim();
        if text.starts_with("http://") || text.starts_with("https://") {
            return Some(Self::Url(text.to_owned()));
        }
        if let Some(rest) = text.strip_prefix("dvd://") {
            return Some(Self::Disc(PathBuf::from(if rest.is_empty() { "/dev/sr0" } else { rest })));
        }
        if let Some(rest) = text.strip_prefix("file://") {
            return glib::filename_from_uri(&format!("file://{rest}"))
                .ok()
                .and_then(|(path, _)| Self::from_path(&path));
        }
        text.starts_with('/').then(|| Self::from_path(Path::new(text))).flatten()
    }

    /// The first optical drive, if the system has one.
    pub fn drive() -> Option<Self> {
        ["/dev/sr0", "/dev/cdrom", "/dev/dvd"]
            .into_iter()
            .map(Path::new)
            .find(|p| p.exists())
            .map(|p| Self::Disc(p.to_owned()))
    }

    pub fn uri(&self) -> String {
        match self {
            Self::File(path) => glib::filename_to_uri(path, None)
                .map(|u| u.to_string())
                .unwrap_or_default(),
            Self::Disc(path) => format!("dvd://{}", path.display()),
            Self::Url(url) => url.clone(),
        }
    }

    pub fn title(&self) -> String {
        match self {
            Self::File(path) | Self::Disc(path) => path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string()),
            Self::Url(url) => url
                .rsplit('/')
                .find(|s| !s.is_empty())
                .unwrap_or(url)
                .to_owned(),
        }
    }

    pub fn path(&self) -> Option<&Path> {
        match self {
            Self::File(path) => Some(path),
            _ => None,
        }
    }

    pub fn is_disc(&self) -> bool {
        matches!(self, Self::Disc(_))
    }
}

/// Video files of the folder `file` is in, sorted naturally (episodes in order).
pub fn folder_playlist(file: &Path) -> Vec<Source> {
    let Some(dir) = file.parent() else {
        return vec![Source::File(file.to_owned())];
    };
    let mut list = aco_common::siblings(dir, "video/");
    if !list.iter().any(|p| p == file) {
        list.push(file.to_owned());
    }
    list.sort_by(|a, b| natural(&a.to_string_lossy(), &b.to_string_lossy()));
    list.into_iter().map(Source::File).collect()
}

/// Case-insensitive order where "Episode 2" comes before "Episode 10".
fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    let key = |s: &str| {
        let mut parts = Vec::new();
        let mut number = String::new();
        for c in s.to_lowercase().chars() {
            if c.is_ascii_digit() {
                number.push(c);
            } else {
                if !number.is_empty() {
                    parts.push((1u8, format!("{:0>20}", number), String::new()));
                    number.clear();
                }
                parts.push((0u8, String::new(), c.to_string()));
            }
        }
        if !number.is_empty() {
            parts.push((1u8, format!("{:0>20}", number), String::new()));
        }
        parts
    };
    key(a).cmp(&key(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_discs_and_order() {
        assert_eq!(Source::from_text("https://x.org/a.mp4"), Some(Source::Url("https://x.org/a.mp4".into())));
        assert_eq!(Source::from_text("dvd://"), Some(Source::Disc("/dev/sr0".into())));
        assert_eq!(Source::Disc("/m/film.iso".into()).uri(), "dvd:///m/film.iso");
        assert!(is_disc_image(Path::new("/a/B.IMG")));
        assert_eq!(natural("Ep 2.mkv", "Ep 10.mkv"), std::cmp::Ordering::Less);
    }
}
