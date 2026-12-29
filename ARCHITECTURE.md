# Phosphor Scan: Architecture

Rust. One program with a window and terminal commands on the same engine, and one small helper that runs as root.

| File | Does |
|---|---|
| `src/sane.rs` | Finds scanners, reads what they can do, scans. Runs `scanimage` |
| `src/pages.rs` | The pages on the desk, their turns and crops, and drawing them |
| `src/ocr.rs` | Runs `tesseract` for the searchable PDF and the lines of text |
| `src/naming.rs` | Kind, date and heading to a file name. Rules only, no AI |
| `src/pdf.rs` | Writes a PDF that only holds pictures |
| `src/save.rs` | Puts finished files in place, never over another |
| `src/printers.rs` | Runs `lpstat`, `ippfind`, `ipptool`, `avahi-resolve`, `lp` |
| `src/service.rs` | Whether the print service is on, and switching it |
| `src/run.rs` | Runs programs without a shell, with a time limit, and stops them |
| `src/selftest.rs` | `--selftest`, with SANE's pretend scanner and a sample page |
| `src/main.rs` | The terminal commands |
| `src/gui/` | The window (GTK 4, libadwaita) |
| `src/bin/helper.rs` | Root: add or remove a printer, switch the print service |

## Where things live

| What | Where |
|---|---|
| Settings | `~/.config/phosphor-scan/settings.json` |
| Pages that aren't saved yet | `~/.local/state/phosphor-scan/pages/` (only for you) |
| Your scans | the folder you choose |
