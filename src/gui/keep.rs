// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Saving: read the text, suggest a name, and let the person decide.

use super::window::Window;
use super::{dialogs, text, with_window, work};
use adw::prelude::*;
use gtk::{gio, glib};
use phosphor_scan::naming::{month_first, suggest, Day};
use phosphor_scan::ocr;
use phosphor_scan::run::Stop;
use phosphor_scan::save::{save, FORMATS};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

thread_local! {
    static BAR: RefCell<Option<gtk::ProgressBar>> = const { RefCell::new(None) };
}

pub fn default_folder() -> PathBuf {
    let home = phosphor_scan::settings::home_dir();
    let known = glib::user_special_dir(glib::UserDirectory::Documents);
    known.or_else(|| Some(home.join("Documents")).filter(|d| d.is_dir())).unwrap_or(home)
}

/// Like ~/Documents/Scans.
fn short(p: &std::path::Path) -> String {
    match p.strip_prefix(phosphor_scan::settings::home_dir()) {
        Ok(r) if r.as_os_str().is_empty() => "Your home folder".into(),
        Ok(r) => format!("~/{}", r.display()),
        Err(_) => p.display().to_string(),
    }
}

pub fn open(w: &Rc<Window>) {
    if w.desk.borrow().pages.is_empty() {
        return;
    }
    let (version, language) = (w.desk.borrow().version, w.settings.borrow().language.clone());
    if w.reading.borrow().as_ref().is_some_and(|r| r.0 == version && r.1 == language) {
        return form(w, None);
    }
    let (d, b) = dialogs::sheet("Save", 480);
    let n = w.desk.borrow().pages.len();
    b.append(&text("Reading the text\u{2026}", "title-3"));
    b.append(&text("On this PC only. The text makes the PDF searchable and gives it a name.", "dim-label"));
    let bar = gtk::ProgressBar::builder().show_text(true).text(format!("Page 1 of {n}")).build();
    b.append(&bar);
    BAR.with(|x| *x.borrow_mut() = Some(bar));
    let stop = Stop::default();
    let s = stop.clone();
    d.connect_closed(move |_| s.now());
    d.present(Some(&w.win));

    let (pages, dir) = ocr::read_desk(&w.desk.borrow());
    let (w, s) = (w.clone(), stop.clone());
    w.set_busy(true);
    work(
        move || {
            let l = language.clone();
            let r = ocr::read(&pages, &language, &dir, &s, move |i| {
                with_window(move |_| {
                    BAR.with(|b| {
                        if let Some(b) = &*b.borrow() {
                            b.set_fraction(i as f64 / n as f64);
                            b.set_text(Some(&format!("Page {} of {n}", (i + 1).min(n))));
                        }
                    });
                });
            });
            (l, r)
        },
        move |(l, r)| {
            w.set_busy(false);
            BAR.with(|x| x.borrow_mut().take());
            // Closing the dialog was the answer.
            if stop.wanted() {
                return;
            }
            d.close();
            match r {
                Ok(r) => {
                    *w.reading.borrow_mut() = Some((version, l, r));
                    form(&w, None);
                }
                // The pages can still be saved as pictures.
                Err(e) => form(&w, Some(e)),
            }
        },
    );
}

fn form(w: &Rc<Window>, trouble: Option<String>) {
    let (d, b) = dialogs::sheet("Save", 480);
    let lines = if trouble.is_some() { vec![] } else { w.reading.borrow().as_ref().map(|r| r.2.lines.clone()).unwrap_or_default() };
    let idea = suggest(&lines, Day::today(), month_first());
    if let Some(e) = &trouble {
        b.append(&text(&format!("The text couldn't be read, so a searchable PDF isn't possible now. {e}"), "poor"));
    } else if lines.is_empty() {
        b.append(&text("No text was found on these pages.", "dim-label"));
    }
    let list = dialogs::rows();
    let name = adw::EntryRow::builder().title("Name").text(&idea.name).activates_default(true).build();
    list.append(&name);
    let folder = Rc::new(RefCell::new(w.settings.borrow().folder.clone().filter(|f| f.is_dir()).unwrap_or_else(default_folder)));
    let place = adw::ActionRow::builder().title("Folder").subtitle(glib::markup_escape_text(&short(&folder.borrow()))).activatable(true).build();
    place.add_suffix(&gtk::Image::from_icon_name("folder-open-symbolic"));
    list.append(&place);
    let formats: Vec<&(&str, &str)> = FORMATS.iter().filter(|f| trouble.is_none() || f.0 != "pdf").collect();
    let names: Vec<&str> = formats.iter().map(|f| f.1).collect();
    let kind = adw::ComboRow::builder().title("Save as").model(&gtk::StringList::new(&names)).build();
    kind.set_selected(formats.iter().position(|f| f.0 == w.settings.borrow().format).unwrap_or(0) as u32);
    list.append(&kind);
    b.append(&list);
    if trouble.is_none() && !lines.is_empty() {
        b.append(&text(&idea.why(), "dim-label"));
    }
    let wrong = text("", "poor");
    wrong.set_visible(false);
    b.append(&wrong);
    let go = gtk::Button::builder().label("Save").halign(gtk::Align::End).build();
    go.add_css_class("suggested-action");
    go.add_css_class("pill");
    b.append(&go);
    d.set_default_widget(Some(&go));

    let (f, p, win) = (folder.clone(), place, w.win.clone());
    p.connect_activated(move |p| {
        let pick = gtk::FileDialog::builder().title("Where should scans go?").modal(true).initial_folder(&gio::File::for_path(&*f.borrow())).build();
        let (f, p) = (f.clone(), p.clone());
        pick.select_folder(Some(&win), gio::Cancellable::NONE, move |r| {
            if let Some(path) = r.ok().and_then(|x| x.path()) {
                p.set_subtitle(&glib::markup_escape_text(&short(&path)));
                *f.borrow_mut() = path;
            }
        });
    });
    let g = go.clone();
    name.connect_changed(move |n| g.set_sensitive(!n.text().trim().is_empty()));

    let formats: Vec<&'static str> = formats.iter().map(|f| f.0).collect();
    let win = w.win.clone();
    let (w, d2, name2) = (w.clone(), d.clone(), name.clone());
    go.connect_clicked(move |go| {
        let format = formats[kind.selected() as usize % formats.len()];
        let to = folder.borrow().clone();
        {
            let mut s = w.settings.borrow_mut();
            s.folder = Some(to.clone());
            s.format = format.into();
            s.save();
        }
        let (pages, dir) = ocr::read_desk(&w.desk.borrow());
        let reading = w.reading.borrow().as_ref().filter(|_| format == "pdf").map(|r| r.2.clone());
        let n = name2.text().to_string();
        go.set_sensitive(false);
        go.set_label("Saving\u{2026}");
        w.set_busy(true);
        let (w, d, go, wrong) = (w.clone(), d2.clone(), go.clone(), wrong.clone());
        work(
            move || save(&pages, reading.as_ref(), &to, &n, format, &dir),
            move |r| {
                w.set_busy(false);
                match r {
                    Ok(files) => {
                        d.close();
                        {
                            let mut k = w.desk.borrow_mut();
                            k.saved = true;
                            k.note();
                        }
                        saved(&w, &files);
                    }
                    Err(e) => {
                        wrong.set_label(&e);
                        wrong.set_visible(true);
                        go.set_label("Save");
                        go.set_sensitive(true);
                    }
                }
            },
        );
    });
    d.present(Some(&win));
    name.grab_focus();
}

fn saved(w: &Rc<Window>, files: &[PathBuf]) {
    let Some(f) = files.first().cloned() else { return };
    let name = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let t = if files.len() == 1 {
        format!("Saved {name}. The next scan starts a new document.")
    } else {
        format!("Saved {} pictures. The next scan starts a new document.", files.len())
    };
    let toast = adw::Toast::builder().title(glib::markup_escape_text(&t)).button_label("Open").priority(adw::ToastPriority::High).timeout(12).build();
    let win = w.win.clone();
    toast.connect_button_clicked(move |_| {
        gtk::FileLauncher::new(Some(&gio::File::for_path(&f))).launch(Some(&win), gio::Cancellable::NONE, |_| {});
    });
    w.toasts.add_toast(toast);
}
