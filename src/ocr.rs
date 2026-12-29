// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Reading the text on the pages with Tesseract, a separate program that works offline.
//! One run gives both the searchable PDF and the lines that the name is made from.

use crate::pages::{render, write_jpg, write_png, Desk, Page};
use crate::run::{ask, program, run, Stop};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub page: usize,
    pub text: String,
    pub top: f64,
    pub height: f64,
    pub sure: f64,
    /// Height of the page it's on.
    pub of: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Reading {
    pub pdf: PathBuf,
    pub lines: Vec<Line>,
}

impl Reading {
    pub fn text(&self) -> String {
        self.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n")
    }
}

/// The languages that are installed, as Tesseract's codes.
pub fn languages() -> Vec<String> {
    let mut c = program("tesseract");
    c.arg("--list-langs");
    let Ok(d) = ask(c, 10) else { return vec![] };
    // Older versions print the list as if it were an error.
    let all = if d.out.lines().count() > 1 { d.out } else { d.err };
    all.lines().skip(1).map(str::trim).filter(|l| !l.is_empty() && !["osd", "equ"].contains(l)).map(str::to_string).collect()
}

const NAMES: [(&str, &str); 24] = [
    ("eng", "English"),
    ("spa", "Spanish"),
    ("fra", "French"),
    ("deu", "German"),
    ("ita", "Italian"),
    ("por", "Portuguese"),
    ("nld", "Dutch"),
    ("pol", "Polish"),
    ("lat", "Latin"),
    ("ell", "Greek"),
    ("rus", "Russian"),
    ("ukr", "Ukrainian"),
    ("ces", "Czech"),
    ("hun", "Hungarian"),
    ("ron", "Romanian"),
    ("swe", "Swedish"),
    ("nor", "Norwegian"),
    ("dan", "Danish"),
    ("fin", "Finnish"),
    ("tur", "Turkish"),
    ("ara", "Arabic"),
    ("heb", "Hebrew"),
    ("jpn", "Japanese"),
    ("chi_sim", "Chinese, simplified"),
];

pub fn language_name(code: &str) -> &str {
    NAMES.iter().find(|n| n.0 == code).map_or(code, |n| n.1)
}

/// Write a page the way it goes into a PDF: JPG, or one-bit PNG for black and white.
pub fn sheet(file: &Path, p: &Page, dir: &Path, n: usize) -> Result<PathBuf, String> {
    let i = render(file, p, false)?;
    let to = dir.join(format!("{n:04}.{}", if p.black { "png" } else { "jpg" }));
    if p.black { write_png(&i, p.dpi, true, &to) } else { write_jpg(&i, p.dpi, 88, &to) }
        .map_err(|e| format!("Page {} can't be prepared: {e}", n + 1))?;
    Ok(to)
}

/// Read every page. `step` hears how many are done. Everything lands in `dir`.
pub fn read(pages: &[(PathBuf, Page)], language: &str, dir: &Path, stop: &Stop, mut step: impl FnMut(usize)) -> Result<Reading, String> {
    if pages.is_empty() {
        return Err("There are no pages.".into());
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut list = String::new();
    for (n, (f, p)) in pages.iter().enumerate() {
        if stop.wanted() {
            return Err("Stopped.".into());
        }
        list.push_str(&sheet(f, p, dir, n)?.to_string_lossy());
        list.push('\n');
    }
    let index = dir.join("list.txt");
    std::fs::write(&index, list).map_err(|e| e.to_string())?;
    let out = dir.join("read");
    let mut c = program("tesseract");
    c.arg(&index).arg(&out).args(["-l", language, "pdf", "tsv"]);
    let d = run(c, Duration::from_secs(120 + 120 * pages.len() as u64), stop, |l| {
        if let Some(n) = l.strip_prefix("Page ").and_then(|r| r.split(' ').next()).and_then(|n| n.parse().ok()) {
            step(n);
        }
    })?;
    if d.stopped {
        return Err("Stopped.".into());
    }
    if d.timed_out {
        return Err("Reading the text took too long.".into());
    }
    if !d.ok() {
        return Err(if d.err.contains("Failed loading language") {
            format!("Tesseract doesn't have {} installed. In a terminal: sudo dnf install tesseract-langpack-{language}", language_name(language))
        } else {
            format!("Tesseract couldn't read the pages: {}", d.last_words())
        });
    }
    let pdf = out.with_extension("pdf");
    let whole = std::fs::read(&pdf).is_ok_and(|b| b.starts_with(b"%PDF") && b[b.len().saturating_sub(64)..].windows(5).any(|w| w == b"%%EOF"));
    if !whole {
        return Err("Tesseract's PDF isn't complete. Is the disk full?".into());
    }
    let tsv = std::fs::read_to_string(out.with_extension("tsv")).map_err(|e| e.to_string())?;
    Ok(Reading { pdf, lines: lines(&tsv) })
}

/// Read the desk's pages into a folder of their own.
pub fn read_desk(d: &Desk) -> (Vec<(PathBuf, Page)>, PathBuf) {
    (d.pages.iter().map(|p| (d.path(p), p.clone())).collect(), d.dir.join(format!("read-{}", d.version)))
}

fn lines(tsv: &str) -> Vec<Line> {
    let mut all: Vec<Line> = vec![];
    let (mut page_height, mut words) = (1.0, 0.0);
    for l in tsv.lines().skip(1) {
        let c: Vec<&str> = l.splitn(12, '\t').collect();
        if c.len() < 11 {
            continue;
        }
        let n = |i: usize| c[i].parse::<f64>().unwrap_or(0.0);
        match c[0] {
            "1" => page_height = n(9).max(1.0),
            "4" => {
                all.push(Line { page: n(1) as usize, text: String::new(), top: n(7), height: n(9), sure: 0.0, of: page_height });
                words = 0.0;
            }
            "5" => {
                let t = c.get(11).map_or("", |t| t.trim());
                if let Some(x) = all.last_mut().filter(|_| !t.is_empty()) {
                    if !x.text.is_empty() {
                        x.text.push(' ');
                    }
                    x.text.push_str(t);
                    x.sure = (x.sure * words + n(10)) / (words + 1.0);
                    words += 1.0;
                }
            }
            _ => {}
        }
    }
    all.retain(|l| !l.text.is_empty());
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puts_words_back_into_lines() {
        let t = "level\tpage_num\tblock_num\tpar_num\tline_num\tword_num\tleft\ttop\twidth\theight\tconf\ttext\n1\t1\t0\t0\t0\t0\t0\t0\t2550\t3300\t-1\t\n4\t1\t1\t1\t1\t0\t308\t316\t1195\t89\t-1\t\n5\t1\t1\t1\t1\t1\t308\t316\t301\t89\t96\tMaple\n5\t1\t1\t1\t1\t2\t652\t318\t316\t69\t94\tStreet\n4\t1\t1\t1\t2\t0\t1\t2\t3\t4\t-1\t\n5\t1\t1\t1\t2\t1\t1\t1\t1\t1\t95\t \n";
        let l = lines(t);
        assert_eq!(l, [Line { page: 1, text: "Maple Street".into(), top: 316.0, height: 89.0, sure: 95.0, of: 3300.0 }]);
    }
}
