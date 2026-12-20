# Phosphor Scan: Privacy

- **Telemetry:** none. No analytics, no crash reporter, no update pings.
- **Network:** Only to printers and scanners on the local network (IPP/eSCL discovery), and to Phosphor Link over Tailscale when the phone flow is used.
- **AI:** off by default. When on, it talks only to a model on this machine (loopback llama-server or a running Phosphor). Its output is labelled as AI.
- **Proof:** CI runs `phosphor-scan --selftest` and the main flows inside `unshare -rn` (no network at all), so the offline claim is tested, not just stated.
- **Your data:** stays in the paths listed in [ARCHITECTURE.md](ARCHITECTURE.md). Deleting those folders removes everything the app stored.
