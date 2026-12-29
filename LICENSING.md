# Phosphor Scan: Licensing

## This project

GPL-3.0-or-later. Copyright (C) 2026 Dennis Walter Godowsky. The names "Phosphor" and "Phosphor Scan" and the icon are trademarks; see [TRADEMARKS.md](TRADEMARKS.md).

## Called as separate programs, from the system's own packages

Licences as given by Rocky 10's packages, checked 2026-12-29.

| Program | Licence |
|---|---|
| SANE (`scanimage` and its drivers) | GPL-2.0-or-later with the SANE exception, some parts GPL-2.0-only, LGPL, MIT, IJG |
| sane-airscan | GPL-2.0-or-later with the SANE exception, MIT |
| Tesseract and its English data | Apache-2.0 |
| CUPS (`lp`, `lpstat`, `lpadmin`, `ippfind`, `ipptool`) | Apache-2.0 with the LLVM exception, BSD, Zlib |
| Avahi (`avahi-resolve`) | LGPL-2.1-or-later and others |
| ipp-usb (recommended) | BSD-2-Clause |

None of these are linked or carried in the package. The makers' scanner drivers are the open ones in SANE; nothing proprietary is used.

## Linked

GTK 4 and libadwaita, LGPL-2.1-or-later, dynamically.

## Compiled in

The Rust crates in [THIRD-PARTY.md](THIRD-PARTY.md), all under licences that fit GPL-3.0-or-later. `build-aux/gen-third-party.sh` makes the list and stops at a licence nobody has looked at.

## In the icon and the pictures

Letter outlines from Inter, OFL-1.1. The papers in the screenshots and the self-test are made up.
