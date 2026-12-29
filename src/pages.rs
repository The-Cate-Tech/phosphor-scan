// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! The pages on the desk. The scan itself is never changed: turning and cropping are
//! notes beside it, applied when the page is shown or saved.

use crate::settings::write;
use image::{codecs::jpeg, DynamicImage, ImageDecoder, ImageReader};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

/// Left, top, width and height, each 0 to 1 of the page as it's shown.
pub type Part = [f64; 4];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Page {
    pub id: u64,
    /// File name inside the pages folder.
    pub file: String,
    /// Quarter turns to the right.
    pub turns: u8,
    pub crop: Option<Part>,
    pub dpi: f64,
    /// One bit per dot: saved as such, which is small and sharp.
    pub black: bool,
}

impl Page {
    pub fn turn(&mut self, right: bool) {
        self.turns = (self.turns + if right { 1 } else { 3 }) % 4;
        self.crop = self.crop.map(|[x, y, w, h]| if right { [1.0 - y - h, x, h, w] } else { [y, 1.0 - x - w, h, w] });
    }
}

pub struct Desk {
    pub dir: PathBuf,
    pub pages: Vec<Page>,
    /// Goes up with every change, so an old reading isn't used for new pages.
    pub version: u64,
    pub saved: bool,
}

#[derive(Serialize, Deserialize, Default)]
struct Kept {
    saved: bool,
    pages: Vec<Page>,
}

impl Desk {
    /// Open the folder, with whatever was left there.
    pub fn open(dir: PathBuf) -> Result<Desk, String> {
        use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&dir).map_err(|e| format!("{} can't be made: {e}", dir.display()))?;
        let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
        let kept: Kept = std::fs::read_to_string(dir.join("pages.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let mut d = Desk { dir, pages: vec![], version: 1, saved: false };
        // Pages that were already saved are finished with.
        if !kept.saved {
            d.pages = kept.pages.into_iter().filter(|p| !p.file.contains('/') && d.dir.join(&p.file).is_file()).collect();
        }
        d.sweep();
        Ok(d)
    }

    /// Delete pictures that no page uses.
    pub fn sweep(&self) {
        for e in std::fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            let ours = n.starts_with("page-") || n.starts_with("scan-") || n.starts_with("read-");
            if ours && !self.pages.iter().any(|p| p.file == n) {
                let _ = if e.path().is_dir() { std::fs::remove_dir_all(e.path()) } else { std::fs::remove_file(e.path()) };
            }
        }
    }

    pub fn path(&self, p: &Page) -> PathBuf {
        self.dir.join(&p.file)
    }

    pub fn changed(&mut self) {
        self.version += 1;
        self.saved = false;
        self.note();
    }

    pub fn note(&self) {
        let k = Kept { saved: self.saved, pages: self.pages.clone() };
        let _ = write(&self.dir.join("pages.json"), &serde_json::to_string(&k).unwrap_or_default());
    }

    fn id(&self) -> u64 {
        // Not the highest page + 1: a deleted page can still come back with Undo.
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_micros() as u64);
        t.max(self.pages.iter().map(|p| p.id + 1).max().unwrap_or(0))
    }

    /// Take over a picture that the scanner made.
    pub fn add_scan(&mut self, from: &Path, dpi: Option<u32>) -> Result<u64, String> {
        let (w, h, black) = facts(from)?;
        let id = self.id();
        let file = format!("page-{id}.png");
        std::fs::rename(from, self.dir.join(&file)).map_err(|e| format!("The page can't be kept: {e}"))?;
        self.pages.push(Page { id, file, turns: 0, crop: None, dpi: dpi.map_or_else(|| guess(w, h), f64::from), black });
        self.changed();
        Ok(id)
    }

    /// Take over a picture made by `import`, which is slow and so runs elsewhere.
    pub fn add_import(&mut self, from: &Path) -> Result<u64, String> {
        self.add_scan(from, None)
    }

    pub fn clear(&mut self) {
        self.pages.clear();
        self.changed();
        self.sweep();
    }
}

/// Pages of a terminal scan that was stopped with Ctrl+C don't stay on the disk.
pub fn sweep_terminals(beside: &Path) {
    for e in beside.parent().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        let pid = n.strip_prefix("terminal-").and_then(|p| p.parse::<i32>().ok()).filter(|p| *p > 0);
        if pid.is_some_and(|p| !Path::new(&format!("/proc/{p}")).exists()) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// A photo has no real size, so call it one sheet of paper: 11 inches on the long side.
fn guess(w: u32, h: u32) -> f64 {
    (f64::from(w.max(h)) / 11.0).clamp(30.0, 2400.0)
}

fn facts(p: &Path) -> Result<(u32, u32, bool), String> {
    let bad = |e: &dyn std::fmt::Display| format!("The scanner's picture can't be read: {e}");
    let f = File::open(p).map_err(|e| bad(&e))?;
    let r = png::Decoder::new(BufReader::new(f)).read_info().map_err(|e| bad(&e))?;
    let i = r.info();
    Ok((i.width, i.height, i.bit_depth == png::BitDepth::One))
}

/// Read a JPG or PNG, the right way up, and write it as a page into `dir`.
pub fn import(from: &Path, dir: &Path) -> Result<PathBuf, String> {
    let name = from.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let bad = |e: String| format!("{name} can't be added: {e}");
    let r = ImageReader::open(from)
        .and_then(ImageReader::with_guessed_format)
        .map_err(|e| bad(if e.kind() == std::io::ErrorKind::NotFound { "it isn't there".into() } else { e.to_string() }))?;
    if r.format().is_none() {
        return Err(bad("only JPG and PNG pictures work here. Phosphor Convert can turn others into those".into()));
    }
    let mut d = r.into_decoder().map_err(|e| bad(e.to_string()))?;
    let turn = d.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut i = DynamicImage::from_decoder(d).map_err(|e| bad(e.to_string()))?;
    i.apply_orientation(turn);
    let i = flat(i);
    let to = dir.join(format!("scan-{}-{}.png", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    write_png(&i, guess(i.width(), i.height()), false, &to).map_err(bad)?;
    Ok(to)
}

static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Eight bits, gray or color, and white where it was see-through.
fn flat(i: DynamicImage) -> DynamicImage {
    if i.color().has_alpha() {
        let mut a = i.to_rgba8();
        for p in a.pixels_mut() {
            let k = u32::from(p[3]);
            for c in 0..3 {
                p[c] = ((u32::from(p[c]) * k + 255 * (255 - k)) / 255) as u8;
            }
        }
        return DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(a).to_rgb8());
    }
    if i.color().has_color() {
        DynamicImage::ImageRgb8(i.to_rgb8())
    } else {
        DynamicImage::ImageLuma8(i.to_luma8())
    }
}

/// The page as it should look. With `whole`, without the crop.
pub fn render(file: &Path, p: &Page, whole: bool) -> Result<DynamicImage, String> {
    let mut r = ImageReader::open(file).map_err(|e| format!("A page can't be opened: {e}"))?;
    // A big scan at 1200 dpi is over the library's usual limit, and it's our own file.
    r.no_limits();
    let i = flat(r.decode().map_err(|e| format!("A page can't be read: {e}"))?);
    let i = match p.turns % 4 {
        1 => i.rotate90(),
        2 => i.rotate180(),
        3 => i.rotate270(),
        _ => i,
    };
    let Some([x, y, w, h]) = p.crop.filter(|_| !whole) else { return Ok(i) };
    let (fw, fh) = (f64::from(i.width()), f64::from(i.height()));
    let (x, y) = ((x.clamp(0.0, 1.0) * fw).round() as u32, (y.clamp(0.0, 1.0) * fh).round() as u32);
    let (x, y) = (x.min(i.width() - 1), y.min(i.height() - 1));
    let (w, h) = (((w * fw).round() as u32).clamp(1, i.width() - x), ((h * fh).round() as u32).clamp(1, i.height() - y));
    Ok(i.crop_imm(x, y, w, h))
}

/// Something small enough to show, with the size it was made from.
pub fn preview(file: &Path, p: &Page, whole: bool, side: u32) -> Result<DynamicImage, String> {
    let i = render(file, p, whole)?;
    Ok(if i.width().max(i.height()) > side { i.thumbnail(side, side) } else { i })
}

pub fn write_jpg(i: &DynamicImage, dpi: f64, quality: u8, to: &Path) -> Result<(), String> {
    let f = File::create(to).map_err(|e| e.to_string())?;
    let mut w = BufWriter::new(f);
    let mut e = jpeg::JpegEncoder::new_with_quality(&mut w, quality);
    e.set_pixel_density(jpeg::PixelDensity::dpi(dpi.round().clamp(1.0, 65535.0) as u16));
    e.encode_image(i).map_err(|e| e.to_string())?;
    w.flush().map_err(|e| e.to_string())
}

pub fn write_png(i: &DynamicImage, dpi: f64, black: bool, to: &Path) -> Result<(), String> {
    let f = File::create(to).map_err(|e| e.to_string())?;
    let mut w = BufWriter::new(f);
    let mut e = png::Encoder::new(&mut w, i.width(), i.height());
    let per_metre = (dpi / 0.0254).round() as u32;
    e.set_pixel_dims(Some(png::PixelDimensions { xppu: per_metre, yppu: per_metre, unit: png::Unit::Meter }));
    let (kind, depth, data) = if black {
        (png::ColorType::Grayscale, png::BitDepth::One, bits(&i.to_luma8()))
    } else if i.color().has_color() {
        (png::ColorType::Rgb, png::BitDepth::Eight, i.to_rgb8().into_raw())
    } else {
        (png::ColorType::Grayscale, png::BitDepth::Eight, i.to_luma8().into_raw())
    };
    e.set_color(kind);
    e.set_depth(depth);
    e.set_compression(png::Compression::Fast);
    let mut h = e.write_header().map_err(|e| e.to_string())?;
    h.write_image_data(&data).map_err(|e| e.to_string())?;
    h.finish().map_err(|e| e.to_string())?;
    w.flush().map_err(|e| e.to_string())
}

fn bits(i: &image::GrayImage) -> Vec<u8> {
    let line = (i.width() as usize).div_ceil(8);
    let mut out = vec![0u8; line * i.height() as usize];
    for (x, y, p) in i.enumerate_pixels() {
        if p[0] > 127 {
            out[y as usize * line + x as usize / 8] |= 0x80 >> (x % 8);
        }
    }
    out
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use image::{Rgb, RgbImage};

    pub fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("phosphor-scan-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// 40 x 20, red in the top left corner.
    fn sample(to: &Path) {
        let i = RgbImage::from_fn(40, 20, |x, y| if x < 10 && y < 10 { Rgb([255, 0, 0]) } else { Rgb([0, 0, 255]) });
        write_png(&DynamicImage::ImageRgb8(i), 100.0, false, to).unwrap();
    }

    #[test]
    fn a_turned_crop_keeps_showing_the_same_thing() {
        let d = folder("turn");
        let f = d.join("a.png");
        sample(&f);
        let mut p = Page { id: 1, file: "a.png".into(), turns: 0, crop: Some([0.0, 0.0, 0.25, 0.5]), dpi: 100.0, black: false };
        for step in 0..9 {
            let i = render(&f, &p, false).unwrap().to_rgb8();
            assert_eq!(i.dimensions(), (10, 10), "{step}");
            assert!(i.pixels().all(|c| c[0] == 255), "{step}");
            p.turn(step < 4);
        }
        assert_eq!(render(&f, &Page { turns: 1, ..p.clone() }, true).unwrap().width(), 20);
        // Nonsense from a damaged file must not crash.
        p.crop = Some([2.0, -1.0, 9.0, 0.0]);
        assert!(render(&f, &p, false).is_ok());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn pages_survive_a_crash_but_not_a_save() {
        let d = folder("desk");
        let mut k = Desk::open(d.join("pages")).unwrap();
        for _ in 0..2 {
            sample(&d.join("in.png"));
            k.add_scan(&d.join("in.png"), Some(300)).unwrap();
        }
        std::fs::write(k.dir.join("page-stray.png"), "x").unwrap();
        let again = Desk::open(d.join("pages")).unwrap();
        assert_eq!(again.pages, k.pages);
        assert!(k.pages[0].id != k.pages[1].id && !k.dir.join("page-stray.png").exists());
        k.saved = true;
        k.note();
        assert!(Desk::open(d.join("pages")).unwrap().pages.is_empty());
        assert_eq!(std::fs::read_dir(&k.dir).unwrap().count(), 1, "the pictures are gone too");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_stopped_terminal_scan_is_cleaned_up() {
        let d = folder("term");
        let mine = d.join(format!("terminal-{}", std::process::id()));
        for f in [&d.join("terminal-999999999"), &mine, &d.join("terminal-x"), &d.join("pages")] {
            std::fs::create_dir(f).unwrap();
        }
        sweep_terminals(&d.join("pages"));
        assert!(!d.join("terminal-999999999").exists() && mine.exists() && d.join("terminal-x").exists());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn black_and_white_stays_one_bit() {
        let d = folder("bw");
        let g = image::GrayImage::from_fn(17, 3, |x, _| image::Luma([if x % 2 == 0 { 255 } else { 0 }]));
        write_png(&DynamicImage::ImageLuma8(g.clone()), 300.0, true, &d.join("b.png")).unwrap();
        assert_eq!(facts(&d.join("b.png")).unwrap(), (17, 3, true));
        let p = Page { id: 1, file: "b.png".into(), turns: 0, crop: None, dpi: 300.0, black: true };
        assert_eq!(render(&d.join("b.png"), &p, false).unwrap().to_luma8(), g);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn see_through_becomes_white() {
        let d = folder("alpha");
        DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(5, 5, image::Rgba([0, 0, 0, 0]))).save(d.join("a.png")).unwrap();
        let p = import(&d.join("a.png"), &d).unwrap();
        assert!(image::open(p).unwrap().to_rgb8().pixels().all(|p| p.0 == [255; 3]));
        std::fs::write(d.join("no.txt"), "hello").unwrap();
        assert!(import(&d.join("no.txt"), &d).unwrap_err().contains("only JPG and PNG"));
        std::fs::remove_dir_all(d).unwrap();
    }
}
