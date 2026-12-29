// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
use super::crop::View;
use super::theme::Themer;
use super::{dialogs, keep, printers, size, text, with_window, work};
use adw::prelude::*;
use gtk::{gdk, gio, glib};
use phosphor_scan::ocr::Reading;
use phosphor_scan::pages::{import, preview, sweep_terminals, Desk, Page};
use phosphor_scan::run::Stop;
use phosphor_scan::sane::{self, Can, Color, Device, Feed, Job, News};
use phosphor_scan::settings::{pages_dir, Settings};
use phosphor_scan::{APP_ID, BYLINE, VERSION};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

pub struct Window {
    pub app: adw::Application,
    pub win: adw::ApplicationWindow,
    pub toasts: adw::ToastOverlay,
    pub settings: RefCell<Settings>,
    pub themer: Themer,
    pub desk: RefCell<Desk>,
    /// The last reading and the version of the desk it belongs to.
    pub reading: RefCell<Option<(u64, String, Reading)>>,
    chosen: Cell<Option<u64>>,
    busy: Cell<bool>,
    /// Searching for scanners locks the scanner settings, not the pages.
    looking: Cell<bool>,
    stop: RefCell<Stop>,
    devices: RefCell<Vec<Device>>,
    can: RefCell<Can>,
    /// Lists are being filled, so what they say isn't a choice.
    filling: Cell<bool>,
    /// Pictures already drawn, with the look they were drawn for.
    drawn: RefCell<Vec<(u64, String, gdk::Texture)>>,

    pub stack: adw::ViewStack,
    split: adw::OverlaySplitView,
    first: gtk::Box,
    panel: gtk::Box,
    scanner: adw::ComboRow,
    feed: adw::ComboRow,
    color: adw::ComboRow,
    dpi: adw::ComboRow,
    paper: adw::ComboRow,
    note: gtk::Label,
    firewall: gtk::Box,
    progress: gtk::ProgressBar,
    scan_button: gtk::Button,
    stop_button: gtk::Button,
    save_button: gtk::Button,
    new_button: gtk::Button,
    middle: gtk::Stack,
    view: View,
    tools: gtk::Box,
    crop_tools: gtk::Box,
    strip: gtk::Box,
    strip_scroll: gtk::ScrolledWindow,
    pub printers: printers::Printers,
    actions: RefCell<Vec<gio::SimpleAction>>,
}

fn combo(title: &str) -> adw::ComboRow {
    adw::ComboRow::builder().title(title).build()
}

fn words(c: Color) -> &'static str {
    match c {
        Color::Color => "Color",
        Color::Gray => "Gray",
        Color::Black => "Black and white",
    }
}
fn color_key(c: Color) -> &'static str {
    match c {
        Color::Color => "color",
        Color::Gray => "gray",
        Color::Black => "black",
    }
}
fn feed_words(f: Feed) -> (&'static str, &'static str) {
    match f {
        Feed::Glass => ("glass", "The glass"),
        Feed::Feeder => ("feeder", "Paper feeder"),
        Feed::BothSides => ("both", "Paper feeder, both sides"),
    }
}

fn icon_button(icon: &str, tip: &str, action: &str) -> gtk::Button {
    let b = gtk::Button::builder().icon_name(icon).tooltip_text(tip).action_name(action).build();
    b.update_property(&[gtk::accessible::Property::Label(tip)]);
    b.add_css_class("flat");
    b
}

/// How a page looks now, to know whether a drawing of it is still good.
fn look(p: &Page, whole: bool, side: u32) -> String {
    format!("{} {:?} {whole} {side}", p.turns, if whole { None } else { p.crop })
}

type Raw = (i32, i32, Vec<u8>);
fn raw(i: &image::DynamicImage) -> Raw {
    let r = i.to_rgb8();
    (r.width() as i32, r.height() as i32, r.into_raw())
}
fn texture((w, h, d): Raw) -> gdk::Texture {
    gdk::MemoryTexture::new(w, h, gdk::MemoryFormat::R8g8b8, &glib::Bytes::from_owned(d), w as usize * 3).upcast()
}

impl Window {
    pub fn new(app: &adw::Application) -> Result<Rc<Window>, String> {
        let settings = Settings::load();
        let desk = Desk::open(pages_dir())?;
        sweep_terminals(&pages_dir());
        let themer = Themer::install();
        themer.apply(&settings.look);

        let win = adw::ApplicationWindow::builder()
            .application(app)
            .title("Phosphor Scan")
            .default_width(1080)
            .default_height(760)
            .width_request(360)
            .height_request(460)
            .build();

        // Left: the scanner and what to ask of it.
        let first = gtk::Box::new(gtk::Orientation::Vertical, 12);
        first.append(&text("Find your scanner", "title-3"));
        first.append(&text(
            "Scan looks on USB and asks your local network which scanners are there. Nothing goes to the internet, and nothing is sent about you.",
            "dim-label",
        ));
        let go = gtk::Button::builder().label("Look for scanners").action_name("win.look").halign(gtk::Align::Start).build();
        go.add_css_class("suggested-action");
        go.add_css_class("pill");
        first.append(&go);
        first.append(&text("No scanner? Add photos of your papers instead. They're read, named and saved the same way.", "dim-label"));

        let panel = gtk::Box::new(gtk::Orientation::Vertical, 12);
        let (scanner, feed, color, dpi, paper) = (combo("Scanner"), combo("From"), combo("Color"), combo("Quality"), combo("Paper"));
        scanner.set_use_subtitle(true);
        let again = icon_button("view-refresh-symbolic", "Look for scanners again", "win.look");
        again.set_valign(gtk::Align::Center);
        scanner.add_suffix(&again);
        let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).build();
        list.add_css_class("boxed-list");
        [&scanner, &feed, &color, &dpi, &paper].iter().for_each(|r| list.append(*r));
        panel.append(&list);
        let note = text("", "dim-label");
        panel.append(&note);
        let firewall = gtk::Box::new(gtk::Orientation::Vertical, 8);
        firewall.append(&text(super::FIREWALL.0, "dim-label"));
        firewall.append(&dialogs::command(super::FIREWALL.1));
        firewall.set_visible(false);
        panel.append(&firewall);
        let progress = gtk::ProgressBar::builder().visible(false).show_text(true).build();
        panel.append(&progress);
        let scan_button =
            gtk::Button::builder().label("Scan").action_name("win.scan").tooltip_text("Scan a page (Ctrl+Enter)").sensitive(false).build();
        scan_button.add_css_class("suggested-action");
        scan_button.add_css_class("pill");
        panel.append(&scan_button);
        let stop_button = gtk::Button::builder().label("Stop").action_name("win.stop").visible(false).build();
        stop_button.add_css_class("pill");
        panel.append(&stop_button);

        let side = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(14)
            .margin_top(16)
            .margin_bottom(16)
            .margin_start(16)
            .margin_end(16)
            .build();
        side.append(&first);
        side.append(&panel);
        let extra = gtk::Box::new(gtk::Orientation::Vertical, 2);
        for (label, action) in [("Add photos or pictures\u{2026}", "win.pictures"), ("Enter a scanner's address\u{2026}", "win.address")] {
            let b = gtk::Button::builder().label(label).action_name(action).halign(gtk::Align::Start).build();
            b.add_css_class("flat");
            extra.append(&b);
        }
        side.append(&extra);
        let side = gtk::ScrolledWindow::builder().child(&side).hscrollbar_policy(gtk::PolicyType::Never).build();

        // Middle: the page, the tools for it, and all pages below.
        let tools = gtk::Box::builder().spacing(4).halign(gtk::Align::Center).margin_top(6).margin_bottom(6).build();
        for (icon, tip, action) in [
            ("object-rotate-left-symbolic", "Turn left (Ctrl+Shift+R)", "win.left"),
            ("object-rotate-right-symbolic", "Turn right (Ctrl+R)", "win.right"),
            ("io.github.the_cate_tech.PhosphorScan-crop-symbolic", "Crop (Ctrl+K)", "win.crop"),
            ("go-previous-symbolic", "Move this page earlier (Alt+Left)", "win.earlier"),
            ("go-next-symbolic", "Move this page later (Alt+Right)", "win.later"),
            ("user-trash-symbolic", "Remove this page (Delete)", "win.remove"),
        ] {
            tools.append(&icon_button(icon, tip, action));
        }
        let crop_tools = gtk::Box::builder().spacing(8).halign(gtk::Align::Center).margin_top(6).margin_bottom(6).visible(false).build();
        for (label, action, class) in
            [("Cancel", "win.crop-cancel", ""), ("Whole page", "win.crop-whole", ""), ("Keep this part", "win.crop-keep", "suggested-action")]
        {
            let b = gtk::Button::builder().label(label).action_name(action).build();
            if !class.is_empty() {
                b.add_css_class(class);
            }
            crop_tools.append(&b);
        }
        let view = View::new();
        view.widget.set_margin_start(16);
        view.widget.set_margin_end(16);
        let strip =
            gtk::Box::builder().spacing(8).margin_top(10).margin_bottom(10).margin_start(12).margin_end(12).halign(gtk::Align::Center).build();
        let strip_scroll = gtk::ScrolledWindow::builder().child(&strip).vscrollbar_policy(gtk::PolicyType::Never).build();
        let pages = gtk::Box::new(gtk::Orientation::Vertical, 0);
        pages.append(&tools);
        pages.append(&crop_tools);
        pages.append(&view.widget);
        pages.append(&strip_scroll);
        let empty = adw::StatusPage::builder()
            .icon_name(APP_ID)
            .title("Paper in, searchable PDF out")
            .description("Scan a page, or drop photos here. Scan reads the text, suggests a name from the date and heading, and saves where you say.")
            .build();
        let middle = gtk::Stack::builder().transition_type(gtk::StackTransitionType::Crossfade).hexpand(true).vexpand(true).build();
        middle.add_named(&empty, Some("empty"));
        middle.add_named(&pages, Some("pages"));

        let split = adw::OverlaySplitView::builder()
            .sidebar(&side)
            .content(&middle)
            .min_sidebar_width(300.0)
            .max_sidebar_width(360.0)
            .sidebar_width_fraction(0.32)
            .build();
        let printers = printers::Printers::new();
        let stack = adw::ViewStack::builder().vexpand(true).build();
        stack.add_titled_with_icon(&split, Some("scan"), "Scan", "scanner-symbolic");
        stack.add_titled_with_icon(&printers.widget, Some("printers"), "Printers", "printer-symbolic");

        let header = adw::HeaderBar::new();
        let switcher = adw::ViewSwitcher::builder().stack(&stack).policy(adw::ViewSwitcherPolicy::Wide).build();
        header.set_title_widget(Some(&switcher));
        let toggle =
            gtk::ToggleButton::builder().icon_name("sidebar-show-symbolic").tooltip_text("Scanner settings").active(true).visible(false).build();
        toggle.bind_property("active", &split, "show-sidebar").bidirectional().sync_create().build();
        header.pack_start(&toggle);
        let new_button = gtk::Button::builder()
            .label("New")
            .tooltip_text("Put these pages away and start again (Ctrl+N)")
            .action_name("win.new")
            .visible(false)
            .build();
        header.pack_start(&new_button);
        let menu = gio::Menu::new();
        for part in [
            &[("Add photos or pictures\u{2026}", "win.pictures"), ("Enter a scanner's address\u{2026}", "win.address")][..],
            &[("Settings", "win.settings"), ("Keyboard shortcuts", "win.keys"), ("About Phosphor Scan", "win.about")],
        ] {
            let m = gio::Menu::new();
            part.iter().for_each(|(l, a)| m.append(Some(l), Some(a)));
            menu.append_section(None, &m);
        }
        header.pack_end(&gtk::MenuButton::builder().icon_name("open-menu-symbolic").menu_model(&menu).primary(true).tooltip_text("Menu").build());
        let save_button = gtk::Button::builder()
            .label("Save\u{2026}")
            .tooltip_text("Read the text, suggest a name, and save (Ctrl+S)")
            .action_name("win.save")
            .visible(false)
            .build();
        save_button.add_css_class("suggested-action");
        header.pack_end(&save_button);

        let foot = gtk::Box::builder().spacing(8).margin_start(8).margin_end(12).margin_top(2).margin_bottom(3).build();
        let version = gtk::Button::builder().label(format!("Phosphor Scan {VERSION}")).tooltip_text("Check for updates").build();
        version.add_css_class("flat");
        version.add_css_class("by-line");
        dialogs::update_button(&version);
        foot.append(&version);
        let by = text(BYLINE, "by-line");
        by.set_hexpand(true);
        by.set_halign(gtk::Align::End);
        by.set_wrap(false);
        by.set_ellipsize(gtk::pango::EllipsizeMode::End);
        foot.append(&by);

        let bar = adw::ViewSwitcherBar::builder().stack(&stack).build();
        let all = adw::ToolbarView::new();
        all.add_top_bar(&header);
        all.set_content(Some(&stack));
        all.add_bottom_bar(&bar);
        all.add_bottom_bar(&foot);
        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(&all));
        win.set_content(Some(&toasts));
        let narrow = adw::Breakpoint::new(adw::BreakpointCondition::parse("max-width: 760sp").unwrap());
        narrow.add_setter(&split, "collapsed", Some(&true.to_value()));
        narrow.add_setter(&toggle, "visible", Some(&true.to_value()));
        narrow.add_setter(&bar, "reveal", Some(&true.to_value()));
        narrow.add_setter(&header, "show-title", Some(&false.to_value()));

        let w = Rc::new(Window {
            app: app.clone(),
            win,
            toasts,
            settings: RefCell::new(settings),
            themer,
            desk: RefCell::new(desk),
            reading: RefCell::default(),
            chosen: Cell::new(None),
            busy: Cell::new(false),
            looking: Cell::new(false),
            stop: RefCell::default(),
            devices: RefCell::default(),
            can: RefCell::default(),
            filling: Cell::new(false),
            drawn: RefCell::default(),
            stack,
            split,
            first,
            panel,
            scanner,
            feed,
            color,
            dpi,
            paper,
            note,
            firewall,
            progress,
            scan_button,
            stop_button,
            save_button,
            new_button,
            middle,
            view,
            tools,
            crop_tools,
            strip,
            strip_scroll,
            printers,
            actions: RefCell::default(),
        });
        // Narrow and nothing to show yet: start with the scanner, not an empty page.
        let x = Rc::downgrade(&w);
        narrow.connect_apply(move |_| {
            let x = x.clone();
            glib::idle_add_local_once(move || {
                if let Some(w) = x.upgrade().filter(|w| w.desk.borrow().pages.is_empty()) {
                    w.split.set_show_sidebar(true);
                }
            });
        });
        w.win.add_breakpoint(narrow);
        w.wire();
        w.printers.wire(&w);
        w.fill_options();
        let may = w.settings.borrow().may_look;
        w.first.set_visible(!may);
        w.panel.set_visible(may);
        if !w.desk.borrow().pages.is_empty() {
            w.say("These pages are from last time. They weren't saved yet.");
        }
        w.refresh();
        if may {
            w.look_for_scanners();
        }
        Ok(w)
    }

    fn wire(self: &Rc<Self>) {
        let act = |name: &str, keys: &[&str], f: fn(&Rc<Window>)| {
            let a = gio::SimpleAction::new(name, None);
            let w = Rc::downgrade(self);
            // With the crop frame up, only its own buttons count.
            let anywhere = ["close", "about", "keys", "settings", "stop", "pictures", "address"].contains(&name);
            let while_cropping = (anywhere && !["pictures", "address"].contains(&name)) || name.starts_with("crop");
            a.connect_activate(move |_, _| {
                // A shortcut pressed behind an open dialog would change pages unseen.
                let Some(w) = w.upgrade() else { return };
                let on_scan = w.stack.visible_child_name().as_deref() == Some("scan");
                if w.win.visible_dialog().is_none() && (while_cropping || !w.view.is_cropping()) && (anywhere || on_scan) {
                    f(&w);
                }
            });
            self.win.add_action(&a);
            self.app.set_accels_for_action(&format!("win.{name}"), keys);
            a
        };
        let slow = vec![
            act("scan", &["<Ctrl>Return", "<Ctrl>KP_Enter"], |w| w.scan()),
            act("look", &["F5"], |w| {
                w.settings.borrow_mut().may_look = true;
                w.settings.borrow().save();
                w.first.set_visible(false);
                w.panel.set_visible(true);
                w.look_for_scanners();
            }),
            act("pictures", &["<Ctrl>o"], dialogs::pictures),
            act("address", &[], dialogs::scanner_address),
            act("save", &["<Ctrl>s"], keep::open),
            act("new", &["<Ctrl>n"], |w| w.fresh()),
        ];
        act("stop", &[], |w| w.stop.borrow().now());
        act("left", &["<Ctrl><Shift>r"], |w| w.edit(|p| p.turn(false)));
        act("right", &["<Ctrl>r"], |w| w.edit(|p| p.turn(true)));
        act("earlier", &["<Alt>Left"], |w| w.shift(-1));
        act("later", &["<Alt>Right"], |w| w.shift(1));
        act("remove", &[], |w| w.remove());
        act("crop", &["<Ctrl>k"], |w| w.crop(true));
        act("crop-cancel", &[], |w| w.crop(false));
        act("crop-whole", &[], |w| {
            w.edit(|p| p.crop = None);
            w.crop(false);
        });
        act("crop-keep", &[], |w| {
            let part = w.view.part.get();
            let whole = part[2] > 0.995 && part[3] > 0.995;
            w.edit(|p| p.crop = (!whole).then_some(part));
            w.crop(false);
        });
        act("settings", &["<Ctrl>comma"], dialogs::settings);
        act("keys", &["<Ctrl>question"], dialogs::keys);
        act("about", &["F1"], dialogs::about);
        act("close", &["<Ctrl>w", "<Ctrl>q"], |w| w.win.close());
        *self.actions.borrow_mut() = slow;

        let w = Rc::downgrade(self);
        self.scanner.connect_selected_notify(move |_| {
            if let Some(w) = w.upgrade().filter(|w| !w.filling.get()) {
                w.chose_scanner();
            }
        });
        for row in [&self.feed, &self.color, &self.dpi, &self.paper] {
            let w = Rc::downgrade(self);
            row.connect_selected_notify(move |_| {
                if let Some(w) = w.upgrade().filter(|w| !w.filling.get()) {
                    w.keep_options();
                }
            });
        }

        // Only where the pages are, so Delete in a text field still deletes a letter.
        let k = gtk::EventControllerKey::new();
        let w = Rc::downgrade(self);
        k.connect_key_pressed(move |_, key, _, _| match (key, w.upgrade()) {
            (gdk::Key::Delete, Some(w)) => {
                w.remove();
                glib::Propagation::Stop
            }
            (gdk::Key::Escape, Some(w)) if w.view.is_cropping() => {
                w.crop(false);
                glib::Propagation::Stop
            }
            _ => glib::Propagation::Proceed,
        });
        self.middle.add_controller(k);

        let drop = gtk::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
        let w = Rc::downgrade(self);
        drop.connect_drop(move |_, v, _, _| {
            let (Some(w), Ok(l)) = (w.upgrade(), v.get::<gdk::FileList>()) else { return false };
            w.add_pictures(l.files().iter().filter_map(|f| f.path()).collect());
            true
        });
        self.middle.add_controller(drop);

        let w = Rc::downgrade(self);
        self.win.connect_close_request(move |_| {
            let Some(w) = w.upgrade() else { return glib::Propagation::Proceed };
            if w.busy.get() {
                w.say("Still working. Press Stop first, or wait a moment.");
                return glib::Propagation::Stop;
            }
            let (none, saved) = (w.desk.borrow().pages.is_empty(), w.desk.borrow().saved);
            if none || saved {
                w.desk.borrow_mut().clear();
                return glib::Propagation::Proceed;
            }
            dialogs::closing(&w);
            glib::Propagation::Stop
        });
        let w = Rc::downgrade(self);
        self.stack.connect_visible_child_name_notify(move |s| {
            let Some(w) = w.upgrade() else { return };
            let printers = s.visible_child_name().as_deref() == Some("printers");
            let pages = !printers && !w.desk.borrow().pages.is_empty();
            w.save_button.set_visible(pages);
            w.new_button.set_visible(pages);
            if printers {
                w.printers.first_look(&w);
            }
        });
    }

    pub fn say(&self, t: &str) {
        self.toasts.add_toast(adw::Toast::builder().title(glib::markup_escape_text(t)).timeout(7).build());
    }

    /// One slow thing at a time.
    pub fn set_busy(&self, on: bool) {
        self.busy.set(on);
        self.actions.borrow().iter().for_each(|a| a.set_enabled(!on));
        self.ready();
    }

    fn ready(&self) {
        // The action knows "busy"; the button also needs a scanner that answered.
        let free = !self.busy.get() && !self.looking.get();
        self.actions.borrow()[0].set_enabled(free && self.device().is_some() && !self.can.borrow().colors.is_empty());
        self.actions.borrow()[1].set_enabled(free);
        self.scanner.set_sensitive(free);
    }

    pub fn unstick(&self) {
        self.looking.set(false);
        self.progress.set_visible(false);
        self.stop_button.set_visible(false);
        self.scan_button.set_visible(true);
        self.set_busy(false);
        self.printers.unstick();
    }

    // Scanners

    fn device(&self) -> Option<Device> {
        self.devices.borrow().get(self.scanner.selected() as usize).cloned()
    }

    fn look_for_scanners(self: &Rc<Self>) {
        self.looking.set(true);
        self.ready();
        self.firewall.set_visible(false);
        self.note.set_label("Looking for scanners\u{2026}");
        let addresses = self.settings.borrow().addresses.clone();
        let w = self.clone();
        work(
            move || {
                let mut found = sane::devices();
                // Scanners added by address, if they're awake.
                let more: Vec<Device> = addresses.iter().filter_map(|a| sane::at_address(a).ok()).collect();
                match &mut found {
                    Ok(f) => f.extend(more),
                    Err(_) if !more.is_empty() => found = Ok(more),
                    Err(_) => {}
                }
                found
            },
            move |r| {
                w.looking.set(false);
                w.show_scanners(r);
            },
        );
    }

    fn show_scanners(self: &Rc<Self>, r: Result<Vec<Device>, String>) {
        let all = match r {
            Ok(a) => a,
            Err(e) => {
                self.note.set_label(&e);
                vec![]
            }
        };
        let none = all.is_empty();
        if none && self.note.label() == "Looking for scanners\u{2026}" {
            self.note.set_label("No scanner was found. Is it switched on, and on the same network?");
        }
        self.firewall.set_visible(none);
        self.filling.set(true);
        let names: Vec<&str> = all.iter().map(|d| d.name.as_str()).collect();
        self.scanner.set_model(Some(&gtk::StringList::new(&names)));
        let last = self.settings.borrow().scanner.clone();
        let at = all.iter().position(|d| d.id == last || d.name == last).unwrap_or(0);
        *self.devices.borrow_mut() = all;
        if !none {
            self.scanner.set_selected(at as u32);
        }
        self.filling.set(false);
        *self.can.borrow_mut() = Can::default();
        self.ready();
        if !none {
            self.chose_scanner();
        }
    }

    pub fn add_scanner(self: &Rc<Self>, d: Device) {
        self.stack.set_visible_child_name("scan");
        self.first.set_visible(false);
        self.panel.set_visible(true);
        self.settings.borrow_mut().scanner = d.id.clone();
        let mut all = self.devices.borrow().clone();
        all.retain(|x| x.id != d.id);
        all.push(d);
        self.note.set_label("");
        self.show_scanners(Ok(all));
    }

    fn chose_scanner(self: &Rc<Self>) {
        let Some(d) = self.device() else { return };
        *self.can.borrow_mut() = Can::default();
        self.ready();
        self.note.set_label("Asking the scanner what it can do\u{2026}");
        // Network names in ids can change; the name is what the person recognizes.
        self.settings.borrow_mut().scanner = d.name.clone();
        self.settings.borrow().save();
        let w = self.clone();
        let id = d.id.clone();
        work(
            move || sane::abilities(&id),
            move |r| {
                // Another one was chosen in the meantime.
                if w.device().as_ref() != Some(&d) {
                    return;
                }
                match r {
                    Ok(c) => {
                        // SANE has scanners without settings; they still scan.
                        let c = if c.colors.is_empty() { Can { colors: vec![(Color::Color, String::new())], ..c } } else { c };
                        *w.can.borrow_mut() = c;
                        w.note.set_label(if d.driverless { "Works without a driver." } else { "" });
                        w.fill_options();
                    }
                    Err(e) => w.note.set_label(&e),
                }
                w.ready();
            },
        );
    }

    /// Show what this scanner offers, with last time's choices where they still fit.
    fn fill_options(&self) {
        self.filling.set(true);
        let c = self.can.borrow();
        let s = self.settings.borrow();
        let fill = |row: &adw::ComboRow, names: Vec<String>, at: usize| {
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            row.set_visible(names.len() > 1);
            row.set_model(Some(&gtk::StringList::new(&names)));
            if !names.is_empty() {
                row.set_selected(at.min(names.len() - 1) as u32);
            }
        };
        fill(
            &self.feed,
            c.feeds.iter().map(|f| feed_words(f.0).1.into()).collect(),
            c.feeds.iter().position(|f| feed_words(f.0).0 == s.feed).unwrap_or(0),
        );
        fill(&self.color, c.colors.iter().map(|x| words(x.0).into()).collect(), c.colors.iter().position(|x| color_key(x.0) == s.color).unwrap_or(0));
        let near = sane::nearest(&c.dpi, s.dpi);
        let about = |d: &u32| match d {
            0..=150 => format!("{d} dpi, quick look"),
            300 => "300 dpi, best for text".into(),
            600 => "600 dpi, for photos".into(),
            1200.. => format!("{d} dpi, very slow"),
            _ => format!("{d} dpi"),
        };
        fill(&self.dpi, c.dpi.iter().map(about).collect(), c.dpi.iter().position(|d| Some(*d) == near).unwrap_or(0));
        let papers = if c.area.is_some() { sane::PAPERS.iter().map(|p| p.1.into()).collect() } else { vec![] };
        fill(&self.paper, papers, sane::PAPERS.iter().position(|p| p.0 == s.paper).unwrap_or(0));
        self.filling.set(false);
    }

    fn keep_options(&self) {
        let c = self.can.borrow();
        let mut s = self.settings.borrow_mut();
        if let Some(f) = c.feeds.get(self.feed.selected() as usize) {
            s.feed = feed_words(f.0).0.into();
        }
        if let Some(x) = c.colors.get(self.color.selected() as usize) {
            s.color = color_key(x.0).into();
        }
        if let Some(d) = c.dpi.get(self.dpi.selected() as usize) {
            s.dpi = *d;
        }
        if let Some(p) = sane::PAPERS.get(self.paper.selected() as usize).filter(|_| c.area.is_some()) {
            s.paper = p.0.into();
        }
        s.save();
    }

    fn scan(self: &Rc<Self>) {
        let Some(d) = self.device().filter(|_| !self.busy.get()) else { return };
        self.crop(false);
        self.after_saving();
        let c = self.can.borrow().clone();
        let dpi = c.dpi.get(self.dpi.selected() as usize).copied();
        let paper = sane::PAPERS.get(self.paper.selected() as usize).map_or("whole", |p| p.0);
        let job = Job {
            device: d.id,
            dpi,
            color: c.colors.get(self.color.selected() as usize).map(|x| x.1.clone()).filter(|x| !x.is_empty()),
            feed: c.feeds.get(self.feed.selected() as usize).cloned(),
            size: size(paper, c.area),
        };
        let stop = Stop::default();
        *self.stop.borrow_mut() = stop.clone();
        self.set_busy(true);
        self.progress.set_fraction(0.0);
        self.progress.set_text(Some("Waking the scanner\u{2026}"));
        self.progress.set_visible(true);
        self.scan_button.set_visible(false);
        self.stop_button.set_visible(true);
        self.note.set_label("");
        // A folder for this scan alone, so page numbers can't clash.
        let dir = self.desk.borrow().dir.join(format!("scan-{}", glib::real_time()));
        if let Err(e) = std::fs::create_dir_all(&dir) {
            self.unstick();
            self.say(&format!("There's no room for the scan: {e}"));
            return;
        }
        let (w, d2) = (self.clone(), dir.clone());
        let last = std::sync::atomic::AtomicU32::new(u32::MAX);
        work(
            move || {
                sane::scan(&job, &d2, &stop, |n| match n {
                    News::Progress(p) => {
                        let percent = (p * 100.0) as u32;
                        if last.swap(percent, std::sync::atomic::Ordering::Relaxed) != percent {
                            with_window(move |w| {
                                w.progress.set_fraction(p);
                                w.progress.set_text(Some("Scanning\u{2026}"));
                            });
                        }
                    }
                    News::Page(f) => with_window(move |w| {
                        let r = w.desk.borrow_mut().add_scan(&f, dpi);
                        match r {
                            Ok(id) => {
                                w.chosen.set(Some(id));
                                w.show_scan();
                                w.refresh();
                            }
                            Err(e) => w.say(&e),
                        }
                    }),
                })
            },
            move |r| {
                // After the pages that are still on their way here.
                glib::idle_add_local_full(glib::Priority::LOW, move || {
                    let _ = std::fs::remove_dir_all(&dir);
                    w.unstick();
                    if let Err(e) = &r {
                        w.note.set_label(e);
                        w.say(e);
                    }
                    glib::ControlFlow::Break
                });
            },
        );
    }

    // Pages

    pub fn add_pictures(self: &Rc<Self>, files: Vec<PathBuf>) {
        if files.is_empty() {
            return;
        }
        if self.busy.get() {
            self.say("One thing at a time: wait until the scan is done, then add them.");
            return;
        }
        self.crop(false);
        self.after_saving();
        self.set_busy(true);
        self.middle.set_visible_child_name("pages");
        self.show_scan();
        let dir = self.desk.borrow().dir.clone();
        let w = self.clone();
        work(
            move || files.iter().map(|f| import(f, &dir)).collect::<Vec<_>>(),
            move |all| {
                for r in all {
                    let r = r.and_then(|f| w.desk.borrow_mut().add_import(&f));
                    match r {
                        Ok(id) => w.chosen.set(Some(id)),
                        Err(e) => w.say(&e),
                    }
                }
                w.set_busy(false);
                w.refresh();
            },
        );
    }

    /// Saved pages are finished: the next scan is a new document.
    fn after_saving(self: &Rc<Self>) {
        if self.desk.borrow().saved {
            self.desk.borrow_mut().clear();
            self.refresh();
        }
    }

    fn fresh(self: &Rc<Self>) {
        if self.desk.borrow().saved || self.desk.borrow().pages.is_empty() {
            self.desk.borrow_mut().clear();
            self.refresh();
        } else {
            dialogs::fresh(self);
        }
    }

    pub fn clear(self: &Rc<Self>) {
        self.crop(false);
        self.desk.borrow_mut().clear();
        self.refresh();
    }

    fn at(&self) -> Option<usize> {
        let id = self.chosen.get()?;
        self.desk.borrow().pages.iter().position(|p| p.id == id)
    }

    fn edit(self: &Rc<Self>, f: impl FnOnce(&mut Page)) {
        let Some(i) = self.at() else { return };
        {
            let mut d = self.desk.borrow_mut();
            f(&mut d.pages[i]);
            d.changed();
        }
        self.refresh();
    }

    fn shift(self: &Rc<Self>, by: isize) {
        let Some(i) = self.at() else { return };
        let to = i as isize + by;
        if to >= 0 && (to as usize) < self.desk.borrow().pages.len() {
            self.put(i, to as usize);
        }
    }

    fn put(self: &Rc<Self>, from: usize, to: usize) {
        {
            let mut d = self.desk.borrow_mut();
            let p = d.pages.remove(from);
            let to = to.min(d.pages.len());
            d.pages.insert(to, p);
            d.changed();
        }
        self.refresh();
    }

    fn remove(self: &Rc<Self>) {
        let Some(i) = self.at().filter(|_| !self.view.is_cropping()) else { return };
        let p = {
            let mut d = self.desk.borrow_mut();
            let p = d.pages.remove(i);
            d.changed();
            let next = d.pages.get(i).or(d.pages.last()).map(|p| p.id);
            self.chosen.set(next);
            p
        };
        self.refresh();
        // The picture stays until the pages are cleared, so this can be taken back.
        let t = adw::Toast::builder().title("Page removed").button_label("Undo").priority(adw::ToastPriority::High).timeout(8).build();
        let w = Rc::downgrade(self);
        t.connect_button_clicked(move |_| {
            let Some(w) = w.upgrade() else { return };
            if !w.desk.borrow().path(&p).is_file() {
                return;
            }
            {
                let mut d = w.desk.borrow_mut();
                let i = i.min(d.pages.len());
                d.pages.insert(i, p.clone());
                d.changed();
            }
            w.chosen.set(Some(p.id));
            w.refresh();
        });
        self.toasts.add_toast(t);
    }

    fn crop(self: &Rc<Self>, on: bool) {
        let page = self.at().map(|i| self.desk.borrow().pages[i].clone());
        let on = on && page.is_some();
        if on == self.view.is_cropping() {
            return;
        }
        self.view.cropping(page.filter(|_| on).map(|p| p.crop.unwrap_or([0.05, 0.05, 0.9, 0.9])));
        self.tools.set_visible(!on);
        self.crop_tools.set_visible(on);
        self.strip_scroll.set_sensitive(!on);
        self.save_button.set_sensitive(!on);
        if !on {
            // The frame had the keyboard; the page takes it back.
            if let Some(b) = self.at().and_then(|i| self.strip.observe_children().item(i as u32)).and_downcast::<gtk::Button>() {
                b.grab_focus();
            }
        }
        self.draw();
    }

    /// Show the desk as it is now.
    pub fn refresh(self: &Rc<Self>) {
        let pages = self.desk.borrow().pages.clone();
        if self.at().is_none() {
            self.chosen.set(pages.last().map(|p| p.id));
        }
        let any = !pages.is_empty();
        self.middle.set_visible_child_name(if any { "pages" } else { "empty" });
        let here = self.stack.visible_child_name().as_deref() != Some("printers");
        self.save_button.set_visible(any && here);
        self.new_button.set_visible(any && here);
        self.drawn.borrow_mut().retain(|d| pages.iter().any(|p| p.id == d.0));
        // The strip is made again; without this the keyboard would end up in the footer.
        let here = gtk::prelude::GtkWindowExt::focus(&self.win).is_some_and(|f| f.is_ancestor(&self.middle) && !f.is_ancestor(&self.tools));
        while let Some(c) = self.strip.first_child() {
            self.strip.remove(&c);
        }
        for (i, p) in pages.iter().enumerate() {
            let b = self.small(i, pages.len(), p);
            self.strip.append(&b);
            if here && self.chosen.get() == Some(p.id) && !self.view.is_cropping() {
                b.grab_focus();
            }
        }
        self.draw();
    }

    fn small(self: &Rc<Self>, i: usize, of: usize, p: &Page) -> gtk::Button {
        let pic = gtk::Picture::builder().width_request(72).height_request(92).content_fit(gtk::ContentFit::Contain).can_shrink(true).build();
        let b = gtk::Box::new(gtk::Orientation::Vertical, 4);
        b.append(&pic);
        b.append(&gtk::Label::builder().label((i + 1).to_string()).css_classes(["by-line"]).build());
        let button = gtk::Button::builder().child(&b).tooltip_text("Drag to another place to change the order").build();
        button.update_property(&[gtk::accessible::Property::Label(&format!("Page {} of {of}", i + 1))]);
        button.add_css_class("flat");
        button.add_css_class("page");
        if self.chosen.get() == Some(p.id) {
            button.add_css_class("chosen");
        }
        let (w, id) = (Rc::downgrade(self), p.id);
        button.connect_clicked(move |_| {
            if let Some(w) = w.upgrade() {
                w.chosen.set(Some(id));
                w.refresh();
            }
        });
        let from =
            gtk::DragSource::builder().actions(gdk::DragAction::MOVE).content(&gdk::ContentProvider::for_value(&(i as u32).to_value())).build();
        let pic2 = pic.clone();
        from.connect_drag_begin(move |s, _| s.set_icon(pic2.paintable().as_ref(), 20, 20));
        button.add_controller(from);
        let to = gtk::DropTarget::new(u32::static_type(), gdk::DragAction::MOVE);
        let w = Rc::downgrade(self);
        to.connect_drop(move |_, v, _, _| {
            let (Some(w), Ok(from)) = (w.upgrade(), v.get::<u32>()) else { return false };
            // The strip is made again, and this widget with it, so not during the drop.
            glib::idle_add_local_once(move || {
                if (from as usize) < w.desk.borrow().pages.len() && from as usize != i {
                    w.put(from as usize, i);
                }
            });
            true
        });
        button.add_controller(to);
        self.paint(p, false, 200, move |t| pic.set_paintable(Some(t)));
        button
    }

    fn draw(self: &Rc<Self>) {
        let Some(i) = self.at() else {
            self.view.show(None);
            return;
        };
        let p = self.desk.borrow().pages[i].clone();
        let whole = self.view.is_cropping();
        let (w, id) = (Rc::downgrade(self), p.id);
        let want = look(&p, whole, 1600);
        self.paint(&p, whole, 1600, move |t| {
            let Some(w) = w.upgrade() else { return };
            // Drawing takes a moment; by then another page may be up, or this one turned.
            let still = w.at().map(|i| w.desk.borrow().pages[i].clone()).is_some_and(|p| p.id == id && look(&p, w.view.is_cropping(), 1600) == want);
            if still {
                w.view.show(Some(t));
            }
        });
    }

    fn paint(self: &Rc<Self>, p: &Page, whole: bool, side: u32, done: impl FnOnce(&gdk::Texture) + 'static) {
        let l = look(p, whole, side);
        let have = self.drawn.borrow().iter().find(|d| d.0 == p.id && d.1 == l).map(|d| d.2.clone());
        if let Some(t) = have {
            return done(&t);
        }
        let (file, p, w) = (self.desk.borrow().path(p), p.clone(), Rc::downgrade(self));
        let id = p.id;
        work(
            move || preview(&file, &p, whole, side).map(|i| raw(&i)),
            move |r| {
                let Some(w) = w.upgrade() else { return };
                match r {
                    Ok(r) => {
                        let t = texture(r);
                        done(&t);
                        let mut d = w.drawn.borrow_mut();
                        d.push((id, l, t));
                        // Big ones are 10 MB each; keep a few.
                        while d.iter().filter(|x| x.1.ends_with(" 1600")).count() > 6 {
                            let i = d.iter().position(|x| x.1.ends_with(" 1600")).unwrap();
                            d.remove(i);
                        }
                    }
                    // Gone because it was just cleared: nothing to say.
                    Err(e) if w.desk.borrow().pages.iter().any(|p| p.id == id) => w.say(&e),
                    Err(_) => {}
                }
            },
        );
    }

    /// For the narrow window: put the settings away once pages are there.
    pub fn show_scan(&self) {
        self.stack.set_visible_child_name("scan");
        if self.split.is_collapsed() {
            self.split.set_show_sidebar(false);
        }
    }
}
