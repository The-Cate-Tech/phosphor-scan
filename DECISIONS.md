# Phosphor Scan: Decisions

Numbered, never renumbered. A changed decision gets a new entry that says which one it replaces and why. D1–D9 are suite-wide and identical in every Phosphor repo.

### D1. Licence: GPL-3.0-or-later

Copyright held by Dennis Walter Godowsky personally, not the LLC. Names and icons are trademarks (see TRADEMARKS.md); forks rename. Matches every Phosphor app.

### D2. Docs before code

This repo starts as plans only, so the goals, paths and decisions are written down before development and don't get lost.

### D3. Zero telemetry, offline by default

No crash reporters, no analytics, no network code unless a feature needs it. Network features are off by default and announced first. CI proves it with `--selftest` under `unshare -rn`.

### D4. Main target: RHEL/Rocky 10+

It must work first and best there. Fedora, Debian and Arch are tested too.

### D5. Packages

AppImage, RPM (el10, `rpmbuild -ta` on clean Rocky, the reference build), .deb (Debian stable), Arch PKGBUILD, Flatpak (Flathub-shaped, not submitted yet), source tarball with vendored deps, SHA256SUMS.

### D6. Propose, preview, apply, journal, undo

Phosphor and local models only ever propose. A person approves every change in a preview. Applied changes are journaled and undoable where the job allows. There is no auto-apply switch.

### D7. Facts from code, words from the model

A deterministic engine computes, reads and checks. A model only explains, names, summarises and drafts, and its output is always labelled as AI. The app works fully with no model loaded.

### D8. Never run the GUI as root

Privileged steps go through a small helper with narrow polkit actions, one action per job.

### D9. Phosphor Modern look

Dark theme, thin white structure lines, phosphor green for meaning. Tokens copied from Phosphor Mic. Word icon per the suite design guide (https://github.com/The-Cate-Tech/phosphor-suite/blob/main/DESIGN-GUIDE.md).

### D10. Stack

Rust + GTK4/libadwaita.

### D11. A command-line front end

`phosphor-scan` has a plain-text CLI on the same engine as the window, for scripting, SSH and headless use.

### D12. Scanners through `scanimage`, a separate program (2026-12-29)

SANE's makers' drivers are old C code of mixed quality. Called as a program, a driver that crashes or hangs can be stopped without losing the pages in the window. It also keeps SANE's licences at arm's length.

### D13. Tesseract makes the searchable PDF itself; no OCRmyPDF

OCRmyPDF isn't in Rocky 10's own sources. Tesseract is in AppStream and writes the text layer itself, with JPG pages put in unchanged. So every requirement is in BaseOS or AppStream.

### D14. Phone as scanner waits for 0.2 (Dennis, 2026-12-29)

It needs changes in Phosphor Link, which would hold up the first release.

### D15. Receipts to a table: CSV, in 0.2 (Dennis, 2026-12-29)

Any spreadsheet program opens CSV. Reading totals reliably needs its own testing.

### D16. RPM only for now

Replaces D5 for 0.1. The Phosphor repository is what "released" means. The other packages come when there's demand.

### D17. The paper feeder is in 0.1

It was planned for later, but scanning a stack is why many people own a feeder, and `scanimage` does the work. Both sides is offered when the scanner says it can.

### D18. Photos count as pages

Most people have no scanner. Adding JPG and PNG files makes the app useful without one.

### D19. Turning and cropping are notes beside the scan

The scanned picture is never rewritten, so every edit can be taken back and nothing loses quality twice.

### D20. Unsaved pages survive a crash, saved ones are deleted

They're kept in `~/.local/state/phosphor-scan/pages`, readable only by the owner. After saving, the next scan starts a new document.

### D21. Looking for devices waits for a click

It asks the local network, so D3 applies: a notice first. After the first time, Scan looks when it starts.

### D22. Printers: driverless only, through our own small helper

The helper runs `lpadmin` with `-m everywhere` and nothing else, one permission for adding and one for removing, with a password each time. Printers that need a maker's driver are left to GNOME's settings.

### D23. A printer's number when its name can't be looked up

Printers announce names that end in `.local`. Rocky and RHEL 10 can't look those up without nss-mdns, which is only in EPEL, and CUPS then can't add the printer. Scan asks Avahi for the number and uses that, and says that a new number from the router means adding it again. Where names work, the name is used.

### D24. Encrypted where it works

If a printer offers both, the encrypted connection is tried first. If it doesn't answer, Scan uses the plain one and says so before anything is added.

### D25. The date on the paper follows the desktop's region

3/4/2026 is March 4 with a US region and April 3 elsewhere. A due date, a birthday or a date to come isn't taken as the paper's date.

### D26. No connector for Phosphor Local AI yet

A connector would let a model read whatever is on the desk, often private papers. It needs its own fence, so it comes with 0.2.

### D27. A switch for the print service (Dennis, 2026-12-29)

Installing Scan can bring CUPS to a PC that had none. dnf enables it but doesn't start it, so printing doesn't work until a restart, with no hint why. And someone who never prints should be able to turn it off. The switch covers both, now and after a restart.

Off stops and disables `cups.service`, `cups.socket` and `cups.path`, because the socket alone would start it again, and `cups-browsed` where it's installed, because that starts CUPS too. Avahi stays: scanners and other programs use it.

### D28. Scan warns about cups-browsed, and doesn't claim more

It listened to the whole network and had serious holes in 2024 (CVE-2024-47176 and related). They're fixed, and Rocky leaves it disabled, so the warning only shows when it's on. The rest of a security checkup belongs in Phosphor Shield.

### D29. Check for updates asks PackageKit first (2026-12-30)

The suite's rule since 2026-12-30; the evidence and the options that were turned down are in SOFTWARE-MANAGERS.md in The-Cate-Tech/phosphor-packages. Found with Phosphor Mic on Rocky 10.3: `dnf check-update` run by an ordinary account skips a signed repository (the key isn't in that account's dnf cache and `--assumeno` declines it) and still exits with 0, so the button said "the newest" with an update waiting. PackageKit, the service behind GNOME Software and KDE Discover, holds the key and answers correctly for any account, whichever repository the package came from. So: `pkcon -p get-updates` first; dnf only where that can't be asked, and a repository dnf skipped is reported as "couldn't check". Never `-y`, never a key accepted, nothing installed, no forced refresh (it can ask for a password). The answer is as fresh as PackageKit's cache. To install, the button opens Discover on KDE and GNOME Software elsewhere. Known gap: Fedora Workstation 44 and later, where GNOME Software no longer uses PackageKit; nothing was tested on Fedora.

### D30. Check for updates reads the words, not the exit code (2027-01-01)

The suite's rule as first written believed PackageKit's exit code. Phosphor Local AI 0.21.0 measured both programs on Rocky 10.3 and Fedora 45: `pkcon` ends with 0 when its service is gone, and with 5 both for "no updates" and for a repository it couldn't read; `dnf -q` doesn't print "Ignoring repositories"; dnf 5 marks trouble with `>>>` and names no repository. So the words are read too, `-q` is gone, and anything that isn't a clear answer is "couldn't check". The recorded answers are in the tests.
