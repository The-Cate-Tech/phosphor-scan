# Phosphor Scan

<img src="data/icons/hicolor/128x128/apps/io.github.the_cate_tech.PhosphorScan.png" align="right" alt="">

**Paper in, searchable PDF out.** Scan reads the text on your own PC and suggests a name from the date and heading on the page, like `Receipt 2026-12-19 Maple Street Hardware.pdf`. It also adds printers that work without a driver.

For Rocky and RHEL 10. Part of the [Phosphor suite](https://github.com/The-Cate-Tech/phosphor-suite) by Dennis Godowsky, a.k.a. Cate-Tech.

![Saving a receipt with the suggested name](docs/screenshots/save.png)

## Install

Add the Phosphor repository once. After that, Scan installs and updates like everything else:

```bash
sudo dnf install https://the-cate-tech.github.io/phosphor-packages/phosphor-repo.rpm
sudo dnf install phosphor-scan
```

Everything it needs is in Rocky's own BaseOS and AppStream.

## What it does

- **Scans** from the glass or a paper feeder, one or both sides. USB and network scanners, most without a driver.
- **Takes photos too.** No scanner? Add JPG or PNG pictures of your papers.
- **Turns, crops, reorders and removes** pages. The scan itself is never changed until you save.
- **Saves** as searchable PDF, plain PDF, JPG or PNG. Never over a file that's there.
- **Keeps unsaved pages** if the app or the PC stops.
- **Adds driverless printers** in two clicks, after showing the exact command. Shows what a printer reports about paper, ink and jams, and prints a test page.

## Turning printing off

If you never print, switch the print service off at the top of the Printers page. That's one program less running with system rights. Scanning keeps working, and your printers stay set up for when you turn it on again.

On Rocky and RHEL the print service only takes jobs from the PC itself, not from the network. The part that did listen to the network, cups-browsed, is off there unless someone turned it on; Scan warns you if it is.

## In the terminal

```bash
phosphor-scan devices
phosphor-scan scan --feeder --folder ~/Documents
phosphor-scan ocr photo1.jpg photo2.jpg
phosphor-scan printers --find
phosphor-scan printing off
```

`phosphor-scan --help` and `man phosphor-scan` list everything.

## If a device isn't found

- **The firewall.** On Rocky and RHEL it can hide devices on your network. This lets them answer:

  ```bash
  sudo firewall-cmd --permanent --add-service=mdns && sudo firewall-cmd --reload
  ```

- **It doesn't announce itself.** Use "Enter an address" with the number from the device's own network menu.
- **It needs a maker's driver.** Scan uses the drivers that come with SANE. For an older printer, use GNOME's own printer settings.

## What it doesn't do yet

Straighten crooked pages, turn upside-down pages by itself, use the phone as a scanner, or pull totals out of receipts. See [ROADMAP.md](ROADMAP.md). It hasn't been tried on many real devices yet; [TESTING.md](TESTING.md) says exactly what was tested and how. If yours doesn't work, please [open an issue](https://github.com/The-Cate-Tech/phosphor-scan/issues) with the output of `phosphor-scan devices`.

## Privacy

Looking for devices asks your local network, and only after you say so. Nothing goes to the internet, except asking the Phosphor repository for updates when you click the version number. No account, no telemetry. [PRIVACY.md](PRIVACY.md) has the details.

## Build it

```bash
sudo dnf config-manager --set-enabled crb
sudo dnf install rust cargo gcc make gtk4-devel libadwaita-devel
make
sudo make install
```

## AI assistance

The code, documents and icon were written with Claude Opus 5.6 (Anthropic), to Dennis Godowsky's design and decisions. The tests in [TESTING.md](TESTING.md) were run by Claude in containers. The app itself contains no AI.

The policy for the whole suite: [AI-POLICY.md](AI-POLICY.md).

## More

[DECISIONS.md](DECISIONS.md) · [ARCHITECTURE.md](ARCHITECTURE.md) · [ROADMAP.md](ROADMAP.md) · [PRIVACY.md](PRIVACY.md) · [SECURITY.md](SECURITY.md) · [TESTING.md](TESTING.md) · [LICENSING.md](LICENSING.md) · [CHANGELOG.md](CHANGELOG.md) · [TRADEMARKS.md](TRADEMARKS.md)

GPL-3.0-or-later. Copyright (C) 2026 Dennis Walter Godowsky.
