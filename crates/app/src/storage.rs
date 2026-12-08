// Copyright (c) 2026 CreatorOps Studio
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in all
// copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.

//! Layer 5 storage for usage data (spec/architecture-spec.md §2.5, §7;
//! spec/ui-spec.md §6).
//!
//! Plain JSON in the user's local application data directory, std only
//! plus `serde_json` (already a dependency) — no new crates. Only paths
//! and tool ids are stored, never file contents, never passwords (§7.2).
//!
//! Layout (`usage.json`):
//! - `favourites`: tool ids, most-recent-first, never expire (§6.1).
//! - `recently_used`: one entry per tool, most-recent-first, with the
//!   time of the last successful run and the number of successful runs
//!   in the last 14 days (§6.2, §6.3). Display is capped at 6; the
//!   counts are kept separately and are not capped.
//! - `recent_files`: outputs of successful runs only, most-recent-first
//!   (§6.4). The list holds 8; Home shows the first 6.
//! - `dismissed_promotion`: tools whose frequent-tool promotion the
//!   user dismissed, with the time the dismissal lifts (§6.3). Stored
//!   only in M7 — the promotion UI is not M7 scope.
//!
//! `load()` never crashes: a missing or corrupt file yields an empty
//! `Usage`. `save()` never crashes either: it writes atomically
//! (temporary file + rename) and a failure is silent.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// Maximum entries held for recently used tools (display cap, §6.2).
pub const MAX_RECENTLY_USED: usize = 6;
/// Maximum recent files held (§6.4; Home shows the first 6).
pub const MAX_RECENT_FILES: usize = 8;
/// Rolling window for the frequent-tool count (§6.3): 14 days.
pub const USES_WINDOW_SECS: u64 = 14 * 24 * 60 * 60;

/// One recently used tool (§6.2).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecentTool {
    /// Stable spec id of the tool.
    pub tool_id: String,
    /// Unix time of the last successful run.
    pub last_used_unix: u64,
    /// Successful runs in the last 14 days.
    pub uses_14d: u32,
}

/// One recent output file (§6.4). Paths only — never file contents.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecentFile {
    /// Full path of the output file.
    pub path: String,
    /// Spec id of the tool that produced it.
    pub tool_id: String,
    /// Unix time it was produced.
    pub produced_unix: u64,
    /// Output size in bytes.
    pub size: u64,
}

/// A dismissed frequent-tool promotion (§6.3): the tool, and the Unix
/// time after which it may be promoted again.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DismissedPromotion {
    pub tool_id: String,
    pub until_unix: u64,
}

/// All persisted usage data. Missing fields in an older file default
/// to empty, so the format can grow without a migration step.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Usage {
    #[serde(default)]
    pub favourites: Vec<String>,
    #[serde(default)]
    pub recently_used: Vec<RecentTool>,
    #[serde(default)]
    pub recent_files: Vec<RecentFile>,
    #[serde(default)]
    pub dismissed_promotion: Vec<DismissedPromotion>,
}

/// Current Unix time in seconds. Falls back to 0 if the clock is
/// before the epoch (never expected on a real machine).
pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// The user's home directory, if one can be found.
pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(PathBuf::from))
}

/// Path of the usage file:
/// - Windows: `%APPDATA%/PDF All in One 247/usage.json`
/// - macOS: `~/Library/Application Support/PDF All in One 247/usage.json`
/// - Linux: `~/.local/share/pdf-all-in-one-247/usage.json`
/// Falls back to the system temp directory when no home directory is
/// known, so load/save still have a defined location.
pub fn usage_path() -> PathBuf {
    let home = home_dir();
    if cfg!(target_os = "windows") {
        if let Some(appdata) = std::env::var_os("APPDATA").map(PathBuf::from) {
            return appdata.join("PDF All in One 247").join("usage.json");
        }
    } else if cfg!(target_os = "macos") {
        if let Some(home) = home {
            return home
                .join("Library")
                .join("Application Support")
                .join("PDF All in One 247")
                .join("usage.json");
        }
    } else if let Some(home) = home {
        return home
            .join(".local")
            .join("share")
            .join("pdf-all-in-one-247")
            .join("usage.json");
    }
    std::env::temp_dir()
        .join("pdf-all-in-one-247")
        .join("usage.json")
}

/// Load usage data from `path`. A missing, unreadable, or corrupt file
/// yields an empty `Usage` — never an error, never a crash.
pub fn load_from(path: &Path) -> Usage {
    let Ok(text) = fs::read_to_string(path) else {
        return Usage::default();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

/// Load usage data from the standard location.
pub fn load() -> Usage {
    load_from(&usage_path())
}

/// Save usage data to `path`, atomically (temporary file + rename),
/// creating parent directories as needed. Any failure is silent: the
/// application must never crash because usage data could not be saved.
pub fn save_to(usage: &Usage, path: &Path) {
    let Ok(text) = serde_json::to_string_pretty(usage) else {
        return;
    };
    let Some(parent) = path.parent() else {
        return;
    };
    if fs::create_dir_all(parent).is_err() {
        return;
    }
    let tmp = parent.join(".usage.json.tmp");
    if fs::write(&tmp, text).is_err() {
        return;
    }
    let _ = fs::rename(&tmp, path);
}

/// Save usage data to the standard location.
pub fn save(usage: &Usage) {
    save_to(usage, &usage_path());
}

/// Application settings (M15, boss point 5: Settings must work —
/// spec/architecture-spec.md §7: interface language, default output
/// folder, update channel, engine preferences, onboarding seen).
/// Stored as plain local JSON next to `usage.json`
/// (`settings.json`); no account, no identifier. Missing fields in
/// an older file default, so the format can grow without migration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    /// Interface language code (`"en"`, `"ar"`, `"de"`); `None` =
    /// English, the spec default (arch §6.1).
    #[serde(default)]
    pub language: Option<String>,
    /// Default output folder for runs; `None` = the input file's
    /// folder (the §5.3 default). A per-run folder picked on a tool
    /// page still wins over this for that run.
    #[serde(default)]
    pub default_output_dir: Option<PathBuf>,
    /// Update channel: `"stable"` (default) or `"beta"`.
    #[serde(default = "default_channel")]
    pub update_channel: String,
    /// M16: interface theme (`"dark"` default, or `"light"`). An
    /// unknown stored value falls back to Dark at read time
    /// (`Theme::from_name`); the stored string itself is kept.
    #[serde(default = "default_theme")]
    pub theme: String,
    /// Whether the first-run onboarding has been seen.
    #[serde(default)]
    pub onboarding_seen: bool,
}

fn default_theme() -> String {
    "dark".to_string()
}

fn default_channel() -> String {
    "stable".to_string()
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            language: None,
            default_output_dir: None,
            update_channel: default_channel(),
            theme: default_theme(),
            onboarding_seen: false,
        }
    }
}

/// Path of the settings file: same directory as `usage.json`,
/// named `settings.json`.
pub fn settings_path() -> PathBuf {
    usage_path().with_file_name("settings.json")
}

/// Load settings from `path`. A missing, unreadable, or corrupt file
/// yields default settings — never an error, never a crash.
pub fn load_settings_from(path: &Path) -> Settings {
    let Ok(text) = fs::read_to_string(path) else {
        return Settings::default();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

/// Load settings from the standard location.
pub fn load_settings() -> Settings {
    load_settings_from(&settings_path())
}

/// Save settings to `path`, atomically (temporary file + rename),
/// creating parent directories as needed. Any failure is silent.
pub fn save_settings_to(settings: &Settings, path: &Path) {
    let Ok(text) = serde_json::to_string_pretty(settings) else {
        return;
    };
    let Some(parent) = path.parent() else {
        return;
    };
    if fs::create_dir_all(parent).is_err() {
        return;
    }
    let tmp = parent.join(".settings.json.tmp");
    if fs::write(&tmp, text).is_err() {
        return;
    }
    let _ = fs::rename(&tmp, path);
}

/// Save settings to the standard location.
pub fn save_settings(settings: &Settings) {
    save_settings_to(settings, &settings_path());
}

impl Usage {
    /// Favourite tool ids, most-recent-first.
    pub fn favourite_ids(&self) -> &[String] {
        &self.favourites
    }

    /// Whether a tool is favourited.
    pub fn is_favourite(&self, tool_id: &str) -> bool {
        self.favourites.iter().any(|id| id == tool_id)
    }

    /// Toggle a favourite (§6.1): immediate, no confirmation. Returns
    /// the new state (`true` = now favourited). A newly starred tool
    /// goes to the front; un-starring removes it.
    pub fn toggle_favourite(&mut self, tool_id: &str) -> bool {
        if let Some(pos) = self.favourites.iter().position(|id| id == tool_id) {
            self.favourites.remove(pos);
            false
        } else {
            self.favourites.insert(0, tool_id.to_string());
            true
        }
    }

    /// Recently used tool ids for display, most-recent-first, capped
    /// at 6 (§6.2).
    pub fn recently_used_ids(&self) -> Vec<&str> {
        self.recently_used
            .iter()
            .take(MAX_RECENTLY_USED)
            .map(|r| r.tool_id.as_str())
            .collect()
    }

    /// Recent files for display, most-recent-first, capped at 6 (§4.7).
    pub fn recent_files_display(&self) -> &[RecentFile] {
        let n = self.recent_files.len().min(6);
        &self.recent_files[..n]
    }

    /// Record a successful run (§6.2): the tool moves to the front of
    /// the recently-used list; no duplicates. The 14-day use count
    /// rises by one, or restarts at one when the previous use is older
    /// than the window (its earlier uses have aged out of the window).
    /// A failed or cancelled run records nothing — callers only call
    /// this on success.
    pub fn record_successful_run(&mut self, tool_id: &str) {
        let now = now_unix();
        if let Some(pos) = self.recently_used.iter().position(|r| r.tool_id == tool_id) {
            let mut entry = self.recently_used.remove(pos);
            entry.uses_14d = if now.saturating_sub(entry.last_used_unix) > USES_WINDOW_SECS {
                1
            } else {
                entry.uses_14d.saturating_add(1)
            };
            entry.last_used_unix = now;
            self.recently_used.insert(0, entry);
        } else {
            self.recently_used.insert(
                0,
                RecentTool {
                    tool_id: tool_id.to_string(),
                    last_used_unix: now,
                    uses_14d: 1,
                },
            );
        }
    }

    /// Record an output file from a successful run (§6.4). Most recent
    /// first; the list holds at most 8, older entries age out.
    pub fn record_output_file(&mut self, path: &Path, tool_id: &str, size: u64) {
        self.recent_files.insert(
            0,
            RecentFile {
                path: path.to_string_lossy().to_string(),
                tool_id: tool_id.to_string(),
                produced_unix: now_unix(),
                size,
            },
        );
        self.recent_files.truncate(MAX_RECENT_FILES);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp_path(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!(
            "pdf-all-in-one-247-storage-test-{}-{}-{}",
            tag,
            std::process::id(),
            nanos
        ))
    }

    #[test]
    fn save_load_round_trip() {
        let dir = unique_temp_path("roundtrip");
        let path = dir.join("usage.json");
        let mut usage = Usage::default();
        usage.toggle_favourite("T-ORG-01");
        usage.toggle_favourite("T-CMP-01");
        usage.record_successful_run("T-ORG-01");
        usage.record_successful_run("T-ORG-01");
        usage.record_output_file(Path::new("/tmp/a-merged.pdf"), "T-ORG-01", 1234);
        save_to(&usage, &path);

        let loaded = load_from(&path);
        assert_eq!(loaded.favourites, vec!["T-CMP-01", "T-ORG-01"]);
        assert_eq!(loaded.recently_used.len(), 1);
        assert_eq!(loaded.recently_used[0].tool_id, "T-ORG-01");
        assert_eq!(loaded.recently_used[0].uses_14d, 2);
        assert_eq!(loaded.recent_files.len(), 1);
        assert_eq!(loaded.recent_files[0].path, "/tmp/a-merged.pdf");
        assert_eq!(loaded.recent_files[0].size, 1234);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn corrupt_file_loads_empty() {
        let dir = unique_temp_path("corrupt");
        let path = dir.join("usage.json");
        fs::create_dir_all(&dir).unwrap();
        fs::write(&path, "{ this is not json").unwrap();
        let loaded = load_from(&path);
        assert!(loaded.favourites.is_empty());
        assert!(loaded.recently_used.is_empty());
        assert!(loaded.recent_files.is_empty());
        // A missing file is empty too, never an error.
        let missing = load_from(&dir.join("nope.json"));
        assert!(missing.favourites.is_empty());
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn record_moves_to_front_without_duplicates() {
        let mut usage = Usage::default();
        usage.record_successful_run("T-ORG-01");
        usage.record_successful_run("T-CMP-01");
        usage.record_successful_run("T-ORG-01");
        assert_eq!(usage.recently_used_ids(), vec!["T-ORG-01", "T-CMP-01"]);
        assert_eq!(usage.recently_used.len(), 2);
    }

    #[test]
    fn recent_files_cap_eight() {
        let mut usage = Usage::default();
        for i in 0..10 {
            usage.record_output_file(
                Path::new(&format!("/tmp/out-{}.pdf", i)),
                "T-ORG-01",
                i as u64,
            );
        }
        assert_eq!(usage.recent_files.len(), MAX_RECENT_FILES);
        assert_eq!(usage.recent_files[0].path, "/tmp/out-9.pdf");
        assert_eq!(usage.recent_files_display().len(), 6);
    }

    #[test]
    fn toggle_favourite_round_trip() {
        let mut usage = Usage::default();
        assert!(usage.toggle_favourite("T-ORG-01"));
        assert!(usage.is_favourite("T-ORG-01"));
        assert!(!usage.toggle_favourite("T-ORG-01"));
        assert!(!usage.is_favourite("T-ORG-01"));
        assert!(usage.favourites.is_empty());
    }

    #[test]
    fn settings_save_load_round_trip() {
        let dir = unique_temp_path("settings");
        let path = dir.join("settings.json");
        let mut settings = Settings::default();
        settings.language = Some("de".to_string());
        settings.default_output_dir = Some(PathBuf::from("/tmp/out"));
        settings.update_channel = "beta".to_string();
        settings.theme = "light".to_string();
        settings.onboarding_seen = true;
        save_settings_to(&settings, &path);

        let loaded = load_settings_from(&path);
        assert_eq!(loaded.language.as_deref(), Some("de"));
        assert_eq!(
            loaded.default_output_dir,
            Some(PathBuf::from("/tmp/out"))
        );
        assert_eq!(loaded.update_channel, "beta");
        assert_eq!(loaded.theme, "light");
        assert!(loaded.onboarding_seen);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn settings_theme_defaults_to_dark_and_old_files_still_load() {
        // M16: a settings.json written before the theme existed has
        // no `theme` field — it loads as Dark, and an unknown stored
        // theme value is read as Dark by `Theme::from_name` (the
        // app layer decides that; storage keeps the raw string).
        let dir = unique_temp_path("settings-theme");
        let path = dir.join("settings.json");
        fs::create_dir_all(&dir).unwrap();
        fs::write(&path, r#"{"update_channel":"stable"}"#).unwrap();
        assert_eq!(load_settings_from(&path).theme, "dark");
        fs::write(&path, r#"{"theme":"sepia"}"#).unwrap();
        assert_eq!(load_settings_from(&path).theme, "sepia");
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn settings_missing_or_corrupt_loads_default() {
        let dir = unique_temp_path("settings-bad");
        let path = dir.join("settings.json");
        assert_eq!(load_settings_from(&path).update_channel, "stable");
        fs::create_dir_all(&dir).unwrap();
        fs::write(&path, "{ not json").unwrap();
        let loaded = load_settings_from(&path);
        assert_eq!(loaded.language, None);
        assert_eq!(loaded.default_output_dir, None);
        assert_eq!(loaded.update_channel, "stable");
        assert!(!loaded.onboarding_seen);
        fs::remove_dir_all(&dir).ok();
    }
}
