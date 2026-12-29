// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! A PDF that only holds pictures, for when the text shouldn't be read. JPGs go in as
//! they are. Searchable PDFs are made by Tesseract (see ocr.rs).

use std::io::Write;
use std::path::{Path, PathBuf};

pub struct Sheet {
    pub jpg: PathBuf,
    pub width: u32,
    pub height: u32,
    pub gray: bool,
    pub dpi: f64,
}

pub fn write(sheets: &[Sheet], to: &Path) -> Result<(), String> {
    let mut f = Counted { to: std::io::BufWriter::new(std::fs::File::create(to).map_err(|e| e.to_string())?), at: 0 };
    make(sheets, &mut f).and_then(|()| f.to.flush()).map_err(|e| format!("The PDF can't be written: {e}"))
}

struct Counted<W> {
    to: W,
    at: usize,
}
impl<W: Write> Write for Counted<W> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        let n = self.to.write(b)?;
        self.at += n;
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.to.flush()
    }
}

fn make(sheets: &[Sheet], f: &mut Counted<impl Write>) -> std::io::Result<()> {
    let mut at = vec![0usize; 3 + sheets.len() * 3];
    f.write_all(b"%PDF-1.5\n%\xe2\xe3\xcf\xd3\n")?;
    at[1] = f.at;
    f.write_all(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n")?;
    at[2] = f.at;
    let kids: String = (0..sheets.len()).map(|i| format!("{} 0 R ", 3 + i * 3)).collect();
    write!(f, "2 0 obj\n<< /Type /Pages /Count {} /Kids [ {kids}] >>\nendobj\n", sheets.len())?;
    for (i, s) in sheets.iter().enumerate() {
        let n = 3 + i * 3;
        let (w, h) = (f64::from(s.width) * 72.0 / s.dpi, f64::from(s.height) * 72.0 / s.dpi);
        at[n] = f.at;
        write!(
            f,
            "{n} 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w:.2} {h:.2}] /Contents {} 0 R /Resources << /XObject << /P {} 0 R >> >> >>\nendobj\n",
            n + 1,
            n + 2
        )?;
        let draw = format!("q {w:.2} 0 0 {h:.2} 0 0 cm /P Do Q");
        at[n + 1] = f.at;
        write!(f, "{} 0 obj\n<< /Length {} >>\nstream\n{draw}\nendstream\nendobj\n", n + 1, draw.len())?;
        let data = std::fs::read(&s.jpg)?;
        at[n + 2] = f.at;
        write!(
            f,
            "{} 0 obj\n<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /{} /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
            n + 2,
            s.width,
            s.height,
            if s.gray { "DeviceGray" } else { "DeviceRGB" },
            data.len()
        )?;
        f.write_all(&data)?;
        f.write_all(b"\nendstream\nendobj\n")?;
    }
    let start = f.at;
    write!(f, "xref\n0 {}\n0000000000 65535 f \n", at.len())?;
    for a in &at[1..] {
        writeln!(f, "{a:010} 00000 n ")?;
    }
    write!(f, "trailer\n<< /Size {} /Root 1 0 R /Info << /Producer (Phosphor Scan) >> >>\nstartxref\n{start}\n%%EOF\n", at.len())
}
