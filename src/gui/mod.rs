// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! The window.
mod theme;
use std::process::ExitCode;
pub const FIREWALL: (&str, &str) = (
    "On Rocky and RHEL the firewall can hide devices on your network. This lets them answer:",
    "sudo firewall-cmd --permanent --add-service=mdns && sudo firewall-cmd --reload",
);
/// The area to scan: the paper, or as much of it as this scanner can see.
pub fn size(paper: &str, area: Option<(f64, f64)>) -> Option<(f64, f64)> {
    let (mw, mh) = area?;
    let want = phosphor_scan::sane::PAPERS.iter().find(|p| p.0 == paper).and_then(|p| p.2);
    Some(want.map_or((mw, mh), |(w, h)| (w.min(mw), h.min(mh))))
}
pub fn start(_: &[String]) -> ExitCode { ExitCode::SUCCESS }
