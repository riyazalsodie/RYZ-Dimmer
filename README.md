# RYZ Dimmer — Multi-Monitor Screen Dimmer

A Windows desktop dimmer that drops a frameless, click-through, always-on-top
layer over every connected display. Built in **pure Rust + [GPUI](https://gpui.rs)**
(Direct3D 11) styled in the RYZ **OLED Pitch Black & Cyber Green** theme.

> This is the pure Rust / GPUI rewrite that replaced the earlier Tauri 2 + React
> build (and the original Python + PyQt6 build before it). Previous versions
> remain available in git history.

## Features

- **Multi-monitor discovery** — EDID model names (`MSI MP223`, not "Generic PnP
  Monitor"), resolution, refresh rate, position and primary flag.
- **Per-display dimming** — individual sliders, quick presets, and a one-line
  master control. The master reflects the average when displays differ.
- **Live previews** — each card shows a real thumbnail of that monitor, refreshed
  every 4 seconds via GDI `StretchBlt` straight into a GPUI `RenderImage` (zero
  PNG encoding, zero Base64, zero IPC). Dim layers exclude themselves from capture.
- **Zero-overhead tray idle** — when minimized to tray, the dashboard GPUI window
  and its live-capture task are destroyed completely, dropping all GPU textures
  while native Win32 overlays continue running.
- **Click-through overlays** — native `WS_EX_LAYERED | TRANSPARENT | TOOLWINDOW |
  NOACTIVATE | TOPMOST` windows. Mouse input passes 100% through to whatever is
  underneath.
- **Self-healing** — a 1.2 s watchdog re-applies geometry, extended styles, alpha
  and z-order after display sleep, resolution changes, Explorer restarts or a
  reboot.
- **Custom tray menu** — a frameless pitch-black GPUI popup positioned above the
  notification area with a live dim slider, open/minimize, always-on-top toggle,
  and exit. The overlay watchdog pauses z-order raises while the menu is open.
- **Single instance** — a second launch raises the running dashboard via a named
  kernel event instead of creating a duplicate tray.
- **Self-healing autostart** — the Run-key entry is rewritten to the current
  executable on launch, so updates and moves cannot leave a dead command.
- **Safety cap** — dimming is capped (50–95%, default 95%) so a screen can never
  become fully black.
- **Four overlay tints** — OLED black, warm amber, night red, deep blue.
- **No WebView2 / no Node.js** — single self-contained native Windows binary.

## Stack

| Layer | Technology |
| --- | --- |
| UI | [GPUI](https://gpui.rs) (Rust, Direct3D 11 + DirectWrite + DirectComposition) |
| Overlays | Native Win32 layered windows via `windows-sys` |
| Tray | `tray-icon` on a dedicated Win32 message-pump thread |
| Capture | GDI `StretchBlt` → raw BGRA8 `gpui::RenderImage` |
| Icons / Font | Embedded inline SVGs + `Nasalization.ttf` |
| Settings | `HKCU\Software\RYZDimmer` |
| Autostart | `HKCU\...\CurrentVersion\Run\RYZDimmer` |

## Build

### On Windows (native)

Requires Rust (MSVC toolchain) and the Windows SDK (`fxc.exe` compiles GPUI's
D3D11 shaders automatically).

```powershell
cargo build --release
```

### Cross-compiling from Linux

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
- `target/x86_64-pc-windows-msvc/release/bundle/nsis/RYZ Dimmer_1.1.0_x64-setup.exe`

The NSIS installer is per-user (`RequestExecutionLevel user`), needs no admin
rights, and requires no WebView2 runtime download.

## Measuring Live Windows Resource Usage

To compare live RAM, Private Bytes, process count, threads, handles, and CPU%
between this GPUI build and the previous Tauri 2 build on Windows:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\measure-resources.ps1 -ExePath target\x86_64-pc-windows-msvc\release\ryz-dimmer.exe -DurationSeconds 15
```

## Layout

```
.
├── Cargo.toml
├── build.rs                 # embeds Win32 icon resource ID 1
├── resources/app.rc
├── assets/                  # logo.png, Nasalization.ttf, icon.ico / PNGs
├── installer/ryz-dimmer.nsi # per-user NSIS installer
├── scripts/
│   └── measure-resources.ps1
└── src/
    ├── main.rs              # GPUI lifecycle, single-instance, window wiring
    ├── assets.rs            # embedded SVGs, font loader, PNG decoder
    ├── state.rs             # AppController, config saver, monitor watcher
    ├── tray.rs              # dedicated Win32 system tray thread
    ├── win32_window.rs      # HWND helpers, topmost, clamping, focus, open_url
    ├── config.rs            # registry config (+ legacy JSON import)
    ├── monitors.rs          # EnumDisplayMonitors + EDID names
    ├── overlay.rs           # native click-through dim layers
    ├── capture.rs           # GDI StretchBlt → BGRA8 RenderImage
    ├── autostart.rs         # Run-key integration
    ├── single_instance.rs   # named mutex + show event
    └── ui/
        ├── mod.rs
        ├── theme.rs         # OLED black / cyber green palette & sizing
        ├── slider.rs        # custom NeonSlider GPUI entity
        ├── switch.rs        # pill toggle switch helper
        ├── dashboard.rs     # Title bar, Displays view, Settings view
        └── tray_menu.rs     # custom tray popup with live dim slider
```

## Configuration & migration

Settings live in `HKCU\Software\RYZDimmer` using the same value names as the
previous Tauri and Qt builds, so existing dim levels, caps, tints, and window
positions carry over unchanged.

## Notes

- Windows-only (Direct3D 11, Win32 overlays, and registry integration).
- All captures and settings stay on the local machine.

## Community & License

- [MIT License](LICENSE)
- [Code of Conduct](CODE_OF_CONDUCT.md)
- [Contributing](CONTRIBUTING.md)
- [Security Policy](SECURITY.md)
- [Cite this repository](CITATION.cff)
