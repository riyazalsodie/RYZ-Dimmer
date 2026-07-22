# RYZ Dimmer - Multi-Monitor Desktop Screen Dimmer

**RYZ Dimmer** is a modern, high-performance Python application designed to dim screens across all connected monitors using frameless click-through black overlays. Styled with a custom **OLED Black & Cyber Green** theme, rounded border corners, dynamic multi-monitor detection, and system tray minimization.

![OLED Theme](assets/icon.png)

---

## Features

- 🖥️ **Multi-Monitor Display Detection**: Automatically enumerates all connected monitors, screen resolutions, geometries, refresh rates, and primary display status.
- 🎚️ **Horizontal Scrollable Monitor Cards**: Clean horizontal scroll container displaying individual cards for each monitor with sliders, quick presets (0%, 25%, 50%, 75%, 90%), live screen preview, and toggle switches.
- 👻 **Click-Through Windows Overlays**: Uses Win32 extended window styles (`WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOOLWINDOW`) so mouse clicks and drag operations pass 100% through the overlay onto underlying applications without interference.
- ⚙️ **Comprehensive Settings**:
  - **Auto Startup**: Option to run RYZ Dimmer automatically when Windows starts up.
  - **Minimize to System Tray**: Option to minimize to tray when closing the window.
  - **Start Minimized**: Option to launch directly into the system tray on boot.
  - **Click-Through Toggle**: Enable or disable mouse click pass-through.
  - **Custom Overlay Tint**: Choose between OLED Pitch Black (`#000000`), Warm Amber Eye-Care (`#1C1000`), Soft Night Red (`#1C0505`), or Deep Blue (`#000B1C`).
  - **Safety Max Dim Cap**: Prevents total dark screen lock by capping dimming (default 90%).
- 🎨 **OLED Cyber Aesthetic**: Sleek pitch-black background (`#050505`), vibrant neon cyber green accents (`#00FF66`), rounded corners (`16px`), glassmorphism cards, and custom green scrollbars.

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

To build a single standalone Windows `.exe` executable without needing Python installed:

```bash
pip install pyinstaller
pyinstaller --noconsole --onefile --icon=assets/icon.ico --add-data "assets;assets" main.py --name "RYZ_Dimmer"
```

The compiled `RYZ_Dimmer.exe` will be generated in the `dist/` directory.

---

## Project Structure

```
RYZ Dimmer/
├── main.py                  # Application entry point
├── requirements.txt          # Dependencies
├── README.md                # Project documentation
├── core/
│   ├── config_manager.py    # JSON configuration persistence
│   ├── monitor_manager.py   # Multi-monitor discovery and screen events
│   ├── overlay_manager.py   # Click-through frameless overlay engine
│   └── autostart_manager.py # Windows Registry autostart integration
├── gui/
│   ├── main_window.py       # Frameless main window & dashboard view
│   ├── monitor_card.py      # Individual monitor control card widget
│   ├── settings_view.py     # Application settings page
│   └── tray_manager.py      # System tray icon and context menu
├── styles/
│   └── theme.py             # OLED Black & Cyber Green QSS stylesheet
└── assets/
    └── icon.py              # App & Tray icon generator
```
