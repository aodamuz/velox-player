use std::cmp::Ordering;
use std::fs;
use std::path::{Path, PathBuf};

const VIDEO_EXTS: &[&str] = &[
    "mp4", "m4v", "mkv", "webm", "mov", "avi", "wmv", "ts", "m2ts", "3gp",
];

const AUDIO_EXTS: &[&str] = &[
    "mp3", "flac", "wav", "aac", "m4a", "ogg", "opus", "wma", "alac",
];

pub fn is_supported_media(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    let lower = ext.to_ascii_lowercase();
    VIDEO_EXTS.contains(&lower.as_str()) || AUDIO_EXTS.contains(&lower.as_str())
}

pub fn is_audio_extension(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    let lower = ext.to_ascii_lowercase();
    AUDIO_EXTS.contains(&lower.as_str())
}

pub struct Playlist {
    items: Vec<PathBuf>,
    current_index: usize,
}

impl Playlist {
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            current_index: 0,
        }
    }

    pub fn load_from_file(&mut self, target: &Path) {
        let canonical = fs::canonicalize(target).unwrap_or_else(|_| target.to_path_buf());
        let parent = canonical.parent();

        let mut discovered: Vec<PathBuf> = Vec::new();
        if let Some(dir) = parent {
            if let Ok(entries) = fs::read_dir(dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_file() && is_supported_media(&path) {
                        discovered.push(path);
                    }
                }
            }
        }

        if discovered.is_empty() {
            discovered.push(canonical.clone());
        } else {
            discovered.sort_by(|a, b| {
                let na = a.file_name().and_then(|s| s.to_str()).unwrap_or("");
                let nb = b.file_name().and_then(|s| s.to_str()).unwrap_or("");
                natural_cmp(na, nb)
            });
        }

        let target_norm = normalize_for_match(&canonical);
        self.current_index = discovered
            .iter()
            .position(|p| normalize_for_match(p) == target_norm)
            .unwrap_or(0);
        self.items = discovered;
    }

    pub fn current(&self) -> Option<&PathBuf> {
        self.items.get(self.current_index)
    }

    pub fn current_title(&self) -> String {
        self.current()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or("Velox Player")
            .to_string()
    }

    pub fn position_label(&self) -> String {
        if self.items.is_empty() {
            String::new()
        } else {
            format!("{}/{}", self.current_index + 1, self.items.len())
        }
    }

    pub fn next(&mut self) -> Option<PathBuf> {
        if self.items.len() <= 1 {
            return None;
        }
        self.current_index = (self.current_index + 1) % self.items.len();
        self.items.get(self.current_index).cloned()
    }

    pub fn prev(&mut self) -> Option<PathBuf> {
        if self.items.len() <= 1 {
            return None;
        }
        self.current_index = if self.current_index == 0 {
            self.items.len() - 1
        } else {
            self.current_index - 1
        };
        self.items.get(self.current_index).cloned()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }
}

fn normalize_for_match(path: &Path) -> String {
    let s = path.to_string_lossy().to_ascii_lowercase();
    s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
}

/// Natural alphanumeric comparison so `Episode 2.mkv` sorts before `Episode 10.mkv`.
fn natural_cmp(a: &str, b: &str) -> Ordering {
    let mut ia = a.chars().peekable();
    let mut ib = b.chars().peekable();

    loop {
        match (ia.peek(), ib.peek()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(&ca), Some(&cb)) => {
                if ca.is_ascii_digit() && cb.is_ascii_digit() {
                    let mut na: u64 = 0;
                    let mut len_a = 0usize;
                    while let Some(&d) = ia.peek() {
                        if d.is_ascii_digit() {
                            na = na.saturating_mul(10).saturating_add((d as u8 - b'0') as u64);
                            len_a += 1;
                            ia.next();
                        } else {
                            break;
                        }
                    }

                    let mut nb: u64 = 0;
                    let mut len_b = 0usize;
                    while let Some(&d) = ib.peek() {
                        if d.is_ascii_digit() {
                            nb = nb.saturating_mul(10).saturating_add((d as u8 - b'0') as u64);
                            len_b += 1;
                            ib.next();
                        } else {
                            break;
                        }
                    }

                    match na.cmp(&nb) {
                        Ordering::Equal => {
                            if len_a != len_b {
                                return len_a.cmp(&len_b);
                            }
                        }
                        other => return other,
                    }
                } else {
                    let la = ca.to_ascii_lowercase();
                    let lb = cb.to_ascii_lowercase();
                    match la.cmp(&lb) {
                        Ordering::Equal => {
                            ia.next();
                            ib.next();
                        }
                        other => return other,
                    }
                }
            }
        }
    }
}
