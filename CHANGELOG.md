# Changelog

## 0.1.2 — 2027-01-01

- **Check for updates gives a real answer.** It could say "the newest" when nobody had been able to look: `dnf`, run by an ordinary account, leaves the signed Phosphor repository out and still ends as if all were well. It now asks the system's package service first (PackageKit, the one behind GNOME Software and KDE Discover) and `dnf` only where that can't be asked. It reads what they say, not only how they end, and says "couldn't check" when a software source couldn't be read. With an update waiting it opens Discover on KDE and GNOME Software elsewhere.

## 0.1.1 — 2026-12-29

- A switch for the print service at the top of the Printers page. It shows whether printing is on now and after a restart. Installing Scan can bring the print service to a PC that had none, and it then isn't running until a restart or this switch
- Off really is off: the service, what wakes it up, and the search that would start it again. Scanning doesn't need it
- A warning, with a button, when the search for shared printers (cups-browsed) is on
- In the terminal: `phosphor-scan printing`, `printing on`, `printing off`
- Commands shown in dialogs no longer start out selected

## 0.1.0 — 2026-12-29

First release, as an RPM for Rocky and RHEL 10.

- Scan from the glass or a paper feeder, one or both sides, with USB and network scanners
- Photos and pictures (JPG, PNG) as pages
- Turn, crop, reorder and remove pages, with undo for a removed page
- Searchable PDF with a name suggested from the date and heading on the page; also plain PDF, JPG and PNG
- Unsaved pages are still there after a crash
- Driverless printers: find, add, test page, state and ink, remove
- Scanners and printers by address, for those that don't announce themselves
- Terminal commands: devices, scan, ocr, printers

## 0.0.0 (2026-12-20)

- Planning repo created: end goal, roadmap, decisions, architecture, licensing, privacy, test plan and the original handoff. No code yet.
