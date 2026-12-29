// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! The part of Phosphor Scan that runs as root, started through pkexec. It can add one
//! driverless printer, remove one printer, or switch the print service. It checks everything again, because
//! anyone can start it, and it never takes a command or an option.

use phosphor_scan::printers::{check_queue, check_title, check_uri};
use phosphor_scan::service::{steps, Switch, SEARCH};
use std::process::{Command, ExitCode, Stdio};

const LPADMIN: &str = "/usr/sbin/lpadmin";
const SYSTEMCTL: &str = "/usr/bin/systemctl";

/// A program and what to tell it.
type Step = (&'static str, Vec<String>);

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    if a == ["version"] {
        println!("{}", phosphor_scan::VERSION);
        return ExitCode::SUCCESS;
    }
    match job(&a).and_then(|s| s.into_iter().try_for_each(run)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("phosphor-scan-helper: {e}");
            ExitCode::FAILURE
        }
    }
}

fn job(a: &[&str]) -> Result<Vec<Step>, String> {
    let own = |p, v: &[&str]| (p, v.iter().map(|s| (*s).to_string()).collect());
    let service = |w, search| steps(w, search).into_iter().map(|s| own(SYSTEMCTL, s)).collect();
    match a {
        ["add-printer", queue, title, uri] => {
            check_queue(queue)?;
            check_title(title)?;
            check_uri(uri)?;
            Ok(vec![own(LPADMIN, &["-p", queue, "-D", title, "-v", uri, "-m", "everywhere", "-o", "printer-is-shared=false", "-E"])])
        }
        ["remove-printer", queue] => {
            check_queue(queue)?;
            Ok(vec![own(LPADMIN, &["-x", queue])])
        }
        ["printing-on"] => Ok(service(Switch::On, false)),
        ["printing-off"] => Ok(service(Switch::Off, search_installed())),
        ["search-off"] => Ok(service(Switch::SearchOff, true)),
        _ => Err("it only knows: add-printer QUEUE TITLE ADDRESS, remove-printer QUEUE, printing-on, printing-off, search-off".into()),
    }
}

/// systemctl refuses the whole job when one of the services doesn't exist.
fn search_installed() -> bool {
    ["/usr/lib/systemd/system", "/etc/systemd/system"].iter().any(|d| std::path::Path::new(d).join(SEARCH).exists())
}

fn run((program, args): Step) -> Result<(), String> {
    if unsafe { libc::geteuid() } != 0 {
        return Err("this part needs administrator rights. Phosphor Scan starts it when you agree".into());
    }
    let o = Command::new(program)
        .args(args)
        .env_clear()
        .env("PATH", "/usr/sbin:/usr/bin")
        .env("LC_ALL", "C.UTF-8")
        .env("HOME", "/root")
        .current_dir("/")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("{program} didn't start: {e}"))?;
    if o.status.success() {
        return Ok(());
    }
    let e = String::from_utf8_lossy(&o.stderr);
    Err(e.lines().last().unwrap_or("it stopped without saying why").trim_start_matches("lpadmin: ").into())
}

#[cfg(test)]
mod tests {
    use super::job;

    #[test]
    fn takes_its_jobs_and_no_tricks() {
        assert!(job(&["add-printer", "Q", "My printer", "ipp://10.0.0.1/ipp/print"]).is_ok());
        assert_eq!(job(&["remove-printer", "Q"]).unwrap(), [(super::LPADMIN, vec!["-x".to_string(), "Q".into()])]);
        assert_eq!(job(&["printing-on"]).unwrap().len(), 1);
        for bad in [
            &["add-printer", "-x", "t", "ipp://h/"][..],
            &["add-printer", "Q", "a\nb", "ipp://h/"],
            &["add-printer", "Q", "t", "file:///etc/shadow"],
            &["add-printer", "Q", "t", "ipp://h/", "-U"],
            &["remove-printer", "-a"],
            &["remove-printer"],
            &["printing-off", "sshd.service"],
            &["sh"],
            &[],
        ] {
            assert!(job(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn each_job_has_its_own_permission() {
        let p = include_str!("../../data/io.github.the_cate_tech.PhosphorScan.policy");
        for j in ["add-printer", "remove-printer", "printing-on", "printing-off", "search-off"] {
            assert!(p.contains(&format!("exec.argv1\">{j}<")), "{j}");
        }
        assert_eq!(p.matches("<action id=").count(), 5);
        assert!(!p.contains(">yes<") && !p.contains("_keep"), "a password every time");
    }
}
