# RYZ Dimmer — Multi-Monitor Screen Dimmer

A Windows desktop dimmer that drops a frameless, click-through, always-on-top
layer over every connected display. Built in **Rust + Tauri 2** with a React
dashboard styled in the RYZ **OLED Pitch Black & Cyber Green** theme.

> This is the Rust/Tauri 2 rewrite that replaced the original Python + PyQt6
> build. The Python version remains available in git history.

## Features

- **Multi-monitor discovery** — EDID model names (`MSI MP223`, not "Generic PnP
  Monitor"), resolution, refresh rate, position and primary flag.
- **Per-display dimming** — individual sliders, quick presets, and a one-line
  master control. The master reflects the average when displays differ.
- **Live previews** — each card shows a real thumbnail of that monitor, refreshed
  every 4 seconds. Dim layers exclude themselves from capture, so previews are
  never double-darkened.
- **Click-through overlays** — native `WS_EX_LAYERED | TRANSPARENT | TOOLWINDOW |
  NOACTIVATE | TOPMOST` windows. Mouse input passes 100% through to whatever is
  underneath.
- **Self-healing** — a 1.2 s watchdog re-applies geometry, extended styles, alpha
  and z-order after display sleep, resolution changes, Explorer restarts or a
  reboot.
- **Tray menu** — a custom pitch-black menu matching the original Qt build:
  open, minimize, always-on-top, a live dim slider embedded in the menu, and
  exit. Native Win32 menus cannot host sliders, so this is a small frameless
  Tauri popup positioned above the notification area; the overlay watchdog
  pauses its z-order raises while the menu is open.
- **Single instance** — a second launch raises the running dashboard via a named
  kernel event instead of creating a duplicate tray.
- **Self-healing autostart** — the Run-key entry is rewritten to the current
  executable on launch, so updates and moves cannot leave a dead command.
- **Safety cap** — dimming is capped (50–95%, default 95%) so a screen can never
  become fully black.
- **Four overlay tints** — OLED black, warm amber, night red, deep blue.
- **Compact dashboard** — the original 542×465 footprint, auto-growing up to
  1100 px for more monitor cards. Minimize-to-tray, start-minimized, and an
  always-on-top pin.

## Stack

| Layer | Technology |
| --- | --- |
| Shell | [Tauri 2](https://tauri.app) (Rust) |
| UI | React 18 + TypeScript + Vite |
| Styling | Tailwind CSS 3 with shadcn-style primitives (Radix UI, CVA, `cn`) |
| Icons | Lucide |
| Dimming | Native Win32 layered windows via `windows-sys` |
| Capture | GDI `StretchBlt` → PNG data URLs |
| Settings | `HKCU\Software\RYZDimmer` |
| Autostart | `HKCU\...\CurrentVersion\Run\RYZDimmer` |

## Why native overlays instead of webview windows

Each monitor gets a real layered popup window owned by a dedicated thread with
its own message pump. That means:

- zero webview processes per display (tiny CPU/RAM footprint for the overlays),
- true click-through — the mouse never hits the dim layer,
- no taskbar or Alt+Tab entry,
- a watchdog that restores the layer after display sleep, resolution changes,
  Explorer restarts or a reboot,
- instant updates via a thread message when a slider moves.

The dashboard is the only webview; it is raised above the dim layers on every
watchdog tick when **Always on Top** is enabled. Monitor thumbnails use GDI
capture, and the overlays set `WDA_EXCLUDEFROMCAPTURE` so previews show the
untouched desktop rather than a double-dimmed one.

## Run

Requires Rust (MSVC toolchain), Node 18+ and the WebView2 runtime (preinstalled
on Windows 10 2004+ and Windows 11).

```powershell
npm install
npm run tauri dev
```

## Build

```powershell
npm run tauri build
```

Outputs:

- `src-tauri/target/release/ryz-dimmer.exe`
- `src-tauri/target/release/bundle/nsis/RYZ Dimmer_1.1.0_x64-setup.exe`

The NSIS installer is per-user (`installMode: currentUser`) and needs no admin
rights.

## Layout

```
.
├── index.html
├── package.json
├── vite.config.ts
├── tailwind.config.js
├── public/                      # logo + Nasalization font
├── src/
│   ├── App.tsx                  # snapshot state + command wiring
│   ├── components/
│   │   ├── TitleBar.tsx         # brand, pin, settings gear, min/close
│   │   ├── DisplaysView.tsx     # horizontal card strip + master bar
│   │   ├── MonitorCard.tsx      # live preview, slider, presets
│   │   ├── SettingsScreen.tsx   # startup, tray, cap, tints
│   │   ├── TrayMenu.tsx         # custom tray menu with live dim slider
│   │   ├── NeonSlider.tsx       # custom glowing slider
│   │   ├── Credits.tsx
│   │   └── ui/                  # button, switch, tooltip, badge
│   ├── index.css
│   └── types.ts
└── src-tauri/
    ├── tauri.conf.json
    ├── capabilities/default.json
    └── src/
        ├── lib.rs               # app wiring, tray, snapshot, workers
        ├── commands.rs          # invoke surface
        ├── config.rs            # registry config (+ legacy JSON import)
        ├── monitors.rs          # EnumDisplayMonitors + EDID names
        ├── overlay.rs           # native click-through dim layers
        ├── capture.rs           # live monitor thumbnails
        ├── autostart.rs         # Run-key integration
        └── single_instance.rs   # named mutex + show event
```

## Configuration & migration

Settings live in `HKCU\Software\RYZDimmer` using the same value names as the
original app, so existing dim levels, caps and tints carry over. On first launch
a legacy `config.json` is imported and removed. Per-monitor levels are keyed by
`\\.\DISPLAYn` with EDID/name aliases, so they survive Windows renaming a panel
between boots.

## Notes

- Windows-only (Win32 overlays and registry integration).
- The NSIS installer bootstraps the WebView2 runtime if it is missing.
- All captures and settings stay on the local machine.
