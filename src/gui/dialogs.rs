// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
use super::theme::LOOKS;
use super::window::Window;
use super::{text, work};
use adw::prelude::*;
use gtk::{gio, glib};
use phosphor_scan::{ocr, printers, sane, APP_ID, BYLINE, HOME_PAGE, VERSION};
use std::cell::Cell;
use std::process::Command;
use std::rc::Rc;

pub fn sheet(title: &str, width: i32) -> (adw::Dialog, gtk::Box) {
    let b = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(14)
        .margin_top(8)
        .margin_bottom(22)
        .margin_start(22)
        .margin_end(22)
        .build();
    let v = adw::ToolbarView::new();
    v.add_top_bar(&adw::HeaderBar::new());
    v.set_content(Some(&gtk::ScrolledWindow::builder().child(&b).hscrollbar_policy(gtk::PolicyType::Never).propagate_natural_height(true).build()));
    (adw::Dialog::builder().title(title).content_width(width).child(&v).build(), b)
}

pub fn rows() -> gtk::ListBox {
    let l = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).build();
    l.add_css_class("boxed-list");
    l
}

/// A command to read and copy.
pub fn command(c: &str) -> gtk::Box {
    let b = gtk::Box::builder().spacing(8).build();
    b.add_css_class("block");
    let l = text(c, "code command");
    // Not selectable: the keyboard would land on it and select everything. There's Copy.
    l.set_hexpand(true);
    b.append(&l);
    let copy = gtk::Button::builder().icon_name("edit-copy-symbolic").tooltip_text("Copy").valign(gtk::Align::Start).build();
    copy.add_css_class("flat");
    let c = c.to_string();
    copy.connect_clicked(move |b| {
        b.clipboard().set_text(&c);
        b.set_icon_name("object-select-symbolic");
        let b = b.clone();
        glib::timeout_add_seconds_local_once(2, move || b.set_icon_name("edit-copy-symbolic"));
    });
    b.append(&copy);
    b
}

pub fn pictures(w: &Rc<Window>) {
    let f = gtk::FileFilter::new();
    f.set_name(Some("Pictures (JPG, PNG)"));
    f.add_mime_type("image/jpeg");
    f.add_mime_type("image/png");
    let l = gio::ListStore::new::<gtk::FileFilter>();
    l.append(&f);
    let d = gtk::FileDialog::builder().title("Add photos or pictures").filters(&l).modal(true).build();
    let x = w.clone();
    d.open_multiple(Some(&w.win), gio::Cancellable::NONE, move |r| {
        let Ok(all) = r else { return };
        let files = (0..all.n_items()).filter_map(|i| all.item(i).and_downcast::<gio::File>()?.path()).collect();
        x.show_scan();
        x.add_pictures(files);
    });
}

/// One field, one button, and what went wrong below it.
fn ask_address<T: Send + 'static>(
    w: &Rc<Window>,
    title: &str,
    about: &str,
    find: fn(&str) -> Result<T, String>,
    done: impl Fn(&Rc<Window>, T, String) + 'static,
) {
    let (d, b) = sheet(title, 440);
    b.append(&text(about, "dim-label"));
    let l = rows();
    let e = adw::EntryRow::builder().title("Address, like 192.168.1.40").activates_default(true).build();
    l.append(&e);
    b.append(&l);
    let wrong = text("", "poor");
    wrong.set_visible(false);
    b.append(&wrong);
    let go = gtk::Button::builder().label("Connect").halign(gtk::Align::End).sensitive(false).build();
    go.add_css_class("suggested-action");
    go.add_css_class("pill");
    b.append(&go);
    d.set_default_widget(Some(&go));
    let g = go.clone();
    e.connect_changed(move |e| g.set_sensitive(!e.text().trim().is_empty()));
    let (w2, d2, e2, done) = (w.clone(), d.clone(), e.clone(), Rc::new(done));
    go.connect_clicked(move |g| {
        let host = e2.text().trim().to_string();
        g.set_sensitive(false);
        g.set_label("Asking\u{2026}");
        let (w, d, g, wrong, done, h) = (w2.clone(), d2.clone(), g.clone(), wrong.clone(), done.clone(), host.clone());
        work(
            move || find(&host),
            move |r| match r {
                Ok(t) => {
                    d.close();
                    done(&w, t, h);
                }
                Err(e) => {
                    g.set_label("Connect");
                    g.set_sensitive(true);
                    wrong.set_label(&e);
                    wrong.set_visible(true);
                }
            },
        );
    });
    d.present(Some(&w.win));
    e.grab_focus();
}

const WHERE: &str = "For a device that isn't found by itself. Its address is usually in its own menu, under Network or Wi-Fi.";

pub fn scanner_address(w: &Rc<Window>) {
    ask_address(w, "Scanner by address", WHERE, sane::at_address, |w, d, host| {
        {
            let mut s = w.settings.borrow_mut();
            if !s.addresses.contains(&host) {
                s.addresses.push(host);
            }
            s.save();
        }
        w.add_scanner(d);
    });
}

pub fn printer_address(w: &Rc<Window>) {
    ask_address(w, "Printer by address", WHERE, printers::at_address, |w, f, _| w.printers.offer(w, f));
}

pub fn settings(w: &Rc<Window>) {
    let (d, b) = sheet("Settings", 520);
    let l = rows();
    let names: Vec<&str> = LOOKS.iter().map(|l| l.1).collect();
    let look = adw::ComboRow::builder().title("Look").model(&gtk::StringList::new(&names)).build();
    look.set_selected(LOOKS.iter().position(|l| l.0 == w.settings.borrow().look).unwrap_or(0) as u32);
    let x = w.clone();
    look.connect_selected_notify(move |r| {
        let id = LOOKS[(r.selected() as usize).min(LOOKS.len() - 1)].0;
        x.settings.borrow_mut().look = id.into();
        x.settings.borrow().save();
        x.themer.apply(id);
    });
    l.append(&look);
    let all = ocr::languages();
    let names: Vec<&str> = all.iter().map(|c| ocr::language_name(c)).collect();
    let lang = adw::ComboRow::builder().title("Language on the paper").model(&gtk::StringList::new(&names)).build();
    lang.set_selected(all.iter().position(|c| *c == w.settings.borrow().language).unwrap_or(0) as u32);
    let x = w.clone();
    lang.connect_selected_notify(move |r| {
        if let Some(c) = all.get(r.selected() as usize) {
            x.settings.borrow_mut().language = c.clone();
            x.settings.borrow().save();
        }
    });
    l.append(&lang);
    b.append(&l);
    b.append(&text("More languages are in Rocky's own software sources. For Spanish:", "dim-label"));
    b.append(&command("sudo dnf install tesseract-langpack-spa"));
    if !w.settings.borrow().addresses.is_empty() {
        let forget = gtk::Button::builder().label("Forget the scanners I added by address").halign(gtk::Align::Start).build();
        let x = w.clone();
        forget.connect_clicked(move |b| {
            x.settings.borrow_mut().addresses.clear();
            x.settings.borrow().save();
            b.set_sensitive(false);
        });
        b.append(&forget);
    }
    b.append(&text(
        "Pages you haven't saved are kept in a private folder on this PC, and deleted when you save or throw them away. No telemetry.",
        "dim-label",
    ));
    d.present(Some(&w.win));
}

pub fn keys(w: &Rc<Window>) {
    let (d, b) = sheet("Keyboard shortcuts", 420);
    let l = rows();
    for (what, key) in [
        ("Scan", "Ctrl + Enter"),
        ("Save", "Ctrl + S"),
        ("Add pictures", "Ctrl + O"),
        ("New document", "Ctrl + N"),
        ("Turn right, turn left", "Ctrl + R, Ctrl + Shift + R"),
        ("Crop", "Ctrl + K"),
        ("Move or resize the crop frame", "Arrows, Shift + arrows"),
        ("Move the page", "Alt + Left, Alt + Right"),
        ("Remove the page", "Delete"),
        ("Look for scanners", "F5"),
        ("Settings", "Ctrl + ,"),
        ("Close", "Ctrl + W"),
    ] {
        let r = adw::ActionRow::builder().title(what).build();
        r.add_suffix(&text(key, "dim-label"));
        l.append(&r);
    }
    b.append(&l);
    d.present(Some(&w.win));
}

pub fn about(w: &Rc<Window>) {
    adw::AboutDialog::builder()
        .application_name("Phosphor Scan")
        .application_icon(APP_ID)
        .developer_name(BYLINE)
        .version(VERSION)
        .comments("Scans paper to searchable PDFs with sensible names, and sets up printers. No telemetry, no account.")
        .website(HOME_PAGE)
        .issue_url(format!("{HOME_PAGE}/issues"))
        .copyright("\u{a9} 2026 Dennis Walter Godowsky")
        .license_type(gtk::License::Gpl30)
        .build()
        .present(Some(&w.win));
}

pub fn closing(w: &Rc<Window>) {
    let a = adw::AlertDialog::builder().heading("These pages aren't saved").body("Keep them, and they'll be here next time you open Scan.").build();
    a.add_responses(&[("no", "Cancel"), ("throw", "Throw away"), ("keep", "Keep")]);
    a.set_response_appearance("throw", adw::ResponseAppearance::Destructive);
    a.set_response_appearance("keep", adw::ResponseAppearance::Suggested);
    a.set_default_response(Some("keep"));
    a.set_close_response("no");
    let x = w.clone();
    a.connect_response(None, move |_, r| {
        match r {
            "throw" => x.desk.borrow_mut().clear(),
            "keep" => x.desk.borrow().note(),
            _ => return,
        }
        x.win.destroy();
    });
    a.present(Some(&w.win));
}

pub fn fresh(w: &Rc<Window>) {
    let a = adw::AlertDialog::builder().heading("Throw these pages away?").body("They aren't saved, and this can't be undone.").build();
    a.add_responses(&[("no", "Cancel"), ("yes", "Throw away")]);
    a.set_response_appearance("yes", adw::ResponseAppearance::Destructive);
    a.set_close_response("no");
    let x = w.clone();
    a.connect_response(Some("yes"), move |_, _| x.clear());
    a.present(Some(&w.win));
}

/// The suite's rule: the button agrees with GNOME Software, because both ask the Phosphor
/// repository. It installs nothing and needs no password.
pub fn update_button(b: &gtk::Button) {
    let ready = Rc::new(Cell::new(false));
    b.connect_clicked(move |b| {
        if ready.get() {
            if !open_software() {
                b.set_label("In a terminal: sudo dnf upgrade phosphor-scan");
            }
            return;
        }
        b.set_sensitive(false);
        b.set_label("Asking the Phosphor repository\u{2026}");
        let (b, ready) = (b.clone(), ready.clone());
        work(check_updates, move |r| {
            b.set_sensitive(true);
            match r {
                Ok(None) => b.set_label(&format!("Phosphor Scan {VERSION}: the newest")),
                Ok(Some(v)) => {
                    b.set_label(&format!("{v} is ready. Open Software"));
                    ready.set(true);
                }
                Err(e) => b.set_label(&format!("Phosphor Scan {VERSION}: {e}")),
            }
        });
    });
}

/// The suite's rule for update checks (SOFTWARE-MANAGERS.md in The-Cate-Tech/phosphor-packages).
/// PackageKit is the service behind GNOME Software and KDE Discover: it holds the repository's
/// key, so an ordinary account gets a real answer from it. `pkcon -p get-updates` exits with 5
/// when nothing is waiting and lists "Kind  name-version-release.arch (repository)" otherwise.
/// `None`: it couldn't be asked, so dnf gets the question.
fn read_packagekit(pkg: &str, code: Option<i32>, out: &str) -> Option<Option<String>> {
    match code {
        Some(5) => Some(None),
        Some(0) => Some(out.split_whitespace().find_map(|t| {
            let v = t.strip_prefix(pkg)?.strip_prefix('-')?;
            if !v.starts_with(|c: char| c.is_ascii_digit()) {
                return None;
            }
            let v = v.rsplit(':').next().unwrap_or(v);
            Some(v.split('-').next().unwrap_or(v).to_string())
        })),
        _ => None,
    }
}

fn packagekit_update(pkg: &str) -> Option<Option<String>> {
    let o = std::process::Command::new("pkcon").args(["-p", "get-updates"]).env("LC_ALL", "C").stdin(std::process::Stdio::null()).output().ok()?;
    read_packagekit(pkg, o.status.code(), &String::from_utf8_lossy(&o.stdout))
}

/// dnf run by an ordinary account skips a signed repository whose key isn't in that account's
/// cache, and still exits with 0. That must never read as "the newest".
fn dnf_skipped(err: &str) -> bool {
    err.contains("GPG") || err.contains("Ignoring repositories")
}

/// The software manager's updates page: Discover on KDE, GNOME Software elsewhere, whichever
/// of the two is installed.
fn open_software() -> bool {
    let gnome: (&str, &[&str]) = ("gnome-software", &["--mode=updates"]);
    let kde: (&str, &[&str]) = ("plasma-discover", &["--mode", "update"]);
    let on_kde = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.to_uppercase().contains("KDE"));
    let order = if on_kde { [kde, gnome] } else { [gnome, kde] };
    order.iter().any(|(app, args)| std::process::Command::new(app).args(*args).spawn().is_ok())
}

fn check_updates() -> Result<Option<String>, String> {
    if !Command::new("rpm").args(["-q", "phosphor-scan"]).output().is_ok_and(|o| o.status.success()) {
        return Err("not installed from the Phosphor repository".into());
    }
    if let Some(answer) = packagekit_update("phosphor-scan") {
        return Ok(answer);
    }
    let run = |more: &[&str]| {
        Command::new("dnf").args(["-q", "--assumeno", "check-update", "--refresh"]).env("LC_ALL", "C").args(more).arg("phosphor-scan").output()
    };
    let mut o = run(&["--disablerepo=*", "--enablerepo=phosphor"]).map_err(|e| format!("dnf didn't start: {e}"))?;
    if !matches!(o.status.code(), Some(0 | 100)) {
        o = run(&[]).map_err(|e| format!("dnf didn't start: {e}"))?;
    }
    if dnf_skipped(&String::from_utf8_lossy(&o.stderr)) {
        return Err("couldn\u{2019}t check from this account. Your software app shows any update".into());
    }
    match o.status.code() {
        Some(0) => Ok(None),
        Some(100) => {
            let t = String::from_utf8_lossy(&o.stdout);
            let v = t.lines().find(|l| l.starts_with("phosphor-scan")).and_then(|l| l.split_whitespace().nth(1)).unwrap_or("A newer version");
            Ok(Some(v.split('-').next().unwrap_or(v).into()))
        }
        _ => Err("dnf couldn't look".into()),
    }
}

#[cfg(test)]
mod update_check_tests {
    use super::{dnf_skipped, read_packagekit};

    #[test]
    fn packagekits_answers_are_understood() {
        let pk = |code, out| read_packagekit("phosphor-scan", code, out);
        assert_eq!(pk(Some(5), "There are no updates available at this time.\n"), Some(None));
        assert_eq!(pk(Some(0), "Results:\nAvailable    phosphor-scan-0.9.1-1.el10.x86_64 (phosphor)\n"), Some(Some("0.9.1".into())));
        assert_eq!(pk(Some(0), "Available phosphor-scan-1:0.9.2-3.el10.x86_64 (phosphor)"), Some(Some("0.9.2".into())));
        // Other packages' updates, and one that only starts with our name, aren't ours.
        assert_eq!(pk(Some(0), "Security bash-5.2-1.el10.x86_64 (baseos)\nAvailable phosphor-scan-extras-1.0-1.noarch (x)\n"), Some(None));
        // PackageKit not running: dnf gets the question.
        assert_eq!(pk(Some(7), ""), None);
        assert_eq!(pk(None, ""), None);
    }

    #[test]
    fn a_repository_dnf_skipped_is_never_the_newest() {
        assert!(dnf_skipped("Importing GPG key 0xA53D7305:\n From : /etc/pki/rpm-gpg/RPM-GPG-KEY-phosphor\n"));
        assert!(dnf_skipped("Ignoring repositories: phosphor"));
        assert!(!dnf_skipped(""));
    }
}
