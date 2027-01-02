// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! The window. It never runs as root, and everything slow happens on other threads.

mod crop;
mod dialogs;
mod keep;
mod printers;
mod theme;
mod update_check;
mod window;

use adw::prelude::*;
use gtk::{gio, glib};
use phosphor_scan::APP_ID;
use std::cell::RefCell;
use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;

pub const FIREWALL: (&str, &str) = (
    "On Rocky and RHEL the firewall can hide devices on your network. This lets them answer:",
    "sudo firewall-cmd --permanent --add-service=mdns && sudo firewall-cmd --reload",
);

pub const SEARCH_ABOUT: &str =
    "It listens for printers that other computers share. It had serious security holes in 2024, fixed since. Scan doesn't need it, and few homes do.";

/// The area to scan: the paper, or as much of it as this scanner can see.
pub fn size(paper: &str, area: Option<(f64, f64)>) -> Option<(f64, f64)> {
    let (mw, mh) = area?;
    let want = phosphor_scan::sane::PAPERS.iter().find(|p| p.0 == paper).and_then(|p| p.2);
    Some(want.map_or((mw, mh), |(w, h)| (w.min(mw), h.min(mh))))
}

thread_local! {
    static WINDOW: RefCell<Option<Rc<window::Window>>> = const { RefCell::new(None) };
}

/// Do something with the window, from any thread.
pub fn with_window(f: impl FnOnce(&Rc<window::Window>) + Send + 'static) {
    glib::idle_add_once(move || {
        let w = WINDOW.with(|w| w.borrow().clone());
        if let Some(w) = w {
            f(&w);
        }
    });
}

/// Slow work off the window's thread, the result back on it.
pub fn work<T: Send + 'static>(job: impl FnOnce() -> T + Send + 'static, done: impl FnOnce(T) + 'static) {
    glib::spawn_future_local(async move {
        match gio::spawn_blocking(job).await {
            Ok(v) => done(v),
            // A mistake of Scan's own must not leave the window stuck on "working".
            Err(_) => with_window(|w| {
                w.unstick();
                w.say("Something went wrong inside Scan. Your pages are still here. Please report it.");
            }),
        }
    });
}

pub fn text(s: &str, class: &str) -> gtk::Label {
    let l = gtk::Label::builder().label(s).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).build();
    class.split(' ').filter(|c| !c.is_empty()).for_each(|c| l.add_css_class(c));
    l
}

pub fn start(args: &[String]) -> ExitCode {
    if unsafe { libc::geteuid() } == 0 && std::env::var_os("PHOSPHOR_SCAN_ROOT_IN_TESTS").is_none() {
        eprintln!(
            "Phosphor Scan's window doesn't run as root, and doesn't need to. Start it as yourself; it asks for a password when a printer is added."
        );
        return ExitCode::from(2);
    }
    if gtk::init().is_err() {
        eprintln!("There's no desktop here to open a window on. In a terminal: phosphor-scan --help");
        return ExitCode::from(2);
    }
    // Window class = app ID, so the window, launcher and icon match.
    glib::set_prgname(Some(APP_ID));
    glib::set_application_name("Phosphor Scan");
    let app = adw::Application::builder().application_id(APP_ID).flags(gio::ApplicationFlags::HANDLES_OPEN).build();
    app.connect_startup(|_| gtk::Window::set_default_icon_name(APP_ID));
    app.connect_activate(|a| {
        show(a);
    });
    app.connect_open(|a, files, _| {
        let files: Vec<PathBuf> = files.iter().filter_map(gio::prelude::FileExt::path).collect();
        if let Some(w) = show(a) {
            w.add_pictures(files);
        }
    });
    let mut all = vec!["phosphor-scan".to_string()];
    all.extend(args.iter().cloned());
    if app.run_with_args(&all) == glib::ExitCode::SUCCESS {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn show(app: &adw::Application) -> Option<Rc<window::Window>> {
    let have = WINDOW.with(|w| w.borrow().clone());
    let w = match have {
        Some(w) => w,
        None => match window::Window::new(app) {
            Ok(w) => {
                WINDOW.with(|x| *x.borrow_mut() = Some(w.clone()));
                w
            }
            Err(e) => {
                eprintln!("{e}");
                return None;
            }
        },
    };
    w.win.present();
    Some(w)
}
