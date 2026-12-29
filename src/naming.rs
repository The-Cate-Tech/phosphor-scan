// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! A name for the scan, from rules alone: what kind of paper, the date on it, and the
//! first strong heading. It's a suggestion; the person sees where it came from.

use crate::ocr::Line;
use regex::Regex;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Day {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

impl std::fmt::Display for Day {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

impl Day {
    pub fn new(year: i32, month: u32, day: u32) -> Option<Day> {
        let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
        let days = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
        let last = *days.get(month.checked_sub(1)? as usize)?;
        (1..=last).contains(&day).then_some(Day { year, month, day })
    }

    /// Today, by the clock on the wall.
    pub fn today() -> Day {
        unsafe {
            let t = libc::time(std::ptr::null_mut());
            let mut m: libc::tm = std::mem::zeroed();
            libc::localtime_r(&t, &mut m);
            Day { year: m.tm_year + 1900, month: m.tm_mon as u32 + 1, day: m.tm_mday as u32 }
        }
    }

    fn rough(self) -> i64 {
        i64::from(self.year) * 372 + i64::from(self.month) * 31 + i64::from(self.day)
    }
}

/// 12/19 or 19/12? Goes by the desktop's region.
pub fn month_first() -> bool {
    let l = crate::settings::locale("LC_TIME");
    l.is_empty() || l.starts_with('C') || l.starts_with("POSIX") || l.contains("_US") || l.contains("_PH")
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Idea {
    pub name: String,
    pub kind: Option<&'static str>,
    /// The date and how it was written on the paper. None: today was used.
    pub date: Option<(Day, String)>,
    pub heading: Option<String>,
}

impl Default for Day {
    fn default() -> Day {
        Day { year: 1970, month: 1, day: 1 }
    }
}

impl Idea {
    /// Where the name came from, in a sentence.
    pub fn why(&self) -> String {
        let date = match &self.date {
            Some((_, seen)) => format!("The date is \u{201c}{seen}\u{201d} on the page"),
            None => "There's no clear date on the page, so it's today's".into(),
        };
        match &self.heading {
            Some(_) => format!("{date}. The title is the page's main heading."),
            None => format!("{date}. There's no clear heading."),
        }
    }
}

pub fn suggest(lines: &[Line], today: Day, month_first: bool) -> Idea {
    let first = lines.iter().map(|l| l.page).min().unwrap_or(1);
    let page: Vec<&Line> = lines.iter().filter(|l| l.page == first).collect();
    let kind = kind(&page);
    let date = date(&page, today, month_first);
    let heading = heading(&page);
    let day = date.as_ref().map_or(today, |d| d.0);
    let mut parts: Vec<String> = vec![];
    // "Invoice 2026-01-02 Invoice" says it twice.
    if let Some(k) = kind.filter(|k| !heading.as_ref().is_some_and(|h| h.split(' ').any(|w| w.eq_ignore_ascii_case(k)))) {
        parts.push(k.into());
    }
    parts.push(day.to_string());
    parts.push(heading.clone().unwrap_or_else(|| if kind.is_some() { String::new() } else { "Scan".into() }));
    Idea { name: tidy(&parts.join(" ")), kind, date, heading }
}

fn kind(page: &[&Line]) -> Option<&'static str> {
    let text = page.iter().map(|l| l.text.to_lowercase()).collect::<Vec<_>>().join("\n");
    let points = |words: &[&str]| words.iter().filter(|w| text.contains(**w)).count();
    let kinds: [(&str, usize, usize); 5] = [
        ("Invoice", points(&["invoice", "bill to", "amount due", "payment terms", "remit"]), 2),
        ("Receipt", points(&["receipt", "subtotal", "sub total", "change due", "cashier", "thank you for", "sales tax", "total"]), 2),
        ("Statement", points(&["statement", "account number", "opening balance", "closing balance", "previous balance", "new balance"]), 2),
        ("Contract", points(&["agreement", "hereby", "the parties", "terms and conditions", "signature"]), 3),
        ("Letter", points(&["dear ", "sincerely", "regards", "yours truly", "yours faithfully", "with thanks"]), 2),
    ];
    // The first of equals wins: an invoice also has a subtotal.
    let best = kinds.iter().filter(|k| k.1 >= k.2).map(|k| k.1).max()?;
    kinds.iter().find(|k| k.1 == best && k.1 >= k.2).map(|k| k.0)
}

const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
const M: &str =
    r"(jan(?:uary)?|feb(?:ruary)?|mar(?:ch)?|apr(?:il)?|may|june?|july?|aug(?:ust)?|sept?(?:ember)?|oct(?:ober)?|nov(?:ember)?|dec(?:ember)?)";
static ISO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b((?:19|20)\d\d)[-/.](\d{1,2})[-/.](\d{1,2})\b").unwrap());
static NUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(\d{1,2})([-/.])(\d{1,2})([-/.])((?:19|20)?\d\d)\b").unwrap());
static MDY: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"(?i)\b{M}\.?\s+(\d{{1,2}})(?:st|nd|rd|th)?,?\s+((?:19|20)\d\d)\b")).unwrap());
static DMY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"(?i)\b(\d{{1,2}})(?:st|nd|rd|th)?[\s-]+(?:of\s+)?{M}\.?,?[\s-]+((?:19|20)\d\d)\b")).unwrap());

fn month(s: &str) -> u32 {
    let k = s.to_lowercase();
    MONTHS.iter().position(|m| k.starts_with(m)).map_or(0, |i| i as u32 + 1)
}

/// Every date in a line, with how it was written.
fn dates(t: &str, today: Day, month_first: bool) -> Vec<(usize, Day, String)> {
    let n = |c: &regex::Captures, i: usize| c.get(i).and_then(|m| m.as_str().parse::<i64>().ok()).unwrap_or(0);
    let mut all = vec![];
    let mut add = |c: &regex::Captures, d: Option<Day>| {
        let m = c.get(0).unwrap();
        if let Some(d) = d {
            all.push((m.start(), d, m.as_str().to_string()));
        }
    };
    for c in ISO.captures_iter(t) {
        add(&c, Day::new(n(&c, 1) as i32, n(&c, 2) as u32, n(&c, 3) as u32));
    }
    for c in NUM.captures_iter(t).filter(|c| c[2] == c[4]) {
        let (a, b, mut y) = (n(&c, 1) as u32, n(&c, 3) as u32, n(&c, 5) as i32);
        if y < 100 {
            y += if y > today.year % 100 + 1 { 1900 } else { 2000 };
        }
        // A number over 12 can only be the day.
        let (m, d) = if a > 12 || (b <= 12 && !month_first) { (b, a) } else { (a, b) };
        add(&c, Day::new(y, m, d));
    }
    for c in MDY.captures_iter(t) {
        add(&c, Day::new(n(&c, 3) as i32, month(&c[1]), n(&c, 2) as u32));
    }
    for c in DMY.captures_iter(t) {
        add(&c, Day::new(n(&c, 3) as i32, month(&c[2]), n(&c, 1) as u32));
    }
    all.sort_by_key(|x| x.0);
    all
}

fn date(page: &[&Line], today: Day, month_first: bool) -> Option<(Day, String)> {
    let not_this = ["due", "birth", "dob", "expir", "valid until", "valid thru", "renew"];
    let mut best: Option<(i32, Day, String)> = None;
    for l in page {
        let k = l.text.to_lowercase();
        for (_, d, seen) in dates(&l.text, today, month_first) {
            if d.year < 1950 || d.rough() > today.rough() + 1 {
                continue; // a misread, or a date to come: not when this was written
            }
            let score = if not_this.iter().any(|w| k.contains(w)) { 0 } else { 2 + i32::from(k.contains("date")) };
            if best.as_ref().is_none_or(|b| score > b.0) {
                best = Some((score, d, seen));
            }
        }
    }
    best.filter(|b| b.0 > 0).map(|b| (b.1, b.2))
}

fn heading(page: &[&Line]) -> Option<String> {
    let good = |l: &&&Line| {
        let letters = l.text.chars().filter(|c| c.is_alphabetic()).count();
        let all = l.text.chars().filter(|c| !c.is_whitespace()).count();
        l.sure >= 60.0 && letters >= 3 && letters * 10 >= all * 6 && l.top < l.of * 0.5 && l.height < l.of * 0.2 && l.text.chars().count() <= 90
    };
    let tallest = page.iter().filter(good).map(|l| l.height).fold(0.0, f64::max);
    let l = page.iter().filter(good).find(|l| l.height >= tallest * 0.8)?;
    // Cut at a whole word.
    let mut t = String::new();
    for w in l.text.split_whitespace() {
        if t.chars().count() + w.chars().count() > 48 {
            break;
        }
        if !t.is_empty() {
            t.push(' ');
        }
        t.push_str(w);
    }
    let t = t.trim_matches(|c: char| !c.is_alphanumeric() && !")!?".contains(c)).to_string();
    // ALL CAPITALS shouts in a file name.
    let t = if t.chars().any(char::is_lowercase) { t } else { t.split(' ').map(title).collect::<Vec<_>>().join(" ") };
    (t.chars().filter(|c| c.is_alphabetic()).count() >= 3).then_some(t)
}

fn title(w: &str) -> String {
    let mut c = w.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c.flat_map(char::to_lowercase)).collect())
}

/// Something every file system takes, also a USB stick or a share that Windows reads.
pub fn tidy(s: &str) -> String {
    let t: String = s.chars().map(|c| if c.is_control() || r#"/\:*?"<>|"#.contains(c) { ' ' } else { c }).collect();
    let mut out = String::new();
    for w in t.split_whitespace() {
        // Names may be at most 255 bytes; leave room for " (12).pdf".
        if out.len() + w.len() > 200 {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(w);
    }
    let out = out.trim_start_matches(['.', '-', ' ']).trim_end_matches(['.', ' ']).to_string();
    if out.is_empty() {
        "Scan".into()
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const NOW: Day = Day { year: 2026, month: 12, day: 29 };

    fn page(l: &[(&str, f64)]) -> Vec<Line> {
        l.iter()
            .enumerate()
            .map(|(i, (t, h))| Line { page: 1, text: (*t).into(), top: 100.0 + i as f64 * 80.0, height: *h, sure: 95.0, of: 3300.0 })
            .collect()
    }

    #[test]
    fn names_a_receipt() {
        let i = suggest(
            &page(&[("Receipt 004417", 40.0), ("MAPLE STREET HARDWARE", 89.0), ("12/19/2026 10:42 AM", 39.0), ("Subtotal $20.47", 39.0)]),
            NOW,
            true,
        );
        assert_eq!(i.name, "Receipt 2026-12-19 Maple Street Hardware");
        assert!(i.why().contains("12/19/2026"));
    }

    #[test]
    fn reads_dates_in_many_shapes() {
        for (t, want) in [
            ("2026-03-04", "2026-03-04"),
            ("3/4/26", "2026-03-04"),
            ("19.12.2025", "2025-12-19"),
            ("December 5, 2026", "2026-12-05"),
            ("Sept. 9th 2025", "2025-09-09"),
            ("the 3rd of May 2024", "2024-05-03"),
            ("04-Jul-2023", "2023-07-04"),
            ("1/2/99", "1999-01-02"),
        ] {
            let d = dates(t, NOW, true);
            assert_eq!(d.first().map(|d| d.1.to_string()).as_deref(), Some(want), "{t}");
        }
        assert_eq!(dates("3/4/2026", NOW, false)[0].1.to_string(), "2026-04-03");
        for t in ["13/13/2026", "2/30/2026", "919-555-0100", "1.2.3", "12/19-2026", "10:42"] {
            assert!(dates(t, NOW, true).is_empty(), "{t}");
        }
    }

    #[test]
    fn a_due_date_is_not_when_it_was_written() {
        let i = suggest(
            &page(&[("Invoice", 80.0), ("Payment due 12/01/2026", 39.0), ("Date: 11/01/2026", 39.0), ("Bill to: A. Example", 39.0)]),
            NOW,
            true,
        );
        assert_eq!(i.name, "2026-11-01 Invoice");
        let i = suggest(&page(&[("Offer", 80.0), ("Valid until 12/01/2026", 39.0), ("Party on 01/15/2027", 39.0)]), NOW, true);
        assert_eq!((i.name.as_str(), i.date.is_none()), ("2026-12-29 Offer", true));
    }

    #[test]
    fn says_the_kind_once() {
        let end = [("Dear neighbors,", 39.0), ("Sincerely, A.", 39.0)];
        let named = |h: &'static str| suggest(&page(&[&[(h, 80.0)][..], &end].concat()), NOW, true).name;
        assert_eq!(named("Garden Newsletter"), "Letter 2026-12-29 Garden Newsletter");
        assert_eq!(named("Letter to the Editor"), "2026-12-29 Letter to the Editor");
    }

    #[test]
    fn works_with_nothing_to_go_on() {
        assert_eq!(suggest(&[], NOW, true).name, "2026-12-29 Scan");
        assert_eq!(suggest(&page(&[("~~ || 00", 90.0)]), NOW, true).name, "2026-12-29 Scan");
    }

    #[test]
    fn file_names_are_safe() {
        assert_eq!(tidy("../../etc/passwd"), "etc passwd");
        assert_eq!(tidy("A/C: \"cold\"?\u{7}"), "A C cold");
        assert_eq!(tidy(" ... "), "Scan");
        assert!(tidy(&"\u{e9}t\u{e9} ".repeat(200)).len() <= 200);
    }
}
