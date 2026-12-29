// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! `phosphor-scan --selftest`: does it work on this PC? Uses SANE's pretend scanner and
//! a sample page, in a temporary folder. No network, no real scanner, no printer.

use crate::naming::{suggest, Day};
use crate::ocr;
use crate::pages::{import, Desk};
use crate::run::{program, Stop};
use crate::sane::{Feed, Job, News};
use crate::save::save;
use std::path::Path;

const SAMPLE: &[u8] = include_bytes!("../data/sample.png");

pub fn run() -> bool {
    let d = std::env::temp_dir().join(format!("phosphor-scan-selftest-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    if let Err(e) = std::fs::create_dir_all(&d) {
        println!("FAIL  {}: {e}", d.display());
        return false;
    }
    let mut ok = true;
    let mut say = |what: &str, r: Result<String, String>| match r {
        Ok(s) => println!("ok    {what}{}", if s.is_empty() { String::new() } else { format!(": {s}") }),
        Err(e) => {
            ok = false;
            println!("FAIL  {what}: {e}");
        }
    };
    say("Pretend scanner, one page and a full feeder", scanner(&d));
    say("Read a page, name it, save a searchable PDF", paper(&d));
    say("Printing tools", tools());
    let _ = std::fs::remove_dir_all(&d);
    println!("{}", if ok { "Everything works." } else { "Something doesn't work. See above." });
    ok
}

fn scanner(d: &Path) -> Result<String, String> {
    let conf = d.join("sane");
    std::fs::create_dir_all(&conf).map_err(|e| e.to_string())?;
    std::fs::write(conf.join("dll.conf"), "test\n").map_err(|e| e.to_string())?;
    // Only this process, before any thread is started: SANE sees just its own test driver.
    std::env::set_var("SANE_CONFIG_DIR", &conf);
    let r = (|| {
        let can = crate::sane::abilities("test:0")?;
        let feed = |f: Feed| can.feeds.iter().find(|x| x.0 == f).cloned().ok_or("no paper feeder in SANE's test driver");
        let mut n = vec![];
        for f in [Feed::Glass, Feed::Feeder] {
            let j = Job { device: "test:0".into(), dpi: Some(75), color: Some("Gray".into()), feed: Some(feed(f)?), size: None };
            let mut seen = 0;
            let count = crate::sane::scan(&j, d, &Stop::default(), |x| seen += usize::from(matches!(x, News::Page(_))))?;
            if seen != count {
                return Err(format!("{count} pages, but {seen} arrived"));
            }
            n.push(count);
        }
        if n == [1, 10] {
            Ok(String::new())
        } else {
            Err(format!("expected 1 and 10 pages, got {n:?}"))
        }
    })();
    std::env::remove_var("SANE_CONFIG_DIR");
    r
}

fn paper(d: &Path) -> Result<String, String> {
    let sample = d.join("sample.png");
    std::fs::write(&sample, SAMPLE).map_err(|e| e.to_string())?;
    let mut desk = Desk::open(d.join("pages"))?;
    for _ in 0..2 {
        desk.add_import(&import(&sample, &desk.dir)?)?;
    }
    let (pages, work) = ocr::read_desk(&desk);
    let r = ocr::read(&pages, "eng", &work, &Stop::default(), |_| {})?;
    let idea = suggest(&r.lines, Day::new(2026, 12, 29).unwrap(), true);
    if idea.name != "Receipt 2026-12-19 Maple Street Hardware" {
        return Err(format!("the name came out as \u{201c}{}\u{201d}", idea.name));
    }
    let out = save(&pages, Some(&r), &d.join("out"), &idea.name, "pdf", &work)?;
    let again = save(&pages, Some(&r), &d.join("out"), &idea.name, "pdf", &work)?;
    if out == again || !again[0].to_string_lossy().contains("(2)") {
        return Err("a second save must not replace the first".into());
    }
    Ok(idea.name)
}

fn tools() -> Result<String, String> {
    for t in ["ippfind", "ipptool", "lpstat", "lp", "avahi-resolve"] {
        let mut c = program(t);
        c.arg("--help").stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        c.spawn().and_then(|mut c| c.wait()).map_err(|_| format!("{t} isn't installed"))?;
    }
    Ok(String::new())
}
