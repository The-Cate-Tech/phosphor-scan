# Phosphor Scan: Architecture

Planned design. Nothing here is built yet; update this file as code lands.

## Stack

Rust + GTK4/libadwaita.

## Parts

- **Window** (`phosphor-scan`): GTK4/libadwaita in the Phosphor Modern look.
- **CLI** (`phosphor-scan <command>`): plain text on the same engine. `--selftest`, `--tool-schema`, `--version` always exist.
- **Engine**: the deterministic core. Everything the app knows comes from here, never from a model.
- **Bus** (off by default): JSON lines over `$XDG_RUNTIME_DIR/phosphor-scan.sock`. `phosphor-scan --tool-schema` prints OpenAI-style function definitions so Phosphor or any local model runner can find the tools.

## Where things will live

| What | Where |
|---|---|
| Settings | `~/.config/phosphor-scan/` |
| App data and the change journal | `~/.local/share/phosphor-scan/journal.jsonl` |
| Cache (safe to delete) | `~/.cache/phosphor-scan/` |
| Phosphor bus socket (off by default) | `$XDG_RUNTIME_DIR/phosphor-scan.sock` (mode 0600) |
| Filing rules | `~/.config/phosphor-scan/filing.toml` |

## Phosphor and local models

- A small vision or text GGUF proposes the name, folder and document type, and extracts receipt fields. All of it is labelled and needs one click to confirm. Totals extracted by the model are shown next to the OCR text they came from, so the user can verify.
- Bus tools: `devices`, `scan`, `ocr`, `propose_filing`. Chain: "scan this and file it under taxes" → Scan → Fi proposal.
- Fence: Scan writes only into the chosen destination folders. Filing is always proposed.

Planned bus tools: `devices`, `scan`, `ocr`, `propose_filing`.

**Fence:** Scan writes only into the chosen destination folders. Filing is always proposed.

The model transport is a loopback llama-server or a running Phosphor, both off by default. Models are user-loaded GGUFs and never bundled.

## Suite connections

- Fi (filing proposals)
- Phosphor Link (phone camera)
- Doctor (printer rules)
- Read (signing scanned forms)
- Doc Doc (receipts to a sheet)
