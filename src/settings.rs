// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub look: String,
    /// The person has read that looking for scanners asks the local network.
    pub may_look: bool,
    pub scanner: String,
    /// Scanners added by address.
    pub addresses: Vec<String>,
    pub dpi: u32,
    pub color: String,
    pub paper: String,
    pub feed: String,
    pub folder: Option<PathBuf>,
    pub format: String,
    /// Tesseract's code for the language on the paper.
    pub language: String,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            look: "modern".into(),
            may_look: false,
            scanner: String::new(),
            addresses: vec![],
            dpi: 300,
            color: "color".into(),
            paper: if metric() { "a4" } else { "letter" }.into(),
            feed: "glass".into(),
            folder: None,
            format: "pdf".into(),
            language: "eng".into(),
        }
    }
}

/// The locale that decides dates and paper, like "en_US".
pub fn locale(what: &str) -> String {
    ["LC_ALL", what, "LANG"].iter().filter_map(|v| std::env::var(v).ok()).find(|v| !v.is_empty()).unwrap_or_default()
}

fn metric() -> bool {
    let l = locale("LC_PAPER");
    !(l.is_empty() || l.starts_with('C') || l.starts_with("POSIX") || ["_US", "_CA", "_MX", "_PH"].iter().any(|c| l.contains(c)))
}

fn base(var: &str, home: &str) -> PathBuf {
    let set = std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute());
    set.unwrap_or_else(|| home_dir().join(home)).join("phosphor-scan")
}

pub fn home_dir() -> PathBuf {
    std::env::var_os("HOME").filter(|h| !h.is_empty()).unwrap_or_else(|| "/".into()).into()
}

/// Pages that aren't saved yet live here, so a crash doesn't lose them.
pub fn pages_dir() -> PathBuf {
    base("XDG_STATE_HOME", ".local/state").join("pages")
}

fn file() -> PathBuf {
    base("XDG_CONFIG_HOME", ".config").join("settings.json")
}

impl Settings {
    pub fn load() -> Settings {
        std::fs::read_to_string(file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }
    pub fn save(&self) {
        let f = file();
        let _ = std::fs::create_dir_all(f.parent().unwrap());
        let _ = write(&f, &serde_json::to_string_pretty(self).unwrap_or_default());
    }
}

/// Whole or not at all, and only for you.
pub fn write(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut t = path.as_os_str().to_owned();
    t.push(format!(".{}.new", std::process::id()));
    let mut f = std::fs::OpenOptions::new().create(true).truncate(true).write(true).mode(0o600).open(&t)?;
    f.write_all(text.as_bytes())?;
    f.sync_all()?;
    std::fs::rename(&t, path)
}
