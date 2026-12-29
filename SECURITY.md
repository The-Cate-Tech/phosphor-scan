# Security

## Reporting

Please report security problems privately: open the [Security tab](https://github.com/The-Cate-Tech/phosphor-scan/security) and choose **Report a vulnerability**. If that button isn't there, open an issue that only asks for a private contact, and leave the details out of it.

## What the root helper can and can't do

`/usr/libexec/phosphor-scan-helper` is the only part that runs as root.

- It knows five jobs: add a driverless printer, remove a printer, turn the print service on, turn it off, and turn off cups-browsed. Each needs an administrator's password through polkit, every time.
- It checks the queue name, the title and the address again. Only `ipp://` and `ipps://` addresses are taken, and no value can become an option.
- It drops the caller's environment and starts `lpadmin` or `systemctl` directly, without a shell. The names of the services are fixed; it can't switch any other.
- Printers it adds aren't shared with other computers.

The window refuses to run as root.

## What comes from outside

Names and answers from devices on the network are treated as text, never as commands. A scanner driver runs in its own process. File names made from a page's text have slashes, control characters and leading dots taken out.

## How this is checked

Unit tests cover what the helper refuses. A weekly scan looks for leaked secrets (gitleaks) and dependencies with known vulnerabilities (OSV-Scanner). This app has had no outside security review.

## Supported versions

Only the newest release gets fixes.
