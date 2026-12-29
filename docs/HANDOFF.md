> Kept as written when the repo was created. Later changes go in DECISIONS.md, not here.

> The original plan of 2026-12-20, kept as written. [DECISIONS.md](../DECISIONS.md) and [ROADMAP.md](../ROADMAP.md) are what counts now.

# Phosphor Scan — Handoff

Scanner and printer in one: set up a printer, scan to a searchable PDF, and have the scan named and filed for you.

- Repo The-Cate-Tech/phosphor-scan. App ID io.github.the_cate_tech.PhosphorScan. Command `phosphor-scan`.
- Icon (Dennis's example): a black modern flatbed printer with white lines for the lid seam and paper tray, "Scan" in phosphor green on its front.
- Stack: Rust + GTK4/libadwaita.

## What sets it apart

- Name and file: after OCR, Scan proposes a name and a folder ("Receipt 2026-12-19 Home Depot.pdf" → Documents/Receipts/2026). One click accepts, or you edit.
- Phone as scanner: Phosphor Link's camera sends pages to Scan over Tailscale. It straightens, crops, OCRs and files them like a flatbed scan. Most people have no scanner, but they have a phone.
- Driverless first: most modern printers and scanners speak IPP Everywhere / eSCL, so no vendor drivers are needed. Scan says so ("your printer works without drivers") and avoids vendor blobs when it can.
- Printer health: ink/toner levels, the queue, and "why won't it print" checks (handed off to Doctor's rules).

## v0.1 scope

- Find scanners (SANE, eSCL) and printers (CUPS, IPP Everywhere). Add a printer in two clicks.
- Scan pages, reorder, rotate and crop. Save as PDF with an OCR text layer (OCRmyPDF/Tesseract), or as PNG/JPG.
- Rule-based naming: date found in the text, plus the first strong heading. Saved to a chosen folder.

## Later

- The phone-as-scanner flow via Link.
- Model naming and form-field extraction (receipts to a sheet: date, store, total).
- Multi-page feeder (ADF) and duplex, scan profiles.
- Hand scans to Phosphor Read for signing.

## Phosphor and local models

- A small vision or text GGUF proposes the name, folder and document type, and extracts receipt fields. All of it is labelled and needs one click to confirm. Totals extracted by the model are shown next to the OCR text they came from, so the user can verify.
- Bus tools: `devices`, `scan`, `ocr`, `propose_filing`. Chain: "scan this and file it under taxes" → Scan → Fi proposal.
- Fence: Scan writes only into the chosen destination folders. Filing is always proposed.

## Licensing notes

- SANE backends: GPL-2.0-or-later, with a linking exception. Talk to SANE through libsane, or call `scanimage` as a separate program, and record which.
- CUPS: Apache-2.0.
- Tesseract: Apache-2.0. OCRmyPDF: MPL-2.0 (call it as a separate program).
- Tesseract language data: Apache-2.0.

## Open questions for Dennis

1. Is the phone-as-scanner a v0.1 feature (needs Link work) or 0.2?
2. Is receipts-to-sheet wanted? Which sheet app: Doc Doc's spreadsheet, or a CSV for now?
