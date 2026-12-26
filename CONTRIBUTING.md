# Contributing to RYZ Dimmer

Thank you for your interest in contributing to **RYZ Dimmer**. Contributions—bug
reports, multi-monitor edge-case fixes, UI polish, documentation, and
performance improvements—are welcome.

## Ground Rules

1. **Keep it lightweight and local.** No telemetry, no analytics, no WebView2,
   no network calls, and no unnecessary background CPU usage when idle.
2. **Preserve user settings.** Settings live in `HKCU\Software\RYZDimmer` and
   must stay compatible with existing dim levels, caps, tints, and window
   positions.
3. **Keep the build clean.** Verify compilation and unit tests before opening a
   pull request.
4. **No secrets or local artifacts.** Do not commit credentials, signing keys,
   build outputs (`target/`), or local caches.
5. **Be respectful.** Participation is governed by our
   [Code of Conduct](CODE_OF_CONDUCT.md).

## Development Setup

### On Windows (native)

Install Rust (MSVC toolchain) and the Windows SDK (`fxc.exe` compiles GPUI's
D3D11 shaders automatically):

```powershell
cargo check
cargo test
cargo build --release
```

### Cross-compiling from Linux

Install `cargo-xwin`, `clang`, `lld-link`, `llvm-rc`, `nsis`, and the
`x86_64-pc-windows-msvc` Rust target, then point `GPUI_SHADERS_DIR` at the
precompiled D3D11 `.cso` shaders matching the pinned `gpui_renderer_d3d11`
shader digest:

```bash
export XWIN_CROSS_COMPILER=clang
export XWIN_CACHE_DIR="$HOME/.cache/cargo-xwin"
export GPUI_SHADERS_DIR="$HOME/.cache/gpui-shaders/04db7d470236"

cargo xwin check --target x86_64-pc-windows-msvc
cargo xwin test --no-run --target x86_64-pc-windows-msvc
cargo xwin build --release --target x86_64-pc-windows-msvc
makensis installer/ryz-dimmer.nsi
```

## Project Layout

| Area | Location |
| --- | --- |
| App lifecycle, single-instance, window wiring | `src/main.rs` |
| Win32 overlays, monitors, capture, autostart | `src/overlay.rs`, `src/monitors.rs`, `src/capture.rs`, `src/autostart.rs` |
| Frameless windowing & DWM handling | `src/win32_window.rs` |
| Controller state, registry persistence, tray | `src/state.rs`, `src/config.rs`, `src/tray.rs` |
| Embedded SVGs, font loader, logo downsampling | `src/assets.rs` |
| GPUI UI components & spring motion | `src/ui/` |
| Windows icon resource & installer | `build.rs`, `resources/app.rc`, `installer/ryz-dimmer.nsi` |
| Resource benchmarking script | `scripts/measure-resources.ps1` |

## Submitting Changes

1. Fork or branch from `main` using a descriptive branch name (e.g.
   `fix/monitor-hotplug` or `feat/tray-shortcut`).
2. Keep pull requests focused and include clear reproduction or verification
   notes (especially Windows version, DPI scaling, and monitor setup for UI or
   overlay changes).
3. Ensure `cargo check`, `cargo test` (or `cargo xwin check` /
   `cargo xwin test --no-run` on Linux), and `cargo build --release` succeed
   with no new warnings.

## Security Issues

Please do not open a public issue for security vulnerabilities. Follow the
instructions in [SECURITY.md](SECURITY.md).
