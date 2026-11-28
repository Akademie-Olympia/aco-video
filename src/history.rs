//! Watching history: where each video was stopped, for "Continue watching"
//! and for resuming. Stored as tab-separated lines in
//! ~/.local/state/aco/video/history (uri, title, position, length, time).

use std::path::PathBuf;

/// Videos shorter than this are not remembered (clips, previews).
const MIN_LENGTH: f64 = 120.0;
/// Close to the end counts as watched.
const END_MARGIN: f64 = 30.0;
const KEEP: usize = 60;

#[derive(Clone, Debug)]
pub struct Entry {
    pub uri: String,
    pub title: String,
    pub position: f64,
    pub length: f64,
    pub watched: i64,
}

impl Entry {
    pub fn progress(&self) -> f64 {
        if self.length > 0.0 { (self.position / self.length).clamp(0.0, 1.0) } else { 0.0 }
    }
}

pub struct History {
    entries: Vec<Entry>,
}

fn file() -> PathBuf {
    aco_common::data_dir(aco_common::state_home(), "video").join("history")
}

fn clean(text: &str) -> String {
    text.replace(['\t', '\n', '\r'], " ")
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

impl History {
    pub fn load() -> Self {
        let entries = std::fs::read_to_string(file())
            .unwrap_or_default()
            .lines()
            .filter_map(|line| {
                let f: Vec<&str> = line.split('\t').collect();
                (f.len() == 5).then(|| Entry {
                    uri: f[0].to_owned(),
                    title: f[1].to_owned(),
                    position: f[2].parse().unwrap_or(0.0),
                    length: f[3].parse().unwrap_or(0.0),
                    watched: f[4].parse().unwrap_or(0),
                })
            })
            .collect();
        Self { entries }
    }

    fn save(&self) {
        let text: String = self
            .entries
            .iter()
            .map(|e| format!("{}\t{}\t{:.0}\t{:.0}\t{}\n", e.uri, clean(&e.title), e.position, e.length, e.watched))
            .collect();
        let path = file();
        let temporary = path.with_extension("tmp");
        if std::fs::write(&temporary, text).is_ok() {
            let _ = std::fs::rename(temporary, path);
        }
    }

    /// Where to continue `uri` (only if it was stopped well inside).
    pub fn resume_point(&self, uri: &str) -> Option<f64> {
        self.entries
            .iter()
            .find(|e| e.uri == uri)
            .filter(|e| e.position > END_MARGIN && e.position < e.length - END_MARGIN)
            .map(|e| e.position)
    }

    /// Record the position of `uri`; finished videos drop out of the list.
    pub fn update(&mut self, uri: &str, title: &str, position: f64, length: f64) {
        if length < MIN_LENGTH || uri.starts_with("http") {
            return;
        }
        self.entries.retain(|e| e.uri != uri);
        if position < length - END_MARGIN {
            self.entries.insert(0, Entry {
                uri: uri.to_owned(),
                title: title.to_owned(),
                position,
                length,
                watched: now(),
            });
            self.entries.truncate(KEEP);
        }
        self.save();
    }

    pub fn remove(&mut self, uri: &str) {
        self.entries.retain(|e| e.uri != uri);
        self.save();
    }

    /// Started, unfinished videos, most recent first, whose files still exist.
    pub fn recent(&self, count: usize) -> Vec<Entry> {
        self.entries
            .iter()
            .filter(|e| e.position > END_MARGIN)
            .filter(|e| {
                !e.uri.starts_with("file://")
                    || gtk::glib::filename_from_uri(&e.uri).is_ok_and(|(p, _)| p.exists())
            })
            .take(count)
            .cloned()
            .collect()
    }
}
