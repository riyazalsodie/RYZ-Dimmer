# RYZ Dimmer — Rust / Tauri 2 port

This folder is a full Rust rewrite of the original Python + PyQt6 app at the
repository root. The Python app is untouched and still works; this one is the
modern replacement.

## Stack

| Layer | Technology |
| --- | --- |
| Shell | [Tauri 2](https://tauri.app) (Rust) |
| UI | React 18 + TypeScript + Vite |
| Styling | Tailwind CSS 3 with shadcn-style primitives (Radix UI, CVA, `cn`) |
| Icons | Lucide |
| Dimming | Native Win32 layered windows via `windows-sys` (no webview overlays) |
| Settings | `HKCU\Software\RYZDimmer` (same values as the Python build) |
| Autostart | `HKCU\...\CurrentVersion\Run\RYZDimmer` (self-healing) |

The visual language — pitch black, cyber green `#00FF66`, Nasalization titles,
glass cards, animated sliders — mirrors the **RYZ Authenticator** project, which
is why the frontend uses the same Tailwind/shadcn structure.

## Why native overlays instead of Tauri windows

Each monitor gets a real `WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW |
WS_EX_NOACTIVATE | WS_EX_TOPMOST` popup window owned by a dedicated thread with
its own message pump. That means:

- zero webview processes per display (tiny CPU/RAM footprint),
- true click-through — the mouse never hits the dim layer,
- no taskbar/Alt+Tab entry,
- a 1.2s watchdog that re-applies geometry, extended styles, alpha and z-order
  after display sleep, resolution changes, Explorer restarts or a reboot,
- instant updates via a thread message when a slider moves.

The dashboard is the only webview; it is raised above the dim layers on every
watchdog tick when **Always on Top** is enabled. Monitor cards show a live
thumbnail of each real display (GDI capture → PNG). The overlays set
`WDA_EXCLUDEFROMCAPTURE`, so a thumbnail shows the untouched desktop and the
card's CSS tint previews the dim level instead of double-darkening it.

## Feature parity

- Multi-monitor discovery with EDID model names (`DELL U2720Q`, not
  "Generic PnP Monitor"), resolution, refresh rate, position and primary flag.
- Per-display dim sliders with quick presets, a one-line master control, and
  0/25/50/75/max dim-all presets in the tray menu.
- The dashboard keeps the original Qt footprint: a fixed 542×465 window that
  grows up to 1100 px wide when more monitor cards are attached.
- Tray menu: open, minimize, dim-all presets, always-on-top toggle, exit.
- Single instance: a second launch raises the running dashboard.
- Autostart with stale-path repair after updates.
- Minimize-to-tray on close, start-minimized on login.
- Safety cap (50–95%) so a display can never go completely black.
- Four overlay tints: OLED black, warm amber, night red, deep blue.
- Debounced registry writes (600 ms) so dragging a slider does not hammer the
  registry; settings are flushed on exit.

## Run

Requires Rust (MSVC toolchain), Node 18+ and the WebView2 runtime (present on
Windows 10/11).

```powershell
cd rust
npm install
npm run tauri dev
```

## Build

```powershell
cd rust
npm run tauri build
```

Outputs:

- `rust/src-tauri/target/release/ryz-dimmer.exe`
- `rust/src-tauri/target/release/bundle/nsis/RYZ Dimmer_1.1.0_x64-setup.exe`

The installer is per-user (`installMode: currentUser`) and needs no admin rights.

## Layout

```
rust/
├── index.html
├── src/
│   ├── App.tsx                     # snapshot state + command wiring
│   ├── components/
│   │   ├── TitleBar.tsx            # brand, pin, gear, min/close
│   │   ├── DisplaysView.tsx        # horizontal card strip + master bar
│   │   ├── MonitorCard.tsx         # per-display preview + slider
│   │   ├── SettingsScreen.tsx      # startup, tray, cap, tints
│   │   ├── NeonSlider.tsx          # custom glowing slider
│   │   ├── Credits.tsx             # animated R ! Y 4 Z shimmer
│   │   └── ui/                     # button, switch, tooltip, badge
│   ├── index.css                   # theme tokens, aurora, scrollbars
│   └── types.ts
└── src-tauri/
    ├── tauri.conf.json
    ├── capabilities/default.json
    └── src/
        ├── lib.rs                  # app wiring, tray, snapshot, saver threads
        ├── commands.rs             # invoke surface
        ├── config.rs               # registry config (+ legacy JSON import)
        ├── monitors.rs             # EnumDisplayMonitors + EDID names
        ├── overlay.rs              # native click-through dim layers
        ├── autostart.rs            # Run-key integration
        └── single_instance.rs      # named mutex + show event
```

## Migration notes

On first launch the Rust build imports an existing `config.json` (from the old
Python app) into the registry, then deletes the file — exactly like the Python
build's own legacy migration. Saved per-monitor dim levels are keyed by
`\\.\DISPLAYn` with EDID/name aliases, so they survive Windows renaming a panel
between boots.
