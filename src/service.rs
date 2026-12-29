// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! The print service (CUPS): is it on, and switching it. Off means off after a restart
//! too, and nothing that listens for it is left behind.

use crate::printers::helper;
use crate::run::{ask, program};
use std::collections::BTreeMap;

/// One permission each. The helper runs these and nothing else, and the window shows them.
pub const ON: &[&str] = &["enable", "--now", "cups.service", "cups.socket", "cups.path", "avahi-daemon.service", "avahi-daemon.socket"];
pub const OFF: &[&str] = &["disable", "--now", "cups.service", "cups.socket", "cups.path"];
pub const SEARCH_OFF: &[&str] = &["disable", "--now", SEARCH];
/// Looks for printers that other computers share. Starting it also starts CUPS.
pub const SEARCH: &str = "cups-browsed.service";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    On,
    Off,
    SearchOff,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Service {
    pub installed: bool,
    pub on: bool,
    /// Starts with the PC.
    pub boot: bool,
    /// cups-browsed is there, and running or set to start.
    pub search: bool,
    pub search_installed: bool,
}

impl Service {
    pub fn describe(&self) -> &'static str {
        match (self.installed, self.on, self.boot) {
            (false, ..) => "Not installed. In a terminal: sudo dnf install cups",
            (_, true, true) => "On, also after a restart",
            (_, true, false) => "On until the next restart",
            (_, false, true) => "Off now, but it starts with the PC",
            (_, false, false) => "Off. Nothing can print from this PC. Scanning still works",
        }
    }
}

pub fn state() -> Result<Service, String> {
    let mut c = program("systemctl");
    c.args(["show", "-p", "Id,LoadState,ActiveState,UnitFileState", "cups.service", "cups.socket", "cups.path", SEARCH]);
    let d = ask(c, 10)?;
    if !d.ok() {
        return Err(format!("The system didn't say whether printing is on: {}", d.last_words()));
    }
    Ok(read(&d.out))
}

fn read(t: &str) -> Service {
    let mut s = Service::default();
    let mut search_boot = false;
    let mut unit = BTreeMap::new();
    // One group per unit; the empty lines between them are dropped on the way here, so
    // a key that comes again starts the next one.
    let mut take = |u: &mut BTreeMap<String, String>| {
        let is = |k: &str, v: &[&str]| u.get(k).is_some_and(|x| v.contains(&x.as_str()));
        let there = is("LoadState", &["loaded", "masked"]);
        let on = is("ActiveState", &["active", "activating", "reloading"]);
        let boot = is("UnitFileState", &["enabled", "enabled-runtime"]);
        if is("Id", &[SEARCH]) {
            s.search_installed = there;
            s.search = there && (on || boot);
            search_boot = there && boot;
        } else if there {
            s.installed |= is("Id", &["cups.service"]);
            // cups.path only watches a folder; it doesn't make printing possible.
            s.on |= on && !is("Id", &["cups.path"]);
            s.boot |= boot;
        }
        u.clear();
    };
    for (k, v) in t.lines().filter_map(|l| l.split_once('=')) {
        if unit.contains_key(k) {
            take(&mut unit);
        }
        unit.insert(k.to_string(), v.to_string());
    }
    take(&mut unit);
    // At a restart the search starts printing too, even when printing itself is disabled.
    s.boot |= search_boot && s.installed;
    s
}

/// Exactly what the helper runs for this.
pub fn steps(w: Switch, search_installed: bool) -> Vec<&'static [&'static str]> {
    match w {
        Switch::On => vec![ON],
        Switch::Off if search_installed => vec![SEARCH_OFF, OFF],
        Switch::Off => vec![OFF],
        Switch::SearchOff => vec![SEARCH_OFF],
    }
}

pub fn command(w: Switch, search_installed: bool) -> String {
    steps(w, search_installed).iter().map(|s| format!("sudo systemctl {}", s.join(" "))).collect::<Vec<_>>().join("\n")
}

/// Ask for a password, do it, and look whether it really happened.
pub fn switch(w: Switch) -> Result<Service, String> {
    helper(&[match w {
        Switch::On => "printing-on",
        Switch::Off => "printing-off",
        Switch::SearchOff => "search-off",
    }])?;
    let s = state()?;
    let done = match w {
        Switch::On => s.on && s.boot,
        Switch::Off => !s.on && !s.boot,
        Switch::SearchOff => !s.search,
    };
    if done {
        Ok(s)
    } else {
        Err(format!("The command ran, but the print service is now: {}.", s.describe().to_lowercase()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(id: &str, load: &str, active: &str, file: &str) -> String {
        format!("Id={id}\nLoadState={load}\nActiveState={active}\nUnitFileState={file}\n")
    }

    #[test]
    fn knows_the_four_states() {
        let s = |a: &str, f: &str| read(&["cups.service", "cups.socket", "cups.path"].map(|u| unit(u, "loaded", a, f)).concat());
        for (a, f, on, boot) in [
            ("active", "enabled", true, true),
            ("active", "disabled", true, false),
            ("inactive", "enabled", false, true),
            ("inactive", "disabled", false, false),
        ] {
            let s = s(a, f);
            assert_eq!((s.installed, s.on, s.boot, s.search), (true, on, boot, false));
        }
        assert!(!read(&unit("cups.service", "not-found", "inactive", "")).installed);
    }

    #[test]
    fn a_waiting_socket_counts_as_on() {
        let t = unit("cups.service", "loaded", "inactive", "disabled") + &unit("cups.socket", "loaded", "active", "disabled");
        assert!(read(&t).on);
    }

    #[test]
    fn the_search_brings_printing_back() {
        let off = unit("cups.service", "loaded", "inactive", "disabled");
        let s = read(&(off.clone() + &unit(SEARCH, "loaded", "inactive", "enabled")));
        assert!(s.search && s.boot && !s.on);
        let s = read(&(unit("cups.service", "loaded", "active", "disabled") + &unit(SEARCH, "loaded", "active", "disabled")));
        assert!(s.search && s.on && !s.boot);
        let s = read(&(off + &unit(SEARCH, "loaded", "inactive", "disabled")));
        assert!(s.search_installed && !s.search && !s.boot);
        assert_eq!(steps(Switch::Off, true), [SEARCH_OFF, OFF]);
        assert_eq!(command(Switch::SearchOff, true), "sudo systemctl disable --now cups-browsed.service");
    }
}
