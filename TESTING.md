# Phosphor Scan: Tests

## By machine, on every push

Unit tests, linting, and `--selftest` with networking removed, on Rocky 10. The RPM build runs the unit tests and the self-test again.

## 0.1.0, by hand (2026-12-29)

Run by Claude in Rocky 10.3 containers, partly with development builds and then with the installed RPM. Nobody has tried it on a real PC yet. **No real scanner or printer was used.** What stood in for them:

- SANE's own test driver
- A pretend eSCL scanner, reached through the real sane-airscan driver
- CUPS's `ippeveprinter`, announced through Avahi and added to a real CUPS server

| Tried | Result |
|---|---|
| Install on a clean Rocky 10 with BaseOS and AppStream only, self-test, remove | works |
| Find the scanner, scan from the glass, scan three pages from the feeder | works |
| Scanner by address | works |
| Turn, crop, move, remove and undo; the saved PDF drawn and compared with the window | the same |
| Searchable text in the PDF | there on every page |
| A second save with the same name | gets "(2)" |
| Stop during a feeder scan | stops, finished pages stay |
| Scanner goes away before the scan | says so, nothing lost |
| App killed with unsaved pages, started again | pages are back |
| Photos without a scanner | works |
| Printer found, added after a real polkit password, test page sent, removed | works |
| Wrong password | nothing changed, and says so |
| Ink level | shown; the level itself was made up, because the pretend printer has none |
| Window 420 pixels wide | usable |

## 0.1.1, the print service switch (2026-12-29)

Run by Claude in a Rocky 10.3 container with a real systemd, polkit and cups-browsed's real unit file (its program was replaced by a stand-in).

| Tried | Result |
|---|---|
| On, off, on until a restart, off but starting with the PC, blocked by an administrator | shown rightly |
| Off, with cups-browsed enabled | all of it disabled |
| Asking for printers while it's off | doesn't start it |
| Wrong password, Cancel | nothing changed |
| Another service's name given to the root helper | refused |

A restart itself wasn't tried; what systemd has enabled was read instead.

## Not tested yet

- [ ] Any real scanner: USB, network, feeder, both sides
- [ ] Any real printer: finding it, printing, ink, paper jams
- [ ] ipp-usb with a real USB printer or scanner
- [ ] The firewall command on a PC with the firewall on
- [ ] GNOME's own password window, Wayland, dragging pages and dropping files with a real mouse
- [ ] Reading languages other than English
- [ ] Long jobs, over 50 pages

## The update check after the change of 2026-12-30 (not released)

By Claude, in a cloud container. Dennis has not tested it.

- Tested: its unit tests for reading PackageKit's and dnf's answers pass.
- Tested with Phosphor Mic, not with Phosphor Scan: the two commands themselves, on Rocky 10.3 as an ordinary account with a signed test repository offering a newer version. `pkcon -p get-updates` reported it; `dnf -q --assumeno check-update` exited with 0 and reported nothing.
- Not tested: the button clicked in Phosphor Scan's window; opening Discover on KDE; Fedora. No RPM was built from this change.
