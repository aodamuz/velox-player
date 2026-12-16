use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{FOLDERID_LocalAppData, SHGetKnownFolderPath, KF_FLAG_CREATE};

const MAX_HISTORY_ITEMS: usize = 30;

#[derive(Debug, Clone)]
pub struct HistoryEntry {
    pub path: PathBuf,
    pub title: String,
    pub last_played_secs: u64,
}

#[derive(Debug, Clone)]
pub struct PersistedState {
    pub volume: f64,
    pub muted: bool,
    pub compressor_enabled: bool,
    pub history: Vec<HistoryEntry>,
}

impl Default for PersistedState {
    fn default() -> Self {
        Self {
            volume: 0.85,
            muted: false,
            compressor_enabled: true,
            history: Vec::new(),
        }
    }
}

impl PersistedState {
    pub fn record_played(&mut self, path: &Path) {
        let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let clean_str = canonical.to_string_lossy();
        let normalized_path = PathBuf::from(clean_str.strip_prefix(r"\\?\").unwrap_or(&clean_str));
        let norm_key = normalize_key(&normalized_path);

        self.history
            .retain(|entry| normalize_key(&entry.path) != norm_key);

        let title = normalized_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Media")
            .to_string();

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        self.history.insert(
            0,
            HistoryEntry {
                path: normalized_path,
                title,
                last_played_secs: now,
            },
        );
        self.history.truncate(MAX_HISTORY_ITEMS);
    }

    pub fn load() -> Self {
        let Some(file_path) = state_file_path() else {
            return Self::default();
        };
        let Ok(raw) = fs::read_to_string(&file_path) else {
            return Self::default();
        };

        let mut state = Self::default();
        for line in raw.lines() {
            if let Some(val) = line.strip_prefix("volume=") {
                if let Ok(v) = val.trim().parse::<f64>() {
                    if v.is_finite() {
                        state.volume = v.clamp(0.0, 1.0);
                    }
                }
            } else if let Some(val) = line.strip_prefix("muted=") {
                state.muted = val.trim() == "1" || val.trim().eq_ignore_ascii_case("true");
            } else if let Some(val) = line.strip_prefix("compressor=") {
                state.compressor_enabled =
                    val.trim() == "1" || val.trim().eq_ignore_ascii_case("true");
            } else if let Some(val) = line.strip_prefix("history=") {
                if let Some((ts_str, path_str)) = val.split_once('\t') {
                    let path_trimmed = path_str.trim();
                    if !path_trimmed.is_empty() {
                        let p = PathBuf::from(path_trimmed);
                        let title = p
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or(path_trimmed)
                            .to_string();
                        let ts = ts_str.trim().parse::<u64>().unwrap_or(0);
                        state.history.push(HistoryEntry {
                            path: p,
                            title,
                            last_played_secs: ts,
                        });
                    }
                }
            }
        }
        state.history.truncate(MAX_HISTORY_ITEMS);
        state
    }

    pub fn save(&self) {
        let Some(file_path) = state_file_path() else {
            return;
        };
        if let Some(parent) = file_path.parent() {
            let _ = fs::create_dir_all(parent);
        }

        let mut out = String::new();
        out.push_str(&format!("volume={:.4}\n", self.volume.clamp(0.0, 1.0)));
        out.push_str(&format!("muted={}\n", if self.muted { 1 } else { 0 }));
        out.push_str(&format!(
            "compressor={}\n",
            if self.compressor_enabled { 1 } else { 0 }
        ));
        for entry in self.history.iter().take(MAX_HISTORY_ITEMS) {
            let p_str = entry.path.to_string_lossy().replace(['\n', '\r', '\t'], " ");
            out.push_str(&format!("history={}\t{}\n", entry.last_played_secs, p_str));
        }

        let _ = fs::write(&file_path, out);
    }
}

fn normalize_key(path: &Path) -> String {
    let s = path.to_string_lossy().to_ascii_lowercase();
    s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
}

fn state_file_path() -> Option<PathBuf> {
    unsafe {
        if let Ok(pwstr) = SHGetKnownFolderPath(&FOLDERID_LocalAppData, KF_FLAG_CREATE.0 as u32, None)
        {
            let dir_str = pwstr.to_string().ok();
            CoTaskMemFree(Some(pwstr.0 as *const _));
            if let Some(base) = dir_str {
                return Some(PathBuf::from(base).join("VeloxPlayer").join("state.dat"));
            }
        }
    }
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|base| base.join("VeloxPlayer").join("state.dat"))
}
