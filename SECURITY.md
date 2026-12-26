# Security Policy

## Supported Versions

Only the latest release receives security fixes.

| Version | Supported |
| --- | --- |
| `1.2.x` | Yes |
| `< 1.2.0` | No |

## Reporting a Vulnerability

Please report suspected vulnerabilities privately using GitHub Security
Advisories (**Security → Report a vulnerability** on
[riyazalsodie/RYZ-Dimmer](https://github.com/riyazalsodie/RYZ-Dimmer/security/advisories/new))
and include:

- A concise description of the issue and potential impact
- Reproduction steps (OS, display server on Linux, architecture, monitor setup)
- The affected version or commit hash

Do not disclose exploitable issues in public issues or pull requests.

## Scope

In scope:

- The Rust / GPUI application (`src/`), embedded assets (`assets/`), and build
  scripts (`build.rs`, `resources/`)
- Settings persistence (`HKCU\Software\RYZDimmer` on Windows;
  `~/Library/Application Support/RYZDimmer/config.json` on macOS;
  `${XDG_CONFIG_HOME:-$HOME/.config}/ryz-dimmer/config.json` on Linux)
- Autostart handling (Windows Run key, macOS LaunchAgents plist, Linux XDG
  autostart `.desktop`)
- Single-instance IPC (named mutex and show event on Windows; Unix domain
  socket on macOS and Linux)
- Platform overlay and tray backends (`src/overlay*.rs`, `src/tray.rs`)
- The NSIS installer (`installer/ryz-dimmer.nsi`), release workflow
  (`.github/workflows/release.yml`), and helper scripts (`scripts/`)
- Shipped release binaries and pinned dependencies (`Cargo.toml`, `Cargo.lock`)

## Local-Only Design

RYZ Dimmer runs entirely locally on Windows, macOS, and Linux: screen preview
captures and user settings never leave the machine, and this repository contains
no signing keys, tokens, or telemetry services. If you spot accidental secrets
in the tree, please report them immediately through a private advisory.
