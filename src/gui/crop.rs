// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! The page in the middle, and the frame for cropping it.

use adw::prelude::*;
use gtk::{gdk, glib};
use phosphor_scan::pages::Part;
use std::cell::Cell;
use std::rc::Rc;

const LEFT: u8 = 1;
const TOP: u8 = 2;
const RIGHT: u8 = 4;
const BOTTOM: u8 = 8;
const MOVE: u8 = 16;
/// Smallest part, as a share of the page.
const LEAST: f64 = 0.03;

pub struct View {
    pub widget: gtk::Overlay,
    picture: gtk::Picture,
    frame: gtk::DrawingArea,
    pub part: Rc<Cell<Part>>,
    size: Rc<Cell<(f64, f64)>>,
}

/// Where the picture is inside its widget: left, top, width, height.
fn place(area: (f64, f64), pic: (f64, f64)) -> (f64, f64, f64, f64) {
    let k = (area.0 / pic.0.max(1.0)).min(area.1 / pic.1.max(1.0));
    let (w, h) = (pic.0 * k, pic.1 * k);
    ((area.0 - w) / 2.0, (area.1 - h) / 2.0, w, h)
}

/// What a click at x, y takes hold of. Everything is in pixels.
fn grip(x: f64, y: f64, (l, t, r, b): (f64, f64, f64, f64)) -> u8 {
    let near = |a: f64, b: f64| (a - b).abs() < 14.0;
    let (in_x, in_y) = (x > l - 14.0 && x < r + 14.0, y > t - 14.0 && y < b + 14.0);
    let mut g = 0;
    if in_y && near(x, l) {
        g |= LEFT;
    } else if in_y && near(x, r) {
        g |= RIGHT;
    }
    if in_x && near(y, t) {
        g |= TOP;
    } else if in_x && near(y, b) {
        g |= BOTTOM;
    }
    if g == 0 && x > l && x < r && y > t && y < b {
        g = MOVE;
    }
    g
}

/// The frame after dragging by dx, dy (shares of the page).
fn drag([x, y, w, h]: Part, g: u8, dx: f64, dy: f64) -> Part {
    if g == MOVE {
        return [(x + dx).clamp(0.0, 1.0 - w), (y + dy).clamp(0.0, 1.0 - h), w, h];
    }
    let (mut l, mut t, mut r, mut b) = (x, y, x + w, y + h);
    if g & LEFT != 0 {
        l = (l + dx).clamp(0.0, r - LEAST);
    }
    if g & RIGHT != 0 {
        r = (r + dx).clamp(l + LEAST, 1.0);
    }
    if g & TOP != 0 {
        t = (t + dy).clamp(0.0, b - LEAST);
    }
    if g & BOTTOM != 0 {
        b = (b + dy).clamp(t + LEAST, 1.0);
    }
    [l, t, r - l, b - t]
}

impl View {
    pub fn new() -> View {
        let picture = gtk::Picture::builder().content_fit(gtk::ContentFit::Contain).can_shrink(true).hexpand(true).vexpand(true).build();
        let frame = gtk::DrawingArea::builder().visible(false).focusable(true).build();
        frame.update_property(&[gtk::accessible::Property::Label(
            "The part of the page to keep. Arrow keys move it, Shift and arrows change its size.",
        )]);
        let widget = gtk::Overlay::builder().child(&picture).build();
        widget.add_overlay(&frame);
        let v = View { widget, picture, frame, part: Rc::new(Cell::new([0.0, 0.0, 1.0, 1.0])), size: Rc::new(Cell::new((1.0, 1.0))) };
        v.wire();
        v
    }

    fn wire(&self) {
        let (part, size) = (self.part.clone(), self.size.clone());
        self.frame.set_draw_func(move |_, c, w, h| {
            let (w, h) = (f64::from(w), f64::from(h));
            let (px, py, pw, ph) = place((w, h), size.get());
            let [x, y, pw2, ph2] = part.get();
            let (l, t, fw, fh) = (px + x * pw, py + y * ph, pw2 * pw, ph2 * ph);
            // Darken what goes away.
            c.set_source_rgba(0.0, 0.0, 0.0, 0.6);
            c.set_fill_rule(gtk::cairo::FillRule::EvenOdd);
            c.rectangle(px, py, pw, ph);
            c.rectangle(l, t, fw, fh);
            let _ = c.fill();
            c.set_source_rgb(0.29, 0.87, 0.50);
            c.set_line_width(2.0);
            c.rectangle(l, t, fw, fh);
            let _ = c.stroke();
            for (gx, gy) in [(l, t), (l + fw, t), (l, t + fh), (l + fw, t + fh)] {
                c.rectangle(gx - 5.0, gy - 5.0, 10.0, 10.0);
            }
            let _ = c.fill();
        });

        let g = gtk::GestureDrag::new();
        let held: Rc<Cell<(u8, Part)>> = Rc::new(Cell::new((0, [0.0; 4])));
        let (part, size, hold, f) = (self.part.clone(), self.size.clone(), held.clone(), self.frame.clone());
        g.connect_drag_begin(move |_, x, y| {
            f.grab_focus();
            let (px, py, pw, ph) = place((f64::from(f.width()), f64::from(f.height())), size.get());
            let [a, b, w, h] = part.get();
            hold.set((grip(x, y, (px + a * pw, py + b * ph, px + (a + w) * pw, py + (b + h) * ph)), part.get()));
        });
        let (part, size, f) = (self.part.clone(), self.size.clone(), self.frame.clone());
        g.connect_drag_update(move |_, dx, dy| {
            let (g, from) = held.get();
            if g != 0 {
                let (_, _, pw, ph) = place((f64::from(f.width()), f64::from(f.height())), size.get());
                part.set(drag(from, g, dx / pw.max(1.0), dy / ph.max(1.0)));
                f.queue_draw();
            }
        });
        self.frame.add_controller(g);

        let k = gtk::EventControllerKey::new();
        let (part, f) = (self.part.clone(), self.frame.clone());
        k.connect_key_pressed(move |_, key, _, mods| {
            let (dx, dy) = match key {
                gdk::Key::Left => (-0.01, 0.0),
                gdk::Key::Right => (0.01, 0.0),
                gdk::Key::Up => (0.0, -0.01),
                gdk::Key::Down => (0.0, 0.01),
                _ => return glib::Propagation::Proceed,
            };
            let g = if mods.contains(gdk::ModifierType::SHIFT_MASK) { RIGHT | BOTTOM } else { MOVE };
            part.set(drag(part.get(), g, dx, dy));
            f.queue_draw();
            glib::Propagation::Stop
        });
        self.frame.add_controller(k);
    }

    pub fn show(&self, t: Option<&gdk::Texture>) {
        self.size.set(t.map_or((1.0, 1.0), |t| (f64::from(t.width()), f64::from(t.height()))));
        self.picture.set_paintable(t);
        self.frame.queue_draw();
    }

    pub fn cropping(&self, on: Option<Part>) {
        if let Some(p) = on {
            self.part.set(p);
        }
        self.frame.set_visible(on.is_some());
        if on.is_some() {
            self.frame.grab_focus();
        }
    }

    pub fn is_cropping(&self) -> bool {
        self.frame.is_visible()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_frame_stays_on_the_page() {
        let p = [0.2, 0.2, 0.5, 0.5];
        assert_eq!(drag(p, MOVE, 9.0, -9.0), [0.5, 0.0, 0.5, 0.5]);
        let [x, y, w, h] = drag(p, LEFT | TOP, 5.0, -5.0);
        assert!(x < 0.7 && w >= LEAST - 1e-9 && y == 0.0 && (h - 0.7).abs() < 1e-9);
        let wide = drag(p, RIGHT, 5.0, 0.0);
        assert!(wide.iter().zip([0.2, 0.2, 0.8, 0.5]).all(|(a, b)| (a - b).abs() < 1e-9), "{wide:?}");
        let r = (100.0, 100.0, 300.0, 300.0);
        assert_eq!([grip(101.0, 99.0, r), grip(300.0, 200.0, r), grip(200.0, 200.0, r), grip(10.0, 200.0, r)], [LEFT | TOP, RIGHT, MOVE, 0]);
        assert_eq!(place((200.0, 100.0), (50.0, 50.0)), (50.0, 0.0, 100.0, 100.0));
    }
}
