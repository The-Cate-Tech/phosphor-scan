// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Scanners, through SANE's own `scanimage` program (D12). A driver that crashes takes
//! scanimage with it, not this app and the pages in it.

use crate::run::{ask, program, run, Stop};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    /// What SANE calls it.
    pub id: String,
    pub name: String,
    /// Speaks eSCL or WSD, so no maker's driver is involved.
    pub driverless: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Color {
    Color,
    Gray,
    Black,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Feed {
    Glass,
    Feeder,
    BothSides,
}

/// What one scanner can do. Keeps the driver's own words beside ours.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Can {
    pub dpi: Vec<u32>,
    pub colors: Vec<(Color, String)>,
    pub feeds: Vec<(Feed, String)>,
    /// Largest area in millimetres.
    pub area: Option<(f64, f64)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    pub device: String,
    pub dpi: Option<u32>,
    pub color: Option<String>,
    pub feed: Option<(Feed, String)>,
    pub size: Option<(f64, f64)>,
}

/// Our word for it, what people see, and millimetres.
pub type Paper = (&'static str, &'static str, Option<(f64, f64)>);

pub const PAPERS: [Paper; 7] = [
    ("whole", "Everything it can see", None),
    ("letter", "Letter", Some((215.9, 279.4))),
    ("legal", "Legal", Some((215.9, 355.6))),
    ("a4", "A4", Some((210.0, 297.0))),
    ("a5", "A5", Some((148.0, 210.0))),
    ("photo", "Photo, 4 \u{d7} 6 inches", Some((101.6, 152.4))),
    ("card", "Card", Some((90.0, 58.0))),
];

/// Every scanner on USB and on the local network. Takes a few seconds.
pub fn devices() -> Result<Vec<Device>, String> {
    let mut c = program("scanimage");
    c.args(["-f", "%d\t%v\t%m\t%t%n"]);
    let d = ask(c, 60)?;
    if d.timed_out {
        return Err("Looking for scanners took over a minute, so it was stopped. A scanner that hangs can do this: switch it off and on".into());
    }
    if !d.ok() && d.out.trim().is_empty() {
        return Err(plain(d.last_words()));
    }
    Ok(list(&d.out))
}

fn list(out: &str) -> Vec<Device> {
    let mut all: Vec<Device> = out
        .lines()
        .filter_map(|l| {
            let p: Vec<&str> = l.split('\t').collect();
            let [id, maker, model, _] = p[..] else { return None };
            // v4l offers webcams as scanners.
            if id.is_empty() || id.starts_with("v4l:") {
                return None;
            }
            let driverless = id.starts_with("airscan:") || id.starts_with("escl:");
            Some(Device { id: id.into(), name: name(maker, model), driverless })
        })
        .collect();
    // SANE has two eSCL drivers and both find the same scanner. airscan is the better one.
    let aired: Vec<String> = all.iter().filter(|d| d.id.starts_with("airscan:")).map(|d| key(&d.name)).collect();
    all.retain(|d| !(d.id.starts_with("escl:") && aired.iter().any(|a| a.contains(&key(&d.name)) || key(&d.name).contains(a.as_str()))));
    all.sort_by_key(|d| !d.driverless);
    all
}

fn key(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

fn name(maker: &str, model: &str) -> String {
    let (maker, model) = (maker.trim(), model.trim().replace('_', " "));
    if ["eSCL", "WSD", "Noname", ""].contains(&maker) || key(&model).starts_with(&key(maker)) {
        return if model.is_empty() { "Scanner".into() } else { model };
    }
    format!("{maker} {model}")
}

/// A scanner that doesn't announce itself, by its address on the network.
pub fn at_address(host: &str) -> Result<Device, String> {
    let host = host.trim().trim_start_matches("http://").trim_start_matches("https://").trim_end_matches('/');
    let fine = !host.is_empty() && host.len() < 200 && host.chars().all(|c| c.is_ascii_alphanumeric() || ".-:[]".contains(c));
    if !fine {
        return Err("That doesn't look like an address. It's usually four numbers, like 192.168.1.40".into());
    }
    let d = Device {
        id: format!("airscan:escl:Scanner at {}:http://{host}/eSCL", host.replace(':', " ")),
        name: format!("Scanner at {host}"),
        driverless: true,
    };
    abilities(&d.id).map_err(|_| format!("No driverless scanner answered at {host}"))?;
    Ok(d)
}

pub fn abilities(device: &str) -> Result<Can, String> {
    let mut c = program("scanimage");
    c.args(["-d", device, "-A"]);
    let d = ask(c, 40)?;
    if d.timed_out {
        return Err("The scanner didn't answer. Is it switched on and awake?".into());
    }
    if !d.ok() {
        return Err(plain(d.last_words()));
    }
    Ok(read(&d.out))
}

/// Read `scanimage -A`. Lines look like `    --mode Color|Gray [Color]`.
fn read(text: &str) -> Can {
    let mut can = Can::default();
    let mut area = (None, None);
    for l in text.lines().map(str::trim) {
        let Some((opt, rest)) = l.split_once(' ').filter(|_| l.starts_with('-')) else { continue };
        if rest.ends_with("[inactive]") {
            continue;
        }
        let values = rest.rfind(" [").map_or(rest, |i| &rest[..i]).trim();
        match opt {
            "--resolution" => can.dpi = resolutions(values),
            "--mode" => {
                for v in values.split('|') {
                    let k = v.to_lowercase();
                    let c = if k.contains("lineart") || k.contains("black") || k.contains("binary") || k.contains("mono") {
                        Color::Black
                    } else if k.contains("gray") || k.contains("grey") {
                        Color::Gray
                    } else if k.contains("color") || k.contains("colour") {
                        Color::Color
                    } else {
                        continue;
                    };
                    if !can.colors.iter().any(|x| x.0 == c) {
                        can.colors.push((c, v.into()));
                    }
                }
            }
            "--source" => {
                for v in values.split('|') {
                    let k = v.to_lowercase();
                    let f = if k.contains("duplex") || k.contains("both") {
                        Feed::BothSides
                    } else if k.contains("adf") || k.contains("feeder") {
                        // "ADF Back" alone is only good for unusual jobs.
                        if k.contains("back") {
                            continue;
                        }
                        Feed::Feeder
                    } else if k.contains("transparen") || k.contains("negative") || k.contains("tma") || k.contains("slide") {
                        continue;
                    } else {
                        Feed::Glass
                    };
                    if !can.feeds.iter().any(|x| x.0 == f) {
                        can.feeds.push((f, v.into()));
                    }
                }
            }
            "-x" => area.0 = largest(values),
            "-y" => area.1 = largest(values),
            _ => {}
        }
    }
    if let (Some(x), Some(y)) = area {
        can.area = Some((x, y));
    }
    can
}

fn number(s: &str) -> Option<f64> {
    let s = s.trim();
    let end = s.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(s.len());
    s[..end].trim_end_matches('.').parse().ok()
}

fn largest(v: &str) -> Option<f64> {
    v.split_once("..").and_then(|(_, hi)| number(hi)).filter(|n| *n > 1.0)
}

fn resolutions(v: &str) -> Vec<u32> {
    let v = v.trim_start_matches("auto||").trim_start_matches("auto|");
    let mut all: Vec<u32> = if let Some((lo, hi)) = v.split_once("..") {
        let (lo, hi) = (number(lo).unwrap_or(0.0), number(hi).unwrap_or(0.0));
        [75, 100, 150, 200, 300, 400, 600, 1200].into_iter().filter(|d| (lo..=hi).contains(&f64::from(*d))).collect()
    } else {
        v.split('|').filter_map(number).map(|n| n as u32).filter(|n| *n >= 50).collect()
    };
    all.sort_unstable();
    all.dedup();
    all
}

/// 300 is what text recognition likes best; otherwise the nearest there is.
pub fn nearest(all: &[u32], want: u32) -> Option<u32> {
    all.iter().copied().min_by_key(|d| (d.abs_diff(want), u32::MAX - d))
}

#[derive(Debug)]
pub enum News {
    /// 0 to 1, of the page being scanned.
    Progress(f64),
    Page(PathBuf),
}

/// Scan into `dir`. Pages are announced as they come, so a jam halfway keeps the others.
/// Gives back how many there were.
pub fn scan(job: &Job, dir: &Path, stop: &Stop, mut news: impl FnMut(News)) -> Result<usize, String> {
    let feeder = job.feed.as_ref().is_some_and(|f| f.0 != Feed::Glass);
    let mut c = program("scanimage");
    c.args(["-d", &job.device, "--format=png", "-p"]);
    // The source comes first: it can change what the other settings allow.
    if let Some((_, s)) = &job.feed {
        c.args(["--source", s]);
    }
    if let Some(m) = &job.color {
        c.args(["--mode", m]);
    }
    if let Some(r) = job.dpi {
        c.args(["--resolution", &r.to_string()]);
    }
    if let Some((x, y)) = job.size {
        c.args(["-l", "0", "-t", "0", "-x", &format!("{x:.1}"), "-y", &format!("{y:.1}")]);
    }
    let one = dir.join("page.png");
    if feeder {
        c.arg(format!("--batch={}", dir.join("page%04d.png").display())).arg("--batch-print");
    } else {
        c.arg("-o").arg(&one);
    }
    let mut n = 0;
    let limit = if feeder { 3600 } else { 600 };
    let d = run(c, Duration::from_secs(limit), stop, |l| {
        if let Some(p) = l.strip_prefix("Progress: ").and_then(number) {
            news(News::Progress((p / 100.0).clamp(0.0, 1.0)));
        } else if feeder && Path::new(l).parent() == Some(dir) && l.ends_with(".png") {
            n += 1;
            news(News::Page(l.into()));
        }
    })?;
    if d.stopped {
        return if n > 0 { Ok(n) } else { Err("Stopped.".into()) };
    }
    if d.timed_out {
        return Err("The scanner went quiet, so the scan was stopped.".into());
    }
    if !feeder && d.ok() {
        n = 1;
        news(News::Page(one));
    }
    // An empty feeder is how every batch ends. It's only a problem when nothing came.
    let trouble = d.err.lines().rev().map(str::trim).find(|l| l.starts_with("scanimage:") && !l.contains("out of documents"));
    match trouble {
        Some(t) if n > 0 => Err(format!("{} The {n} page{} before that are kept.", plain(t), if n == 1 { "" } else { "s" })),
        Some(t) => Err(plain(t)),
        None if n == 0 && feeder => Err("The paper feeder is empty. Put the pages in and scan again.".into()),
        None if n == 0 => Err(plain(d.last_words())),
        None => Ok(n),
    }
}

/// SANE's messages in plain English.
pub fn plain(t: &str) -> String {
    let k = t.to_lowercase();
    let has = |s: &str| k.contains(s);
    let s = if has("jammed") {
        "Paper is jammed in the feeder."
    } else if has("out of documents") {
        "The paper feeder is empty. Put the pages in and scan again."
    } else if has("cover is open") {
        "The scanner's cover is open."
    } else if has("device busy") {
        "The scanner is busy. Another program or person may be using it."
    } else if has("access to resource has been denied") {
        "This account isn't allowed to use the scanner. Unplug it and plug it in again; that's when permission is given."
    } else if has("error during device i/o") {
        "The connection to the scanner broke. Check the cable or Wi-Fi, and switch it off and on."
    } else if has("no scanners were identified") || has("no sane devices") {
        "No scanner was found."
    } else if has("open of device") {
        "The scanner can't be reached. Is it switched on and awake?"
    } else {
        return format!("The scanner reported: {}", t.trim().trim_start_matches("scanimage: "));
    };
    s.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_a_scanner_can_do() {
        let air = "All options specific to device `airscan:e0:X':\n  Standard:\n    --resolution 200|300dpi [300]\n        Sets the resolution.\n    --mode Color|Gray [Color]\n    --source Flatbed|ADF|ADF Duplex [Flatbed]\n  Geometry:\n    -l 0..215.9mm [0]\n    -x 0..215.9mm [215.9]\n    -y 0..297.011mm [297.011]\n";
        let c = read(air);
        assert_eq!(c.dpi, [200, 300]);
        assert_eq!(c.colors, [(Color::Color, "Color".into()), (Color::Gray, "Gray".into())]);
        assert_eq!(c.feeds.iter().map(|f| f.0).collect::<Vec<_>>(), [Feed::Glass, Feed::Feeder, Feed::BothSides]);
        assert_eq!(c.area, Some((215.9, 297.011)));
        // Real drivers: a bracket inside a value, a range, ranges with steps, options that are off.
        let odd = "    --mode Black & White|Gray[Error Diffusion]|True Gray|24bit Color|24bit Color[Fast] [24bit Color[Fast]]\n    --resolution 1..1200dpi (in steps of 1) [50]\n    --source FlatBed|Automatic Document Feeder(left aligned) [inactive]\n    -x 0..200mm (in steps of 1) [80]\n";
        let c = read(odd);
        assert_eq!(c.colors.iter().map(|c| c.1.as_str()).collect::<Vec<_>>(), ["Black & White", "Gray[Error Diffusion]", "24bit Color"]);
        assert_eq!(c.dpi, [75, 100, 150, 200, 300, 400, 600, 1200]);
        assert!(c.feeds.is_empty() && c.area.is_none());
        assert_eq!(resolutions("auto||75|150|300|600|1200dpi"), [75, 150, 300, 600, 1200]);
    }

    #[test]
    fn lists_each_scanner_once() {
        let l = list("escl:http://10.0.0.5:80\tHP\tOfficeJet Pro 9010\tflatbed scanner\nairscan:e0:HP OfficeJet Pro 9010 [AB12]\teSCL\tHP OfficeJet Pro 9010 [AB12]\tip=10.0.0.5\nv4l:/dev/video0\tNoname\tC920\tvirtual device\ngenesys:libusb:001:004\tCanon\tLiDE 210\tflatbed scanner\nnonsense\n");
        assert_eq!(
            l.iter().map(|d| (d.name.as_str(), d.driverless)).collect::<Vec<_>>(),
            [("HP OfficeJet Pro 9010 [AB12]", true), ("Canon LiDE 210", false)]
        );
    }

    #[test]
    fn picks_the_nearest_quality() {
        assert_eq!(nearest(&[75, 200, 400], 300), Some(400));
        assert_eq!(nearest(&[], 300), None);
    }

    #[test]
    fn addresses_are_checked() {
        for bad in ["", "a b", "10.0.0.1/../x", "$(id)", "-d"] {
            assert!(at_address(bad).is_err(), "{bad}");
        }
    }
}
