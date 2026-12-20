# Phosphor Scan

Scanner and printer in one: set up a printer, scan to a searchable PDF, and have the scan named and filed for you.

> **Status: planning.** No code yet. This repo holds the goals, decisions and plans so the idea is fully written down before development starts. Part of the [Phosphor suite](https://github.com/The-Cate-Tech/phosphor-suite) by Cate-Tech.

## End goal

Plug in a printer or scanner, or use your phone, and get a searchable, sensibly named PDF filed in the right folder, with no vendor drivers where the device doesn't need them.

## What it will do

- Name and file: after OCR, Scan proposes a name and a folder ("Receipt 2026-12-19 Home Depot.pdf" → Documents/Receipts/2026). One click accepts, or you edit.
- Phone as scanner: Phosphor Link's camera sends pages to Scan over Tailscale. It straightens, crops, OCRs and files them like a flatbed scan. Most people have no scanner, but they have a phone.
- Driverless first: most modern printers and scanners speak IPP Everywhere / eSCL, so no vendor drivers are needed. Scan says so ("your printer works without drivers") and avoids vendor blobs when it can.
- Printer health: ink/toner levels, the queue, and "why won't it print" checks (handed off to Doctor's rules).

## First release (v0.1)

- Find scanners (SANE, eSCL) and printers (CUPS, IPP Everywhere). Add a printer in two clicks.
- Scan pages, reorder, rotate and crop. Save as PDF with an OCR text layer (OCRmyPDF/Tesseract), or as PNG/JPG.
- Rule-based naming: date found in the text, plus the first strong heading. Saved to a chosen folder.

See [ROADMAP.md](ROADMAP.md) for what comes after.

## How it fits the suite

Group: **Everyday utilities**.

- Fi (filing proposals)
- Phosphor Link (phone camera)
- Doctor (printer rules)
- Read (signing scanned forms)
- Doc Doc (receipts to a sheet)

Every Phosphor app follows the same rules: zero telemetry, works fully without AI, a local model may only propose and a person approves, GPL-3.0-or-later, RHEL/Rocky 10+ first.

## Where things will live

| What | Where |
|---|---|
| Settings | `~/.config/phosphor-scan/` |
| App data and the change journal | `~/.local/share/phosphor-scan/journal.jsonl` |
| Cache (safe to delete) | `~/.cache/phosphor-scan/` |
| Phosphor bus socket (off by default) | `$XDG_RUNTIME_DIR/phosphor-scan.sock` (mode 0600) |
| Filing rules | `~/.config/phosphor-scan/filing.toml` |

## Identity

- Command: `phosphor-scan`
- App ID: `io.github.the_cate_tech.PhosphorScan`
- Repo: `The-Cate-Tech/phosphor-scan`

## Docs

| File | What's in it |
|---|---|
| [ROADMAP.md](ROADMAP.md) | v0.1 scope, what comes later, milestones |
| [DECISIONS.md](DECISIONS.md) | Every decision so far, numbered, with the reason |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Stack, parts, paths, how Phosphor connects |
| [OPEN-QUESTIONS.md](OPEN-QUESTIONS.md) | What must be decided before code |
| [LICENSING.md](LICENSING.md) | Licence, every dependency and how it's used |
| [PRIVACY.md](PRIVACY.md) | Exactly what touches the network, and what never does |
| [TESTING.md](TESTING.md) | The manual and CI test plan |
| [docs/HANDOFF.md](docs/HANDOFF.md) | The original planning brief, kept as written |
| [docs/ICON.md](docs/ICON.md) | Icon spec |
| [CHANGELOG.md](CHANGELOG.md), [TRADEMARKS.md](TRADEMARKS.md) | History, name and icon rules |

## Licence

GPL-3.0-or-later. Copyright (C) 2026 Dennis Walter Godowsky. See [LICENSE](LICENSE) and [LICENSING.md](LICENSING.md).
