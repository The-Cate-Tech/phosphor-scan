// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! The engine. The window and the terminal both use it, and nothing in it needs a desktop.

pub mod naming;
pub mod ocr;
pub mod pages;
pub mod pdf;
pub mod printers;
pub mod run;
pub mod sane;
pub mod save;
pub mod selftest;
pub mod service;
pub mod settings;

pub const APP_ID: &str = "io.github.the_cate_tech.PhosphorScan";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const BYLINE: &str = "By Dennis Godowsky, a.k.a. Cate-Tech";
pub const HOME_PAGE: &str = "https://github.com/The-Cate-Tech/phosphor-scan";
