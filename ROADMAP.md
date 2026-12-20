# Phosphor Scan: Roadmap

## End goal

Plug in a printer or scanner, or use your phone, and get a searchable, sensibly named PDF filed in the right folder, with no vendor drivers where the device doesn't need them.

## Milestones

| Version | Meaning |
|---|---|
| 0.0 (now) | Planning repo. Docs only. Open questions answered here first. |
| 0.1 | First usable release: the scope below, all packages, tested on Rocky 10 first. |
| 0.2+ | The "Later" list, one item at a time, each with its own decision entry. |
| 1.0 | Feature-complete for the end goal, tested on Petra and clean installs, docs current. |

## v0.1 scope

- Find scanners (SANE, eSCL) and printers (CUPS, IPP Everywhere). Add a printer in two clicks.
- Scan pages, reorder, rotate and crop. Save as PDF with an OCR text layer (OCRmyPDF/Tesseract), or as PNG/JPG.
- Rule-based naming: date found in the text, plus the first strong heading. Saved to a chosen folder.

## Later

- The phone-as-scanner flow via Link.
- Model naming and form-field extraction (receipts to a sheet: date, store, total).
- Multi-page feeder (ADF) and duplex, scan profiles.
- Hand scans to Phosphor Read for signing.

## Before code starts

1. Answer [OPEN-QUESTIONS.md](OPEN-QUESTIONS.md) and move each answer into [DECISIONS.md](DECISIONS.md).
2. Verify and record every licence listed in [LICENSING.md](LICENSING.md).
3. Make the icon with `tools/make-icon.py` per [docs/ICON.md](docs/ICON.md).
4. Copy the design tokens from Phosphor Mic.
