# RYZ Dimmer — Multi-Monitor Screen Dimmer

[![Latest Release](https://img.shields.io/github/v/release/riyazalsodie/RYZ-Dimmer?style=flat-square&color=00ff66&labelColor=0a0d12)](https://github.com/riyazalsodie/RYZ-Dimmer/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/riyazalsodie/RYZ-Dimmer/total?style=flat-square&color=00ff66&labelColor=0a0d12)](https://github.com/riyazalsodie/RYZ-Dimmer/releases)
[![Release Build](https://img.shields.io/github/actions/workflow/status/riyazalsodie/RYZ-Dimmer/release.yml?style=flat-square&label=build&labelColor=0a0d12)](https://github.com/riyazalsodie/RYZ-Dimmer/actions/workflows/release.yml)
[![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-1e2530?style=flat-square&labelColor=0a0d12)](https://github.com/riyazalsodie/RYZ-Dimmer/releases/latest)
[![Built with](https://img.shields.io/badge/built%20with-Rust%20%2B%20GPUI-00ff66?style=flat-square&labelColor=0a0d12)](https://gpui.rs)
[![License: MIT](https://img.shields.io/badge/license-MIT-1e2530?style=flat-square&labelColor=0a0d12)](LICENSE)

![RYZ Dimmer — Full Mode Dashboard and Compact Mode](assets/social-preview.png)

A lightweight **cross-platform multi-monitor screen dimmer** for **Windows,
macOS, and Linux** that lets you dim monitors **below minimum hardware
brightness** using frameless, click-through, always-on-top OLED pitch-black
overlays. Built in **pure Rust + [GPUI](https://gpui.rs)** with no Python,
Electron, or WebView2 runtime.

> This is the pure Rust / GPUI rewrite that replaced the earlier Tauri 2 + React
> build (and the original Python + PyQt6 build before it). Previous versions
> remain available in git history.

## Download & Install

Grab the latest build from the
**[Releases page](https://github.com/riyazalsodie/RYZ-Dimmer/releases/latest)**:

| Platform | Package | Notes |
| --- | --- | --- |
| Windows 10/11 x64 | [`RYZ_Dimmer_1.2.1_x64-setup.exe`](https://github.com/riyazalsodie/RYZ-Dimmer/releases/latest/download/RYZ_Dimmer_1.2.1_x64-setup.exe) | Recommended per-user NSIS installer (no admin rights needed) |
| Windows 10/11 x64 | [`ryz-dimmer.exe`](https://github.com/riyazalsodie/RYZ-Dimmer/releases/latest/download/ryz-dimmer.exe) | Portable standalone executable |
| macOS (Apple Silicon) | [`RYZ_Dimmer_1.2.1_macos-arm64.dmg`](https://github.com/riyazalsodie/RYZ-Dimmer/releases/latest/download/RYZ_Dimmer_1.2.1_macos-arm64.dmg) | Ad-hoc signed (not notarized); see macOS notes below |
| Linux x86_64 | [`RYZ_Dimmer_1.2.1_linux-x86_64.tar.gz`](https://github.com/riyazalsodie/RYZ-Dimmer/releases/latest/download/RYZ_Dimmer_1.2.1_linux-x86_64.tar.gz) | X11 and Wayland (`zwlr_layer_shell_v1` — wlroots/Sway/Hyprland/KDE) |
| Checksums | [`SHA256SUMS.txt`](https://github.com/riyazalsodie/RYZ-Dimmer/releases/latest/download/SHA256SUMS.txt) | SHA-256 verification for all release assets |

### Platform Notes

- **macOS (Apple Silicon):** Release builds are ad-hoc signed, not Apple
  notarized. On first launch, right-click `RYZ Dimmer.app` → **Open** (or run
  `xattr -cr "/Applications/RYZ Dimmer.app"`). Screen dimming overlays work
  without permissions; **Screen Recording** permission is optional and only
  enables live dashboard thumbnails.
- **Linux:** Supports **X11** (RandR + 32-bit ARGB `override_redirect` with an
  empty XShape input mask) and **Wayland** compositors supporting
  `zwlr_layer_shell_v1` (Sway, Hyprland, River, Wayfire, KDE Plasma). **GNOME
  Wayland** does not expose `zwlr_layer_shell_v1`, so system-wide dimming
  overlays cannot be placed there (use an X11 session on GNOME). Live thumbnails
  are X11-only to avoid Wayland screencast permission dialogs.
- **Mobile & Web:** iOS and browsers prevent apps from drawing system-wide
  click-through overlays; Android would require a separate native app.

## Why RYZ Dimmer?

- **Works on every display** — dims laptop screens, external monitors, TVs, and
  displays without DDC/CI hardware brightness support.
- **Goes below 0% brightness** — ideal for late-night work, dark rooms, and OLED
  eye comfort where built-in OS sliders stop too bright.
- **Independent per-monitor control** — dim a secondary monitor more than your
  primary display, or adjust all screens together with the master slider.
- **Compact Mode** — toggle between the full dashboard with live monitor
  previews and a slim floating card showing clean per-display dim sliders.
- **Tiny native footprint** — no browser engine or Electron runtime; closing to
  tray destroys the dashboard GPU window while native OS overlays keep running.

## Features

- **Compact Mode** — switch from the labeled **Compact** / **Full** pill in
  the title bar, the **Settings** toggle, or the **system tray menu** to shrink
  into a compact 340 px floating card (`Display N`, percentage readout, sun icon
  + animated slider, `All Displays` footer, and connected monitor count). Live
  preview captures pause automatically while compact.
- **Smooth spring animations** — GPU-animated toggle switches, sliders, hover
  states, and tray controls via GPUI springs.
- **Multi-monitor discovery** — EDID model names on Windows (`MSI MP223`),
  CoreGraphics display info on macOS, and `wl_output`/`xdg-output` or RandR on
  Linux.
- **Per-display dimming** — individual sliders, quick presets, and a master
  control reflecting the average when displays differ.
- **Live previews** — real monitor thumbnails refreshed every 4 seconds on
  Windows (GDI `StretchBlt`), macOS (`CGDisplay::image`), and Linux X11
  (`get_image`), straight into a GPUI `RenderImage`.
- **Zero-overhead tray idle** — when minimized to tray / menu bar, the
  dashboard GPUI window and its capture task are destroyed while native overlays
  keep running.
- **Click-through overlays**:
  - **Windows:** Win32 `WS_EX_LAYERED | TRANSPARENT | TOOLWINDOW | NOACTIVATE | TOPMOST`
  - **macOS:** AppKit borderless `NSWindow` at screen-saver level (`ignoresMouseEvents`, `NSWindowSharingType::None`)
  - **Linux:** Wayland `zwlr_layer_shell_v1` overlay surface or X11 32-bit ARGB `override_redirect` + empty XShape input mask
- **Custom tray menu / StatusNotifierItem** — pure-Rust tray integration on
  every OS (Win32 thread on Windows, AppKit `NSStatusItem` on macOS, pure-Rust
  `ksni` D-Bus SNI on Linux with no GTK dependency).
- **Single instance** — named mutex + show event on Windows; Unix domain socket
  on macOS and Linux.
- **Autostart integration** — Registry Run key (Windows), LaunchAgents plist
  (macOS), and XDG autostart `.desktop` entry (Linux).
- **Safety cap & four tints** — dimming capped at 50–95% (default 95%) with
  OLED black, warm amber, night red, and deep blue tints.

## Stack

| Layer | Windows | macOS | Linux |
| --- | --- | --- | --- |
| UI | GPUI (Direct3D 11) | GPUI (Metal) | GPUI (`wgpu`, X11 + Wayland) |
| Overlays | Win32 layered windows (`windows-sys`) | AppKit `NSWindow` (`objc2-app-kit`) | `zwlr_layer_shell_v1` / X11 ARGB + XShape |
| Tray | `tray-icon` (Win32) | `tray-icon` (AppKit main thread) | `tray-icon` (`ksni` D-Bus SNI) |
| Capture | GDI `StretchBlt` | `CGDisplay::image` | X11 `get_image` (skipped on Wayland) |
| Settings | `HKCU\Software\RYZDimmer` | `~/Library/Application Support/RYZDimmer/config.json` | `${XDG_CONFIG_HOME:-~/.config}/ryz-dimmer/config.json` |
| Autostart | `HKCU\...\CurrentVersion\Run\RYZDimmer` | `~/Library/LaunchAgents/dev.riyazz.ryzdimmer.plist` | `${XDG_CONFIG_HOME:-~/.config}/autostart/ryz-dimmer.desktop` |
| Single Instance | Named mutex + show event | Unix socket | Unix socket |

## Build

### Native build (Windows, macOS, Linux)

On **Linux (Ubuntu/Debian)**, install build libraries first:

```bash
sudo apt-get install -y \
  pkg-config libfontconfig1-dev libfreetype-dev libxkbcommon-dev \
  libxkbcommon-x11-dev libwayland-dev libxcb1-dev libxcb-shape0-dev \
  libxcb-xfixes0-dev libxcb-render0-dev libxcb-randr0-dev libxcb-xkb-dev \
  libgl1-mesa-dev libvulkan-dev
```

Then on any platform:

```bash
cargo build --release --locked
```

On Windows, the Windows SDK (`fxc.exe`) compiles GPUI's D3D11 shaders
automatically.

### Cross-compiling Windows from Linux

Requires `cargo-xwin`, `clang`, `lld-link`, `llvm-rc`, `nsis`, the
`x86_64-pc-windows-msvc` Rust target, and `GPUI_SHADERS_DIR` pointing at
precompiled D3D11 `.cso` shaders matching `gpui_renderer_d3d11`'s `shaders.hlsl`
digest (from `zed-industries/gpui` releases).

```bash
export XWIN_CROSS_COMPILER=clang
export XWIN_CACHE_DIR="$HOME/.cache/cargo-xwin"
export GPUI_SHADERS_DIR="$HOME/.cache/gpui-shaders/04db7d470236"

cargo xwin build --release --target x86_64-pc-windows-msvc
mkdir -p target/x86_64-pc-windows-msvc/release/bundle/nsis
makensis installer/ryz-dimmer.nsi
```

Outputs:

- `target/x86_64-pc-windows-msvc/release/ryz-dimmer.exe`
- `target/x86_64-pc-windows-msvc/release/bundle/nsis/RYZ Dimmer_1.2.1_x64-setup.exe`

## Measuring Live Windows Resource Usage

To compare live RAM, Private Bytes, process count, threads, handles, and CPU%
on Windows:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\measure-resources.ps1 -ExePath target\x86_64-pc-windows-msvc\release\ryz-dimmer.exe -DurationSeconds 15
```

## Layout

```
.
├── Cargo.toml
├── build.rs                 # embeds Win32 icon resource ID 1 on Windows
├── resources/app.rc
├── assets/                  # logo.png, Nasalization.ttf, icons (ico/icns/png)
├── installer/ryz-dimmer.nsi # per-user Windows NSIS installer
├── .github/workflows/
│   └── release.yml          # 3-OS release build matrix (Windows, Linux, macOS)
├── scripts/
│   └── measure-resources.ps1
└── src/
    ├── main.rs              # GPUI lifecycle, single-instance, window wiring
    ├── assets.rs            # embedded SVGs, font loader, PNG decoder
    ├── state.rs             # AppController, config saver, monitor watcher
    ├── tray.rs              # Win32 / AppKit / ksni tray backends
    ├── win32_window.rs      # cross-platform window helper dispatcher
    ├── win32_window_win.rs  # Windows HWND helpers & frame removal
    ├── config.rs            # Win32 registry / macOS & Linux JSON config
    ├── monitors.rs          # cross-platform display enumeration dispatcher
    ├── monitors_win.rs      # Windows EnumDisplayMonitors + EDID names
    ├── overlay.rs           # cross-platform overlay dispatcher (Cocoa/Wayland/X11)
    ├── overlay_win.rs       # Windows layered click-through overlays
    ├── capture.rs           # GDI / CoreGraphics / X11 thumbnail capture
    ├── autostart.rs         # Run key / LaunchAgents / XDG autostart
    ├── single_instance.rs   # mutex+event / Unix domain socket
    └── ui/
        ├── mod.rs
        ├── motion.rs        # shared animation springs & durations
        ├── theme.rs         # OLED palette, full & compact sizing helpers
        ├── slider.rs        # animated NeonSlider GPUI entity
        ├── switch.rs        # animated pill toggle switch helper
        ├── dashboard.rs     # Full dashboard, Compact Mode, Settings view
        └── tray_menu.rs     # custom tray popup with live dim slider
```

## Configuration & migration

- **Windows:** `HKCU\Software\RYZDimmer` (keeps the same value names as prior
  Tauri, Qt, and GPUI builds).
- **macOS:** `~/Library/Application Support/RYZDimmer/config.json`.
- **Linux:** `${XDG_CONFIG_HOME:-$HOME/.config}/ryz-dimmer/config.json`.

All captures and settings stay on the local machine.

## Community & License

- [MIT License](LICENSE)
- [Code of Conduct](CODE_OF_CONDUCT.md)
- [Contributing](CONTRIBUTING.md)
- [Security Policy](SECURITY.md)
- [Cite this repository](CITATION.cff)
