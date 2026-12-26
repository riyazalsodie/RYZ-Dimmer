# Security Policy

## Supported Versions

Only the latest release receives security fixes.

| Version | Supported |
| --- | --- |
| `1.1.x` | Yes |
| `< 1.1.0` | No |

## Reporting a Vulnerability

Please report suspected vulnerabilities privately using GitHub Security
Advisories (**Security → Report a vulnerability** on
[riyazalsodie/RYZ-Dimmer](https://github.com/riyazalsodie/RYZ-Dimmer/security/advisories/new))
and include:

- A concise description of the issue and potential impact
- Reproduction steps (Windows version, architecture, display setup)
- The affected version or commit hash

Do not disclose exploitable issues in public issues or pull requests.

## Scope

In scope:

- The Rust / GPUI application (`src/`), embedded assets (`assets/`), and build
  scripts (`build.rs`, `resources/`)
- Registry persistence (`HKCU\Software\RYZDimmer`) and autostart handling
  (`HKCU\...\CurrentVersion\Run\RYZDimmer`)
- Single-instance IPC (named mutex and show event)
- The NSIS installer (`installer/ryz-dimmer.nsi`) and helper scripts
  (`scripts/`)
- Shipped release binaries and pinned dependencies (`Cargo.toml`, `Cargo.lock`)

## Local-Only Design

RYZ Dimmer runs entirely locally on Windows: screen preview captures and user
settings never leave the machine, and this repository contains no signing keys,
tokens, or telemetry services. If you spot accidental secrets in the tree,
please report them immediately through a private advisory.
