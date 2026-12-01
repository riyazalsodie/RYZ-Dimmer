# RYZ Dimmer - Multi-Monitor Desktop Screen Dimmer

> **Rust rewrite available:** a full **Tauri 2 + React** port now lives in
> [`rust/`](rust/README.md). It keeps every feature below while dropping Python
> and Qt for native Win32 layered overlays. Build it with
> `cd rust && npm install && npm run tauri build`.

**RYZ Dimmer** is a modern, high-performance Windows application designed to dim screens across all connected monitors using frameless click-through black overlays. Styled with a custom **OLED Pitch Black & Cyber Green** theme, rounded border corners, dynamic multi-monitor detection, and system tray minimization.

![OLED Theme](assets/icon.png)

---

## Features

- 🖥️ **Multi-Monitor Display Detection**: Automatically enumerates all connected monitors, screen resolutions, geometries, refresh rates, and primary display status.
- 🎚️ **Modern Custom Sliders**: Premium custom-painted sliders (`ModernSlider`) with smooth hover and click expansion animations, custom glowing halos, and precise click-to-position behavior.
- 💡 **Tray Menu Master Slider**: Embeds a slider control directly into the system tray context menu for instant brightness changes without opening the main window, bidirectionally synchronized with the main dashboard.
- 👻 **Click-Through Windows Overlays**: Uses Win32 extended window styles (`WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOOLWINDOW`) so mouse clicks and drag operations pass 100% through the overlay onto underlying applications.
- 🛡️ **Self-Healing Always-On-Top Reinforcement**: A periodic watchdog re-applies overlay geometry, click-through styles and topmost z-order after display sleep, resolution changes, Explorer restarts or reboots. The dashboard is raised above the dimming layer so its header controls stay visible.
- 🪟 **Single Instance**: Launching the app again focuses the existing window instead of creating a duplicate that hides behind other apps.
- 🔁 **Self-Healing Autostart**: The Windows Run entry is rewritten to the current executable on launch, so autostart survives updates, moves and stale `--minimized` arguments.
- ⚙️ **Comprehensive Settings**:
  - **Auto Startup**: Option to run RYZ Dimmer automatically when Windows starts up.
  - **Minimize to System Tray**: Option to minimize to tray when closing the window.
  - **Start Minimized**: Option to launch directly into the system tray on boot.
  - **Custom Overlay Tint**: Choose between OLED Pitch Black (`#000000`), Warm Amber Eye-Care (`#1C1000`), Soft Night Red (`#1C0505`), or Deep Blue (`#000B1C`).
  - **Safety Max Dim Cap**: Prevents total dark screen lock by capping dimming (default 90%).
- 🎨 **OLED Cyber Aesthetic**: Futuristic **Nasalization** font, pitch-black background (`#000000`), vibrant neon cyber green accents (`#00FF66`), rounded corners (`16px`), glassmorphism cards, and a green-and-white shimmer animated credits section.

---

## Installation & Running

### Requirements
- Python 3.10+
- Windows 10 / Windows 11

### Setup
```bash
pip install -r requirements.txt
```

### Launch
```bash
python main.py
```

---

## Packaging into Standalone `.exe` (PyInstaller)

To build an optimized, standalone Windows `.exe` executable excluding heavy unused modules (like `numpy`, `matplotlib`, `scipy`, etc. to keep the final size around 46 MB):

```bash
pip install pyinstaller
pyinstaller --onefile --noconsole --name "RYZ Dimmer" --icon=assets/icon.ico --add-data "assets;assets" --hidden-import PyQt6.QtSvg --hidden-import PyQt6.QtNetwork --exclude-module numpy --exclude-module matplotlib --exclude-module scipy --exclude-module pandas main.py
```

Alternatively, use the local `main.spec` build profile:

```bash
pyinstaller main.spec
```

The compiled executable `RYZ Dimmer.exe` will be generated in the `dist/` directory.

---

## Generating Windows Installer (Inno Setup)

An Inno Setup script `installer.iss` is included in the project root to generate a professional setup wizard:

1. Install [Inno Setup 6](https://jrsoftware.org/isdl.php).
2. Run the compiler command:
   ```bash
   "C:\Program Files (x86)\Inno Setup 6\ISCC.exe" installer.iss
   ```
3. The setup installer `RYZ_Dimmer_Setup.exe` will be generated in the `dist/` directory.

---

## Project Structure

```
RYZ Dimmer/
├── main.py                  # Application entry point
├── requirements.txt          # Dependencies
├── README.md                # Project documentation
├── LICENSE                  # MIT License
├── installer.iss            # Inno Setup Installer configuration
├── core/
│   ├── config_manager.py    # Windows Registry configuration persistence
│   ├── monitor_manager.py   # Multi-monitor discovery and screen events
│   ├── overlay_manager.py   # Self-healing, z-order reinforced overlay engine
│   ├── autostart_manager.py # Self-healing Windows Registry autostart integration
│   ├── single_instance.py   # One running instance + "show dashboard" request
│   └── win32_utils.py       # Topmost / on-screen window helpers
├── gui/
│   ├── main_window.py       # Frameless main window & dashboard view
│   ├── monitor_card.py      # Individual monitor control card widget
│   ├── settings_view.py     # Application settings page & custom label
│   ├── slider.py            # Premium animated slider implementation
│   └── tray_manager.py      # System tray icon and custom slider action
├── styles/
│   └── theme.py             # OLED Black & Cyber Green QSS stylesheet
└── assets/
    └── icon.py              # App & Tray icon generator
```

---

## License

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.
