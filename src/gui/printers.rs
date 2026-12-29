// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! The Printers page: what's set up here, how it's doing, and adding a new one.

use super::window::Window;
use super::{dialogs, text, work, FIREWALL};
use adw::prelude::*;
use gtk::glib;
use phosphor_scan::printers::{self, Found, Health, Plan, Printer};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

pub struct Printers {
    pub widget: gtk::ScrolledWindow,
    here: gtk::ListBox,
    found: gtk::ListBox,
    found_note: gtk::Label,
    firewall: gtk::Box,
    look: gtk::Button,
    address: gtk::Button,
    known: RefCell<Vec<Printer>>,
    seen: Cell<bool>,
}

impl Printers {
    pub fn new() -> Printers {
        let b = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(12)
            .margin_top(22)
            .margin_bottom(22)
            .margin_start(16)
            .margin_end(16)
            .build();
        b.append(&text("On this PC", "title-3"));
        let here = dialogs::rows();
        b.append(&here);
        let t = text("New printers", "title-3");
        t.set_margin_top(14);
        b.append(&t);
        b.append(&text(
            "Nearly every printer since about 2015 works without a driver. Looking asks USB and your local network; nothing goes to the internet. Printers on your network may already show up when you print, and adding one keeps it for good.",
            "dim-label",
        ));
        let look = gtk::Button::builder().label("Look for printers").build();
        look.add_css_class("suggested-action");
        look.add_css_class("pill");
        let address = gtk::Button::builder().label("Enter an address\u{2026}").build();
        address.add_css_class("pill");
        let buttons = gtk::Box::builder().spacing(10).build();
        buttons.append(&look);
        buttons.append(&address);
        b.append(&buttons);
        let found_note = text("", "dim-label");
        found_note.set_visible(false);
        b.append(&found_note);
        let found = dialogs::rows();
        found.set_visible(false);
        b.append(&found);
        let firewall = gtk::Box::new(gtk::Orientation::Vertical, 8);
        firewall.append(&text(FIREWALL.0, "dim-label"));
        firewall.append(&dialogs::command(FIREWALL.1));
        firewall.append(&text("An older USB printer that needs a maker's driver: add it in GNOME's own Settings, under Printers.", "dim-label"));
        firewall.set_visible(false);
        b.append(&firewall);
        let c = adw::Clamp::builder().maximum_size(640).child(&b).build();
        let widget = gtk::ScrolledWindow::builder().child(&c).hscrollbar_policy(gtk::PolicyType::Never).build();
        Printers { widget, here, found, found_note, firewall, look, address, known: RefCell::default(), seen: Cell::new(false) }
    }

    pub fn wire(&self, w: &Rc<Window>) {
        let x = Rc::downgrade(w);
        self.look.connect_clicked(move |_| {
            if let Some(w) = x.upgrade() {
                w.printers.find(&w);
            }
        });
        let x = Rc::downgrade(w);
        self.address.connect_clicked(move |_| {
            if let Some(w) = x.upgrade() {
                dialogs::printer_address(&w);
            }
        });
    }

    pub fn unstick(&self) {
        self.look.set_sensitive(true);
        self.look.set_label("Look for printers");
    }

    pub fn first_look(&self, w: &Rc<Window>) {
        if !self.seen.replace(true) {
            self.list(w);
        }
    }

    pub fn list(&self, w: &Rc<Window>) {
        self.here.remove_all();
        self.here.append(&adw::ActionRow::builder().title("Checking\u{2026}").build());
        let w = w.clone();
        work(printers::installed, move |r| w.printers.show(&w, r));
    }

    fn show(&self, w: &Rc<Window>, r: Result<Vec<Printer>, String>) {
        self.here.remove_all();
        let all = match r {
            Ok(a) => a,
            Err(e) => {
                self.here.append(
                    &adw::ActionRow::builder()
                        .title("Printing isn't available")
                        .subtitle(glib::markup_escape_text(&e))
                        .subtitle_selectable(true)
                        .build(),
                );
                return;
            }
        };
        if all.is_empty() {
            self.here.append(&adw::ActionRow::builder().title("No printers yet").subtitle("Look for one below.").build());
        }
        for p in &all {
            let row = adw::ExpanderRow::builder().title(glib::markup_escape_text(&p.title)).subtitle("Asking how it is\u{2026}").build();
            if p.default {
                let l = text("Default", "good");
                l.set_wrap(false);
                l.set_valign(gtk::Align::Center);
                row.add_suffix(&l);
            }
            let buttons = gtk::Box::builder().spacing(8).margin_top(10).margin_bottom(10).margin_start(12).margin_end(12).build();
            let test = gtk::Button::with_label("Print a test page");
            let (x, q) = (Rc::downgrade(w), p.queue.clone());
            test.connect_clicked(move |b| {
                let (Some(w), q) = (x.upgrade(), q.clone()) else { return };
                b.set_sensitive(false);
                let b = b.clone();
                work(
                    move || printers::test_page(&q),
                    move |r| {
                        b.set_sensitive(true);
                        w.say(&r.map_or_else(|e| e, |()| "The test page is on its way.".into()));
                    },
                );
            });
            let gone = gtk::Button::with_label("Remove\u{2026}");
            gone.add_css_class("destructive-action");
            let (x, p2) = (Rc::downgrade(w), p.clone());
            gone.connect_clicked(move |_| {
                if let Some(w) = x.upgrade() {
                    remove(&w, &p2);
                }
            });
            buttons.append(&test);
            buttons.append(&gone);
            let r = row.clone();
            let p2 = p.clone();
            work(move || printers::health(&p2), move |h| tell(&r, h, &buttons));
            self.here.append(&row);
        }
        *self.known.borrow_mut() = all;
    }

    fn find(&self, w: &Rc<Window>) {
        self.look.set_sensitive(false);
        self.look.set_label("Looking\u{2026}");
        self.firewall.set_visible(false);
        let w = w.clone();
        work(
            || printers::installed().and_then(|k| printers::find(&k).map(|f| (k, f))),
            move |r| {
                let me = &w.printers;
                me.unstick();
                let found = r.map(|(k, f)| {
                    *me.known.borrow_mut() = k;
                    f
                });
                me.found.remove_all();
                let none = !found.as_ref().is_ok_and(|f| !f.is_empty());
                me.found.set_visible(!none);
                me.found_note.set_visible(none);
                me.firewall.set_visible(found.as_ref().is_ok_and(Vec::is_empty));
                match found {
                    Ok(f) if f.is_empty() => me.found_note.set_label("No new printer answered. Is it switched on, and on the same network?"),
                    Ok(f) => f.into_iter().for_each(|f| me.offer(&w, f)),
                    Err(e) => me.found_note.set_label(&e),
                }
            },
        );
    }

    pub fn offer(&self, w: &Rc<Window>, f: Found) {
        let row = adw::ActionRow::builder().title(glib::markup_escape_text(&f.title)).subtitle("Works without a driver").build();
        let add = gtk::Button::builder().label("Add\u{2026}").valign(gtk::Align::Center).build();
        add.add_css_class("suggested-action");
        let x = Rc::downgrade(w);
        add.connect_clicked(move |b| {
            let Some(w) = x.upgrade() else { return };
            b.set_sensitive(false);
            let (b, f, known) = (b.clone(), f.clone(), w.printers.known.borrow().clone());
            work(
                move || printers::plan(&f, &known),
                move |r| {
                    b.set_sensitive(true);
                    match r {
                        Ok(p) => agree(&w, p),
                        Err(e) => w.say(&e),
                    }
                },
            );
        });
        row.add_suffix(&add);
        self.found.append(&row);
        self.found.set_visible(true);
        self.found_note.set_visible(false);
    }

    fn added(&self, w: &Rc<Window>) {
        self.found.remove_all();
        self.found.set_visible(false);
        self.list(w);
    }
}

fn tell(row: &adw::ExpanderRow, h: Result<Health, String>, buttons: &gtk::Box) {
    match h {
        Ok(h) => {
            let t = if h.trouble.is_empty() { h.state.clone() } else { h.trouble.join(" ") };
            row.set_subtitle(&glib::markup_escape_text(&t));
            for (name, left) in h.ink {
                let bar = gtk::LevelBar::builder()
                    .min_value(0.0)
                    .max_value(100.0)
                    .value(f64::from(left))
                    .width_request(140)
                    .valign(gtk::Align::Center)
                    .build();
                let r = adw::ActionRow::builder().title(glib::markup_escape_text(&name)).subtitle(format!("{left}% left")).build();
                r.add_suffix(&bar);
                row.add_row(&r);
            }
        }
        Err(e) => row.set_subtitle(&glib::markup_escape_text(&e)),
    }
    row.add_row(&gtk::ListBoxRow::builder().child(buttons).activatable(false).build());
}

/// The second click: what will happen, the exact command, and yes or no.
fn agree(w: &Rc<Window>, p: Plan) {
    let (d, b) = dialogs::sheet("Add a printer", 520);
    b.append(&text(&format!("Add {}?", p.title), "title-3"));
    p.notes.iter().for_each(|n| b.append(&text(n, "dim-label")));
    b.append(&text("This is what runs, with an administrator's password:", "dim-label"));
    b.append(&dialogs::command(&format!("sudo {}", p.command())));
    let wrong = text("", "poor");
    wrong.set_visible(false);
    b.append(&wrong);
    let go = gtk::Button::builder().label("Add").halign(gtk::Align::End).build();
    go.add_css_class("suggested-action");
    go.add_css_class("pill");
    b.append(&go);
    d.set_default_widget(Some(&go));
    let (w, d2) = (w.clone(), d.clone());
    let win = w.win.clone();
    go.connect_clicked(move |g| {
        g.set_sensitive(false);
        g.set_label("Adding\u{2026}");
        wrong.set_visible(false);
        let (w, d, p, g, wrong) = (w.clone(), d2.clone(), p.clone(), g.clone(), wrong.clone());
        let title = p.title.clone();
        work(
            move || printers::add(&p),
            move |r| match r {
                Ok(()) => {
                    d.close();
                    w.say(&format!("{title} is ready. Try a test page."));
                    w.printers.added(&w);
                }
                Err(e) => {
                    g.set_sensitive(true);
                    g.set_label("Add");
                    wrong.set_label(&e);
                    wrong.set_visible(true);
                }
            },
        );
    });
    d.present(Some(&win));
    go.grab_focus();
}

fn remove(w: &Rc<Window>, p: &Printer) {
    let a = adw::AlertDialog::builder()
        .heading(format!("Remove {}?", p.title))
        .body("Anything still waiting to print on it is canceled. You can add it again later. This needs an administrator's password.")
        .build();
    a.add_responses(&[("no", "Cancel"), ("yes", "Remove")]);
    a.set_response_appearance("yes", adw::ResponseAppearance::Destructive);
    let (w2, q) = (w.clone(), p.queue.clone());
    a.connect_response(Some("yes"), move |_, _| {
        let (w, q) = (w2.clone(), q.clone());
        work(
            move || printers::remove(&q),
            move |r| {
                w.say(&r.map_or_else(|e| e, |()| "The printer is removed.".into()));
                w.printers.list(&w);
            },
        );
    });
    a.present(Some(&w.win));
}
