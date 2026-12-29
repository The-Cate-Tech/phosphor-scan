// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! `phosphor-scan` opens the window; with a command it works in the terminal.

mod gui;

use phosphor_scan::naming::{month_first, suggest, Day};
use phosphor_scan::pages::{import, sweep_terminals, Desk};
use phosphor_scan::run::Stop;
use phosphor_scan::sane::{self, Color, Feed, Job, News};
use phosphor_scan::service::{self, Switch};
use phosphor_scan::settings::{pages_dir, Settings};
use phosphor_scan::{ocr, printers, save, selftest, BYLINE, HOME_PAGE, VERSION};
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const HELP: &str = "\
Usage: phosphor-scan [FILE...]         open the window, with pictures if you name any
       phosphor-scan devices           list scanners
       phosphor-scan scan [options]    scan and save
       phosphor-scan ocr FILE...       pictures to one searchable PDF
       phosphor-scan printers [--find] printers on this PC, and new ones
       phosphor-scan printing [on|off] is the print service on? Switch it
       phosphor-scan --selftest | --version | --help

Options for scan and ocr:
  -d, --device ID       which scanner (default: the first one found)
      --address HOST    a driverless scanner at this address
      --feeder          take every page from the paper feeder
      --both-sides      the feeder, both sides of every page
      --dpi N           default 300
      --color MODE      color, gray or black
      --paper NAME      letter, legal, a4, a5, photo, card or whole
  -f, --format NAME     pdf, pdf-pictures, jpg or png
  -l, --language CODE   language on the paper, like eng or spa
  -n, --name NAME       default: made from the date and heading on the page
  -o, --folder FOLDER   default: here

Looking for devices asks USB and your local network. Nothing goes to the internet.
Files are never replaced: a second one gets \u{201c}(2)\u{201d}.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    let rest = args.get(1..).unwrap_or_default();
    let r = match args.first().map(String::as_str) {
        Some("--version" | "-V") => {
            println!("Phosphor Scan {VERSION}\n{BYLINE}\n{HOME_PAGE}\nGPL-3.0-or-later");
            Ok(())
        }
        Some("--help" | "-h" | "help") => {
            println!("{HELP}");
            Ok(())
        }
        Some("--selftest") => return if selftest::run() { ExitCode::SUCCESS } else { ExitCode::FAILURE },
        Some("devices") => devices(),
        Some("scan") => {
            options(rest).and_then(|(o, f)| if f.is_empty() { scan(&o) } else { Err(format!("I don't know what to do with {}", f[0].display())) })
        }
        Some("ocr") => {
            options(rest).and_then(|(o, f)| if f.is_empty() { Err("Which pictures? phosphor-scan ocr FILE...".into()) } else { read(&o, &f) })
        }
        Some("printers") => show_printers(rest.first().map(String::as_str) == Some("--find")),
        Some("printing") => printing(rest.first().map(String::as_str)),
        Some(o) if o.starts_with('-') => Err(format!("I don't know {o}. See phosphor-scan --help")),
        _ => return gui::start(&args),
    };
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

struct Options {
    device: Option<String>,
    address: Option<String>,
    feed: Feed,
    dpi: u32,
    color: Color,
    paper: String,
    format: String,
    language: String,
    name: Option<String>,
    folder: PathBuf,
}

fn options(a: &[String]) -> Result<(Options, Vec<PathBuf>), String> {
    let s = Settings::default();
    let mut o = Options {
        device: None,
        address: None,
        feed: Feed::Glass,
        dpi: s.dpi,
        color: Color::Color,
        paper: s.paper,
        format: s.format,
        language: s.language,
        name: None,
        folder: ".".into(),
    };
    let mut files = vec![];
    let mut it = a.iter();
    while let Some(k) = it.next() {
        if !k.starts_with('-') {
            files.push(PathBuf::from(k));
            continue;
        }
        match k.as_str() {
            "--feeder" => {
                o.feed = Feed::Feeder;
                continue;
            }
            "--both-sides" => {
                o.feed = Feed::BothSides;
                continue;
            }
            _ => {}
        }
        let mut v = || it.next().cloned().ok_or(format!("{k} needs something after it"));
        match k.as_str() {
            "-d" | "--device" => o.device = Some(v()?),
            "--address" => o.address = Some(v()?),
            "--dpi" => o.dpi = v()?.parse().ok().filter(|d| (50..=4800).contains(d)).ok_or("--dpi needs a number, like 300")?,
            "--color" => {
                o.color = match v()?.as_str() {
                    "color" => Color::Color,
                    "gray" | "grey" => Color::Gray,
                    "black" => Color::Black,
                    x => return Err(format!("{x} isn't color, gray or black")),
                }
            }
            "--paper" => {
                o.paper = v()?;
                if !sane::PAPERS.iter().any(|p| p.0 == o.paper) {
                    return Err(format!("I don't know {} paper", o.paper));
                }
            }
            "-f" | "--format" => {
                o.format = v()?;
                if !save::FORMATS.iter().any(|f| f.0 == o.format) {
                    return Err(format!("{} isn't pdf, pdf-pictures, jpg or png", o.format));
                }
            }
            "-l" | "--language" => o.language = v()?,
            "-n" | "--name" => o.name = Some(v()?),
            "-o" | "--folder" => o.folder = v()?.into(),
            _ => return Err(format!("I don't know {k}. See phosphor-scan --help")),
        }
    }
    if o.language.is_empty() || !o.language.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '+') {
        return Err("A language is a code like eng, or eng+spa for two".into());
    }
    Ok((o, files))
}

fn devices() -> Result<(), String> {
    let all = sane::devices()?;
    if all.is_empty() {
        return Err(nothing_found());
    }
    for d in all {
        println!("{}{}\n    {}", d.name, if d.driverless { "  (driverless)" } else { "" }, d.id);
    }
    Ok(())
}

fn nothing_found() -> String {
    format!(
        "No scanner was found. Is it switched on, and on the same network?\n{}\nIf you know its address, add: --address 192.168.1.40",
        gui::FIREWALL.0.to_string() + "\n    " + gui::FIREWALL.1
    )
}

/// A desk of its own beside the window's, removed at the end whatever happens.
struct Bench(Desk);
impl Bench {
    fn new() -> Result<Bench, String> {
        sweep_terminals(&pages_dir());
        let d = pages_dir().with_file_name(format!("terminal-{}", std::process::id()));
        Desk::open(d).map(Bench)
    }
}
impl Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0.dir);
    }
}

fn scan(o: &Options) -> Result<(), String> {
    let device = match (&o.device, &o.address) {
        (Some(d), _) => d.clone(),
        (_, Some(a)) => sane::at_address(a)?.id,
        _ => {
            eprintln!("Looking for a scanner\u{2026}");
            let d = sane::devices()?.into_iter().next().ok_or_else(nothing_found)?;
            eprintln!("Using {}", d.name);
            d.id
        }
    };
    let can = sane::abilities(&device)?;
    let feed = can.feeds.iter().find(|f| f.0 == o.feed).cloned();
    if feed.is_none() && o.feed != Feed::Glass {
        return Err("This scanner doesn't have that kind of paper feeder.".into());
    }
    let color = can.colors.iter().find(|c| c.0 == o.color).map(|c| c.1.clone());
    if color.is_none() && !can.colors.is_empty() {
        return Err("This scanner can't scan in that color mode.".into());
    }
    let dpi = sane::nearest(&can.dpi, o.dpi);
    if let Some(d) = dpi.filter(|d| *d != o.dpi) {
        eprintln!("This scanner can't do {} dpi, so it's {d}.", o.dpi);
    }
    let j = Job { device, dpi, color, feed, size: gui::size(&o.paper, can.area) };
    let mut b = Bench::new()?;
    let dir = b.0.dir.clone();
    let mut trouble = None;
    let screen = std::io::stderr().is_terminal();
    let mut last = 0;
    let r = sane::scan(&j, &dir, &Stop::default(), |n| match n {
        News::Progress(p) => {
            let percent = (p * 100.0) as usize;
            if screen && percent != last {
                last = percent;
                eprint!("\rPage {}: {percent:3}%", b.0.pages.len() + 1);
                let _ = std::io::stderr().flush();
            }
        }
        News::Page(p) => {
            if let Err(e) = b.0.add_scan(&p, dpi) {
                trouble = Some(e);
            }
        }
    });
    if screen {
        eprintln!();
    }
    // A jam halfway: save what came, and still say so.
    let r = r.and(trouble.map_or(Ok(0), Err));
    if b.0.pages.is_empty() {
        return Err(r.err().unwrap_or("Nothing was scanned.".into()));
    }
    finish(&b.0, o)?;
    r.map(|_| ())
}

fn read(o: &Options, files: &[PathBuf]) -> Result<(), String> {
    let mut b = Bench::new()?;
    for f in files {
        let p = import(f, &b.0.dir)?;
        b.0.add_import(&p)?;
    }
    finish(&b.0, o)
}

fn finish(d: &Desk, o: &Options) -> Result<(), String> {
    let (pages, work) = ocr::read_desk(d);
    let reading = if o.format == "pdf" || o.name.is_none() {
        eprintln!("Reading the text\u{2026}");
        Some(ocr::read(&pages, &o.language, &work, &Stop::default(), |_| {})?)
    } else {
        None
    };
    let name = o.name.clone().unwrap_or_else(|| {
        let i = suggest(&reading.as_ref().map(|r| r.lines.clone()).unwrap_or_default(), Day::today(), month_first());
        eprintln!("{}", i.why());
        i.name
    });
    let folder: &Path = &o.folder;
    for f in save::save(&pages, reading.as_ref(), folder, &name, &o.format, &work)? {
        println!("{}", f.display());
    }
    Ok(())
}

fn printing(want: Option<&str>) -> Result<(), String> {
    let now = service::state()?;
    let w = match want {
        None => {
            println!("Print service: {}", now.describe());
            if now.search {
                println!("cups-browsed: on. {}", gui::SEARCH_ABOUT);
            }
            return Ok(());
        }
        Some("on") => Switch::On,
        Some("off") => Switch::Off,
        Some(x) => return Err(format!("{x} isn't on or off")),
    };
    if !now.installed {
        return Err(now.describe().into());
    }
    eprintln!("{}", service::command(w, now.search_installed));
    println!("Print service: {}", service::switch(w)?.describe());
    Ok(())
}

fn show_printers(find: bool) -> Result<(), String> {
    let have = printers::installed()?;
    if have.is_empty() {
        println!("No printers are set up on this PC.");
    }
    for p in &have {
        println!("{}{}  ({})", p.title, if p.default { "  [default]" } else { "" }, p.queue);
        match printers::health(p) {
            Ok(h) => {
                println!("    {}{}", h.state, h.trouble.iter().map(|t| format!(". {t}")).collect::<String>());
                h.ink.iter().for_each(|(n, l)| println!("    {n}: {l}%"));
            }
            Err(e) => println!("    {e}"),
        }
    }
    if find {
        println!("\nLooking for printers\u{2026}");
        let new = printers::find(&have)?;
        if new.is_empty() {
            println!("No new ones.\n{}\n    {}", gui::FIREWALL.0, gui::FIREWALL.1);
        }
        for f in new {
            match printers::plan(&f, &have) {
                Ok(p) => {
                    println!("{}\n    sudo {}", f.title, p.command());
                    p.notes.iter().for_each(|n| println!("    {n}"));
                }
                Err(e) => println!("{}\n    {e}", f.title),
            }
        }
    }
    Ok(())
}
