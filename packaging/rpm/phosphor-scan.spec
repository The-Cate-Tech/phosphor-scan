# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Dennis Walter Godowsky
#
# RPM for RHEL 10 / Rocky 10 / AlmaLinux 10. Built offline from the vendored
# tarball, which carries this spec:
#   rpmbuild -ta phosphor-scan-0.1.2-vendored.tar.gz
# A package names the computer that built it; this says none.
%global _buildhost localhost
%global debug_package %{nil}
%global app_id io.github.the_cate_tech.PhosphorScan

Name:           phosphor-scan
Version:        0.1.2
Release:        1%{?dist}
Summary:        Scans paper to searchable PDFs and sets up driverless printers
# The programs also contain Rust crates under these licences; see THIRD-PARTY.md.
License:        GPL-3.0-or-later AND MIT AND (MIT OR Apache-2.0) AND (Unlicense OR MIT) AND (0BSD OR MIT OR Apache-2.0) AND (MIT OR Apache-2.0 OR Zlib) AND (BSD-3-Clause OR Apache-2.0)
URL:            https://github.com/The-Cate-Tech/phosphor-scan
Source0:        %{url}/releases/download/v%{version}/%{name}-%{version}-vendored.tar.gz

BuildRequires:  rust >= 1.92
BuildRequires:  cargo
BuildRequires:  gcc
BuildRequires:  make
BuildRequires:  pkgconfig(gtk4) >= 4.14
BuildRequires:  pkgconfig(libadwaita-1) >= 1.5
BuildRequires:  desktop-file-utils
BuildRequires:  libappstream-glib
# For the self-test: SANE's pretend scanner, and reading a sample page
BuildRequires:  sane-backends
BuildRequires:  sane-backends-drivers-scanners
BuildRequires:  tesseract
BuildRequires:  tesseract-langpack-eng
BuildRequires:  cups-client
BuildRequires:  cups-ipptool
BuildRequires:  avahi-tools

Requires:       gtk4%{?_isa} >= 4.14
Requires:       libadwaita%{?_isa} >= 1.5
# GTK 4 stops at start without libGLESv2.so.2 but doesn't ask for it.
Requires:       libglvnd-gles%{?_isa}
Requires:       hicolor-icon-theme
Requires:       polkit
# scanimage, the makers' drivers, and driverless scanning
Requires:       sane-backends
Requires:       sane-backends-drivers-scanners
Requires:       sane-airscan
# Reading the text
Requires:       tesseract
Requires:       tesseract-langpack-eng
# Printing: the service, lp/lpstat, lpadmin, ippfind/ipptool, and names on the network
Requires:       cups
Requires:       cups-client
Requires:       cups-ipptool
Requires:       avahi
Requires:       avahi-tools
# Lets USB devices work without a driver too
Recommends:     ipp-usb

%description
Scans paper, reads the text on your own PC, suggests a name from the date and
heading on the page, and saves a searchable PDF. Works with USB and network
scanners, most of them without a driver, and with photos. Adds driverless
printers. Has a window and terminal commands. No telemetry, no account.

%prep
%autosetup

%build
make CARGO_FLAGS="--frozen --offline"

%install
%make_install PREFIX=%{_prefix}

%check
cargo test --release --frozen --offline
%{buildroot}%{_bindir}/phosphor-scan --selftest
desktop-file-validate %{buildroot}%{_datadir}/applications/%{app_id}.desktop
appstream-util validate-relax --nonet %{buildroot}%{_metainfodir}/%{app_id}.metainfo.xml

%files
%license LICENSE THIRD-PARTY.md TRADEMARKS.md
%doc README.md CHANGELOG.md DECISIONS.md PRIVACY.md SECURITY.md
%{_bindir}/phosphor-scan
%{_libexecdir}/phosphor-scan-helper
%{_datadir}/polkit-1/actions/%{app_id}.policy
%{_datadir}/applications/%{app_id}.desktop
%{_metainfodir}/%{app_id}.metainfo.xml
%{_mandir}/man1/phosphor-scan.1*
%{_datadir}/icons/hicolor/*/apps/%{app_id}*

%changelog
* Fri Jan 01 2027 Dennis Walter Godowsky - 0.1.2-1
- Check for updates gives a real answer

* Tue Dec 29 2026 Dennis Walter Godowsky - 0.1.1-1
- A switch for the print service, and a warning about cups-browsed

* Tue Dec 29 2026 Dennis Walter Godowsky - 0.1.0-1
- First release
