// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Printers, through CUPS's own programs. Only driverless ones (IPP Everywhere) are
//! added here: nearly every printer sold since about 2015, with no maker's driver.

use crate::run::{ask, program};
use std::collections::BTreeMap;
use std::net::ToSocketAddrs;
use std::process::{Command, Stdio};

pub const HELPER: &str = match option_env!("PHOSPHOR_SCAN_HELPER") {
    Some(p) => p,
    None => "/usr/libexec/phosphor-scan-helper",
};
pub const TEST_PAGE: &str = "/usr/share/cups/data/default-testpage.pdf";

/// A printer that's set up on this PC.
#[derive(Clone, Debug, PartialEq)]
pub struct Printer {
    /// The queue's name in CUPS.
    pub queue: String,
    pub title: String,
    pub uri: String,
    pub default: bool,
}

/// A printer on the network or on USB that isn't set up yet.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub title: String,
    pub uri: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Health {
    pub state: String,
    /// What needs doing, in plain English.
    pub trouble: Vec<String>,
    /// Name and percent left.
    pub ink: Vec<(String, u8)>,
}

pub fn running() -> bool {
    let mut c = program("lpstat");
    c.arg("-r");
    ask(c, 10).is_ok_and(|d| d.out.contains("is running"))
}

pub fn installed() -> Result<Vec<Printer>, String> {
    if !running() {
        return Err("The print service is off. Turn it on at the top of the Printers page, or in a terminal: phosphor-scan printing on".into());
    }
    let mut c = program("lpstat");
    c.args(["-v", "-d", "-l", "-p"]);
    Ok(read_lpstat(&ask(c, 20)?.out))
}

fn read_lpstat(t: &str) -> Vec<Printer> {
    let mut all: Vec<Printer> = vec![];
    let (mut default, mut now, mut titles) = (String::new(), String::new(), BTreeMap::new());
    for l in t.lines() {
        if let Some((q, uri)) = l.strip_prefix("device for ").and_then(|r| r.split_once(": ")) {
            all.push(Printer { queue: q.into(), title: q.replace('_', " "), uri: uri.into(), default: false });
        } else if let Some(d) = l.strip_prefix("system default destination: ") {
            default = d.trim().into();
        } else if let Some(p) = l.strip_prefix("printer ") {
            now = p.split(' ').next().unwrap_or("").into();
        } else if let Some(d) = l.trim().strip_prefix("Description: ").filter(|d| !d.trim().is_empty()) {
            titles.insert(now.clone(), d.trim().to_string());
        }
    }
    for p in &mut all {
        p.default = p.queue == default;
        if let Some(t) = titles.remove(&p.queue) {
            p.title = t;
        }
    }
    all
}

/// Ask the local network, and USB through ipp-usb, who can print without a driver.
pub fn find(known: &[Printer]) -> Result<Vec<Found>, String> {
    let mut c = program("ippfind");
    c.args(["_ipps._tcp", "_ipp._tcp", "-T", "4", "-x", "printf", "%s\\t%s\\t%s\\n", "{service_uri}", "{service_name}", "{txt_ty}", ";"]);
    let d = ask(c, 25)?;
    if d.out.trim().is_empty() && d.err.to_lowercase().contains("avahi") {
        return Err("The service that finds devices isn't running. In a terminal: sudo systemctl enable --now avahi-daemon".into());
    }
    Ok(sort_out(&d.out, known))
}

fn sort_out(t: &str, known: &[Printer]) -> Vec<Found> {
    let mut all: Vec<Found> = vec![];
    for l in t.lines() {
        let p: Vec<&str> = l.split('\t').collect();
        let [uri, title, _] = p[..] else { continue };
        // Queues that other computers share aren't printers.
        if check_uri(uri).is_err() || uri.contains("/printers/") || uri.contains("/classes/") {
            continue;
        }
        if known.iter().any(|k| k.title == title || same_place(&k.uri, uri)) {
            continue;
        }
        match all.iter_mut().find(|f| f.title == title) {
            // Offered both ways: take the encrypted one.
            Some(f) if uri.starts_with("ipps:") => f.uri = uri.into(),
            Some(_) => {}
            None => all.push(Found { title: title.into(), uri: uri.into() }),
        }
    }
    all.sort_by_key(|f| f.title.to_lowercase());
    all
}

fn same_place(a: &str, b: &str) -> bool {
    let k = |u: &str| u.split_once("://").map(|x| x.1.trim_end_matches('/').to_lowercase()).unwrap_or_default();
    k(a) == k(b)
}

/// Only what a printer's address can look like. The helper checks this again as root.
pub fn check_uri(u: &str) -> Result<(), String> {
    let rest = u.strip_prefix("ipp://").or(u.strip_prefix("ipps://")).ok_or("Only ipp:// and ipps:// addresses work without a driver.")?;
    let host = rest.split('/').next().unwrap_or("");
    let fine =
        !host.is_empty() && !host.starts_with('-') && u.len() <= 300 && rest.chars().all(|c| c.is_ascii_alphanumeric() || ".:%_~/-[]".contains(c));
    fine.then_some(()).ok_or_else(|| "That address has something in it that a printer's address can't have.".into())
}

pub fn check_queue(q: &str) -> Result<(), String> {
    let fine = (1..=60).contains(&q.len()) && !q.starts_with(['-', '_']) && q.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    fine.then_some(()).ok_or_else(|| "A queue name can only have letters, digits, - and _.".into())
}

pub fn check_title(t: &str) -> Result<(), String> {
    let fine = !t.is_empty() && t.len() <= 200 && !t.chars().any(char::is_control);
    fine.then_some(()).ok_or_else(|| "That printer's name can't be used.".into())
}

/// A name for the queue that isn't taken.
pub fn queue_for(title: &str, taken: &[Printer]) -> String {
    let mut q = String::new();
    for c in title.chars() {
        if c.is_ascii_alphanumeric() || c == '-' {
            q.push(c);
        } else if !q.ends_with('_') && !q.is_empty() {
            q.push('_');
        }
    }
    q.truncate(50);
    let q = q.trim_matches(['_', '-']).to_string();
    let q = if q.is_empty() { "Printer".to_string() } else { q };
    (1..).map(|n| if n == 1 { q.clone() } else { format!("{q}_{n}") }).find(|q| !taken.iter().any(|p| p.queue.eq_ignore_ascii_case(q))).unwrap()
}

/// What will be added, worked out before anyone types a password.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub queue: String,
    pub title: String,
    pub uri: String,
    /// Things worth knowing first.
    pub notes: Vec<String>,
}

impl Plan {
    /// Exactly what the helper runs.
    pub fn command(&self) -> String {
        format!("lpadmin -p {} -D {} -v {} -m everywhere -o printer-is-shared=false -E", self.queue, quoted(&self.title), quoted(&self.uri))
    }
}

fn quoted(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

/// Find out how to reach it, and that it really answers.
pub fn plan(f: &Found, known: &[Printer]) -> Result<Plan, String> {
    check_uri(&f.uri)?;
    check_title(&f.title)?;
    let mut notes = vec![];
    let mut uri = f.uri.clone();
    let (host, port) = host_port(&uri).ok_or("That address can't be read.")?;
    // Rocky and RHEL can't look up names that end in .local (that part is only in EPEL),
    // and CUPS then can't reach the printer. Its number works.
    if host.trim_end_matches('.').ends_with(".local") && (host.as_str(), port).to_socket_addrs().is_err() {
        let ip = avahi(&host).ok_or_else(|| format!("{} announced itself but its address can't be found. Is it still on?", f.title))?;
        uri = uri.replacen(&host, &ip, 1);
        if !ip.starts_with("127.") {
            notes.push(format!("It's added by its number, {ip}. If printing stops one day because your router gave it another number, remove it here and add it again."));
        }
    }
    let answers = |u: &str| attributes(u).is_ok_and(|a| !a.is_empty());
    if !answers(&uri) {
        let open = uri.replacen("ipps://", "ipp://", 1);
        if open == uri || !answers(&open) {
            return Err(format!("{} doesn't answer. Is it switched on and awake?", f.title));
        }
        uri = open;
        notes.push("Its encrypted connection doesn't work, so what you print travels unencrypted inside your network.".into());
    }
    Ok(Plan { queue: queue_for(&f.title, known), title: f.title.clone(), uri, notes })
}

/// A printer that doesn't announce itself, by address.
pub fn at_address(host: &str) -> Result<Found, String> {
    let host = host.trim().trim_end_matches('/');
    let uris =
        if host.starts_with("ipp") { vec![host.to_string()] } else { ["ipps", "ipp"].iter().map(|s| format!("{s}://{host}/ipp/print")).collect() };
    let mut why = String::new();
    for uri in uris {
        check_uri(&uri)?;
        match attributes(&uri) {
            Ok(a) if !a.is_empty() => {
                let title = ["printer-info", "printer-make-and-model"].iter().find_map(|k| a.get(*k)).filter(|t| check_title(t).is_ok()).cloned();
                return Ok(Found { title: title.unwrap_or_else(|| format!("Printer at {host}")), uri });
            }
            Ok(_) => {}
            Err(e) => why = e,
        }
    }
    Err(if why.contains("isn't installed") { why } else { format!("No driverless printer answered at {host}.") })
}

fn host_port(uri: &str) -> Option<(String, u16)> {
    let at = uri.split_once("://")?.1.split('/').next()?;
    if let Some(v6) = at.strip_prefix('[') {
        let (h, p) = v6.split_once(']')?;
        return Some((h.into(), p.strip_prefix(':').and_then(|p| p.parse().ok()).unwrap_or(631)));
    }
    match at.rsplit_once(':') {
        Some((h, p)) => Some((h.into(), p.parse().ok()?)),
        None => Some((at.into(), 631)),
    }
}

fn avahi(host: &str) -> Option<String> {
    let mut c = program("avahi-resolve");
    c.args(["-4", "-n", host.trim_end_matches('.')]);
    let d = ask(c, 10).ok()?;
    let ip = d.out.split_whitespace().nth(1)?.to_string();
    ip.parse::<std::net::Ipv4Addr>().ok().map(|_| ip)
}

/// Everything the printer says about itself.
fn attributes(uri: &str) -> Result<BTreeMap<String, String>, String> {
    let mut c = program("ipptool");
    c.args(["-T", "6", "-tv", uri, "get-printer-attributes.test"]);
    let d = ask(c, 20)?;
    Ok(read_attributes(&d.out))
}

fn read_attributes(t: &str) -> BTreeMap<String, String> {
    let mut all = BTreeMap::new();
    let mut answer = false;
    for l in t.lines() {
        // The question's own attributes come first; only the answer counts.
        if l.contains("RECEIVED:") {
            answer = true;
        }
        let Some((k, v)) = l.trim().split_once(" = ").filter(|_| answer) else { continue };
        if let Some((name, _)) = k.split_once(" (") {
            all.entry(name.to_string()).or_insert_with(|| v.trim().to_string());
        }
    }
    all.retain(|k, _| k.starts_with("printer-") || k.starts_with("marker-"));
    all
}

pub fn health(p: &Printer) -> Result<Health, String> {
    if !p.uri.starts_with("ipp") {
        return Err("This printer uses a driver, which doesn't say how it's doing.".into());
    }
    let a = attributes(&p.uri)?;
    if a.is_empty() {
        return Err("It doesn't answer. It may be off, asleep, or on another network.".into());
    }
    Ok(judge(&a))
}

fn judge(a: &BTreeMap<String, String>) -> Health {
    let get = |k: &str| a.get(k).map(String::as_str).unwrap_or("");
    let state = match get("printer-state") {
        "idle" => "Ready",
        "processing" => "Printing",
        "stopped" => "Stopped",
        _ => "Unknown",
    };
    let mut trouble = vec![];
    for r in get("printer-state-reasons").split(',').map(str::trim) {
        let k = r.trim_end_matches("-report").trim_end_matches("-warning").trim_end_matches("-error");
        let t = match k {
            "" | "none" => continue,
            "media-empty" | "media-needed" => "It's out of paper.",
            "media-low" => "Paper is running low.",
            "media-jam" => "Paper is jammed.",
            "toner-empty" => "The toner is empty.",
            "toner-low" => "Toner is running low.",
            "marker-supply-empty" => "The ink is empty.",
            "marker-supply-low" => "Ink is running low.",
            "marker-waste-full" | "marker-waste-almost-full" => "The waste container is full or almost full.",
            "cover-open" | "door-open" | "interlock-open" => "A cover is open.",
            "input-tray-missing" => "The paper tray is out.",
            "offline" | "shutdown" => "It's offline.",
            "paused" | "moving-to-paused" => "It's paused.",
            other => {
                trouble.push(format!("It reports: {}.", other.replace('-', " ")));
                continue;
            }
        };
        if !trouble.iter().any(|x| x == t) {
            trouble.push(t.into());
        }
    }
    // -1 and below mean the printer doesn't know.
    let names: Vec<&str> = get("marker-names").split(',').map(str::trim).collect();
    let levels = get("marker-levels").split(',').map(|n| n.trim().parse::<i32>().unwrap_or(-1));
    let kinds: Vec<&str> = get("marker-types").split(',').map(str::trim).collect();
    let ink = levels
        .enumerate()
        .filter(|(i, l)| (0..=100).contains(l) && !kinds.get(*i).is_some_and(|k| k.to_lowercase().contains("waste")))
        .map(|(i, l)| (names.get(i).filter(|n| !n.is_empty()).map_or_else(|| format!("Ink {}", i + 1), |n| (*n).to_string()), l as u8))
        .collect();
    Health { state: state.into(), trouble, ink }
}

pub fn add(p: &Plan) -> Result<(), String> {
    helper(&["add-printer", &p.queue, &p.title, &p.uri])
}

pub fn remove(queue: &str) -> Result<(), String> {
    helper(&["remove-printer", queue])
}

/// Prints CUPS's test page. No password: printing is everyone's right.
pub fn test_page(queue: &str) -> Result<(), String> {
    check_queue(queue)?;
    if !std::path::Path::new(TEST_PAGE).is_file() {
        return Err("The test page isn't installed. It comes with cups-filters.".into());
    }
    let mut c = program("lp");
    c.args(["-d", queue, "-t", "Phosphor Scan test page", TEST_PAGE]);
    let d = ask(c, 30)?;
    if d.ok() {
        Ok(())
    } else {
        Err(format!("It didn't print: {}", d.last_words()))
    }
}

/// Ask for an administrator's password and do one job.
pub(crate) fn helper(args: &[&str]) -> Result<(), String> {
    let version = Command::new(HELPER).arg("version").stdin(Stdio::null()).output();
    if !version.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == crate::VERSION) {
        return Err(
            "The part of Scan that sets up printers is missing or from another version. In a terminal: sudo dnf reinstall phosphor-scan".into()
        );
    }
    let mut c = if unsafe { libc::geteuid() } == 0 { Command::new(HELPER) } else { Command::new("pkexec") };
    if c.get_program() == "pkexec" {
        c.arg(HELPER);
    }
    let o = c.args(args).stdin(Stdio::inherit()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().and_then(|c| c.wait_with_output());
    let o = o.map_err(|e| format!("Asking for permission didn't work: {e}"))?;
    let err = String::from_utf8_lossy(&o.stderr);
    match o.status.code() {
        Some(0) => Ok(()),
        Some(126) => Err("You didn't give permission, so nothing was changed.".into()),
        Some(127) if err.contains("Not authorized") => {
            Err("The password wasn't accepted, or this account isn't allowed to do that. Nothing was changed.".into())
        }
        Some(127) => {
            Err("Permission couldn't be asked for, so nothing was changed. The command shown can be run in a terminal with sudo instead.".into())
        }
        _ => Err(err.lines().last().unwrap_or("It stopped without saying why.").trim_start_matches("phosphor-scan-helper: ").into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_list() {
        let t = "system default destination: Office\ndevice for Office: ipps://10.0.0.9/ipp/print\ndevice for Old_One: usb://Brother/HL?serial=1\nprinter Office is idle.  enabled since Tue\n\tForm mounted:\n\tDescription: Office printer\nprinter Old_One is idle.  enabled since Tue\n\tDescription: \n";
        let l = read_lpstat(t);
        assert_eq!((l[0].title.as_str(), l[0].default, l[1].title.as_str(), l[1].default), ("Office printer", true, "Old One", false));
    }

    #[test]
    fn offers_each_printer_once_and_only_printers() {
        let known = [Printer { queue: "A".into(), title: "Mine".into(), uri: "ipp://10.0.0.2:631/ipp/print".into(), default: false }];
        let t = "ipp://a.local:631/ipp/print\tNew\tX\nipps://a.local:631/ipp/print\tNew\tX\nipp://10.0.0.2:631/ipp/print\tOther name\tX\nipp://pc.local:631/printers/q\tShared\tX\nipp://b.local/$(reboot)\tBad\tX\n";
        assert_eq!(sort_out(t, &known), [Found { title: "New".into(), uri: "ipps://a.local:631/ipp/print".into() }]);
    }

    #[test]
    fn strange_names_never_reach_the_helper() {
        for u in ["file:///dev/null", "ipp://", "ipp://-x/", "ipp://a b/", "ipp://h/;id", "ipp://h/\n", "usb://x", "ipp://h/?a=b"] {
            assert!(check_uri(u).is_err(), "{u}");
        }
        assert!(check_uri("ipps://[fe80::1]:631/ipp/print").is_ok());
        for q in ["", "-p", "a b", "a/b", "../x", "é"] {
            assert!(check_queue(q).is_err(), "{q}");
        }
        let taken = [Printer { queue: "hp_laser".into(), title: String::new(), uri: String::new(), default: false }];
        assert_eq!(queue_for("HP (Laser)!", &taken), "HP_Laser_2");
        for t in ["日本", "---", "é"] {
            assert!(check_queue(&queue_for(t, &[])).is_ok(), "{t}");
        }
        assert_eq!(quoted("Dennis's"), r"'Dennis'\''s'");
    }

    #[test]
    fn tells_how_a_printer_is_doing() {
        let t = "    Get-Printer-Attributes:\n        printer-uri (uri) = x\n        RECEIVED: 9 bytes in response\n        printer-state (enum) = stopped\n        printer-state-reasons (1setOf keyword) = media-empty-error,toner-low-warning,odd-thing\n        marker-names (1setOf nameWithoutLanguage) = Black Toner,Waste\n        marker-types (1setOf keyword) = toner,waste-toner\n        marker-levels (1setOf integer) = 8,40\n";
        let h = judge(&read_attributes(t));
        assert_eq!(
            h,
            Health {
                state: "Stopped".into(),
                trouble: vec!["It's out of paper.".into(), "Toner is running low.".into(), "It reports: odd thing.".into()],
                ink: vec![("Black Toner".into(), 8)]
            }
        );
        assert_eq!(host_port("ipp://a.local:8631/ipp"), Some(("a.local".into(), 8631)));
        assert_eq!(host_port("ipps://[::1]/ipp"), Some(("::1".into(), 631)));
    }
}
