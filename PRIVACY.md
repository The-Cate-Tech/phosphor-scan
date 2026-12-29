# Phosphor Scan: Privacy

- **Telemetry:** none. No analytics, no crash reporter.
- **Your papers:** scanned, read and saved on this PC. The text is read by Tesseract, which works offline.
- **Local network:** looking for scanners or printers asks your local network which ones are there, and scanning or printing talks to the one you chose. The first search waits for your click. After that, Scan looks for scanners each time it starts.
- **Internet:** only when you click the version number. Then `dnf` asks the Phosphor repository whether there's a newer version.
- **Unsaved pages:** kept in `~/.local/state/phosphor-scan/pages/`, readable only by you, until you save or throw them away. Deleting is ordinary deleting: on an SSD, special tools may still find traces.
- **Encryption while printing:** used when the printer's encrypted connection works. If it doesn't, Scan says so before adding the printer. Scanning over the network is often unencrypted; that's up to the scanner.
- **AI:** none in this version.
- **Proof:** CI runs `phosphor-scan --selftest` with networking removed.
