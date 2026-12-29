// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Saving. Never over a file that's already there, and never half a file.

use crate::naming::tidy;
use crate::ocr::{sheet, Reading};
use crate::pages::{render, write_jpg, write_png, Page};
use crate::pdf;
use std::fs::OpenOptions;
use std::path::{Path, PathBuf};

pub const FORMATS: [(&str, &str); 4] = [
    ("pdf", "PDF with text you can search"),
    ("pdf-pictures", "PDF with pictures only"),
    ("jpg", "JPG pictures, one per page"),
    ("png", "PNG pictures, one per page"),
];

/// Save into `folder`. `reading` is needed for "pdf". Gives back what was written.
pub fn save(
    pages: &[(PathBuf, Page)],
    reading: Option<&Reading>,
    folder: &Path,
    name: &str,
    format: &str,
    work: &Path,
) -> Result<Vec<PathBuf>, String> {
    if pages.is_empty() {
        return Err("There are no pages.".into());
    }
    std::fs::create_dir_all(folder).map_err(|e| format!("{} can't be used: {e}", folder.display()))?;
    std::fs::create_dir_all(work).map_err(|e| e.to_string())?;
    let name = name.trim();
    let name = tidy(name.strip_suffix(".pdf").or(name.strip_suffix(".jpg")).or(name.strip_suffix(".png")).unwrap_or(name));
    match format {
        "pdf" => {
            let r = reading.ok_or("The pages haven't been read yet.")?;
            Ok(vec![place(&r.pdf, folder, &name, "pdf")?])
        }
        "pdf-pictures" => {
            let mut sheets = vec![];
            for (n, (f, p)) in pages.iter().enumerate() {
                let jpg = sheet(f, &Page { black: false, ..p.clone() }, work, n)?;
                let i = image::ImageReader::open(&jpg).map_err(|e| e.to_string())?.into_decoder().map_err(|e| e.to_string())?;
                let (width, height) = image::ImageDecoder::dimensions(&i);
                let gray = !image::ImageDecoder::color_type(&i).has_color();
                sheets.push(pdf::Sheet { jpg, width, height, gray, dpi: p.dpi });
            }
            let t = work.join("pictures.pdf");
            pdf::write(&sheets, &t)?;
            Ok(vec![place(&t, folder, &name, "pdf")?])
        }
        "jpg" | "png" => {
            let mut done = vec![];
            for (n, (f, p)) in pages.iter().enumerate() {
                let i = render(f, p, false)?;
                let t = work.join(format!("out.{format}"));
                if format == "jpg" { write_jpg(&i, p.dpi, 92, &t) } else { write_png(&i, p.dpi, p.black, &t) }
                    .map_err(|e| format!("Page {} can't be written: {e}", n + 1))?;
                let own = if pages.len() == 1 { name.clone() } else { format!("{name}, page {}", n + 1) };
                done.push(place(&t, folder, &own, format)?);
            }
            Ok(done)
        }
        _ => Err(format!("{format} isn't one of the formats: pdf, pdf-pictures, jpg, png")),
    }
}

/// Copy a finished file to its place under a name that's free.
fn place(from: &Path, folder: &Path, name: &str, ext: &str) -> Result<PathBuf, String> {
    for n in 1..1000 {
        let to = folder.join(if n == 1 { format!("{name}.{ext}") } else { format!("{name} ({n}).{ext}") });
        // Claims the name; fails if anything is there, a dangling link too.
        let mut f = match OpenOptions::new().write(true).create_new(true).open(&to) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("Nothing can be saved in {}: {e}", folder.display())),
        };
        let r = std::fs::File::open(from).and_then(|mut s| std::io::copy(&mut s, &mut f)).and_then(|_| f.sync_all());
        if let Err(e) = r {
            let _ = std::fs::remove_file(&to);
            return Err(format!("{} couldn't be written, so it was removed again: {e}", to.display()));
        }
        return Ok(to);
    }
    Err("There are already a thousand files with that name.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::tests::folder;

    #[test]
    fn never_writes_over_anything() {
        let d = folder("save");
        std::fs::write(d.join("a"), "new").unwrap();
        std::fs::write(d.join("x.pdf"), "old").unwrap();
        std::os::unix::fs::symlink("/nowhere", d.join("x (2).pdf")).unwrap();
        assert_eq!(place(&d.join("a"), &d, "x", "pdf").unwrap(), d.join("x (3).pdf"));
        assert_eq!(std::fs::read_to_string(d.join("x.pdf")).unwrap(), "old");
        assert!(place(&d.join("gone"), &d, "y", "pdf").is_err() && !d.join("y.pdf").exists());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn pictures_go_out_one_per_page() {
        let d = folder("many");
        write_png(&image::DynamicImage::new_rgb8(30, 20), 100.0, false, &d.join("p.png")).unwrap();
        let p = Page { id: 1, file: "p.png".into(), turns: 1, crop: None, dpi: 100.0, black: false };
        let all = vec![(d.join("p.png"), p.clone()), (d.join("p.png"), p)];
        let out = save(&all, None, &d.join("out"), "Trip/2026.jpg", "jpg", &d.join("w")).unwrap();
        assert_eq!(out[1].file_name().unwrap(), "Trip 2026, page 2.jpg");
        assert_eq!(image::image_dimensions(&out[0]).unwrap(), (20, 30));
        let out = save(&all, None, &d.join("out"), "Trip", "pdf-pictures", &d.join("w")).unwrap();
        assert!(std::fs::read(&out[0]).unwrap().ends_with(b"%%EOF\n"));
        assert!(save(&all, None, &d, "x", "pdf", &d.join("w")).is_err() && save(&all, None, &d, "x", "gif", &d.join("w")).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }
}
