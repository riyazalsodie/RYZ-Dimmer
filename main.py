import sys
import os
from PyQt6.QtCore import Qt
from PyQt6.QtWidgets import QApplication
from PyQt6.QtGui import QIcon, QFontDatabase

# Imported explicitly so PyInstaller bundles the SVG icon engine (Qt6Svg.dll +
# qsvgicon.dll). Without this the header icons render blank in packaged builds.
import PyQt6.QtSvg  # noqa: F401

from core.config_manager import ConfigManager
from core.monitor_manager import MonitorManager
from core.overlay_manager import OverlayManager
from core.autostart_manager import AutoStartManager
from core.single_instance import SingleInstanceGuard
from gui.main_window import MainWindow
from gui.tray_manager import TrayManager
from assets.icon import generate_icons

INSTANCE_KEY = "RYZ_Dimmer_SingleInstance_v2"


def main():
    # Enable High DPI Crisp Scaling Policy BEFORE QApplication instantiation
    if hasattr(Qt, "HighDpiScaleFactorRoundingPolicy"):
        QApplication.setHighDpiScaleFactorRoundingPolicy(
            Qt.HighDpiScaleFactorRoundingPolicy.PassThrough
        )

    app = QApplication(sys.argv)
    app.setApplicationName("RYZ Dimmer")
    app.setOrganizationName("RYZ Studio")
    app.setQuitOnLastWindowClosed(False)

    # Only one copy may run. A second launch asks the existing window to come
    # to the front (instead of creating a duplicate window that hides behind).
    instance = SingleInstanceGuard(INSTANCE_KEY)
    if not instance.is_primary:
        print("[main] Another RYZ Dimmer instance is already running - showing it.")
        return 0

    # Ensure assets/icons exist
    assets_dir = os.path.join(os.path.dirname(__file__), "assets")
    icon_png, icon_ico = generate_icons(assets_dir)

    app_icon = QIcon(icon_ico if os.path.exists(icon_ico) else icon_png)
    app.setWindowIcon(app_icon)

    # Load custom Nasalization font to ensure it works even if not installed on the system
    font_path = os.path.join(assets_dir, "nasalization.ttf")
    if os.path.exists(font_path):
        font_id = QFontDatabase.addApplicationFont(font_path)
        if font_id != -1:
            loaded_families = QFontDatabase.applicationFontFamilies(font_id)
            if loaded_families:
                print(f"[main] Loaded custom font family: {loaded_families[0]}")
            else:
                print("[main] Loaded custom font nasalization.ttf (no family name returned)")
        else:
            print("[main] Warning: Failed to load custom font nasalization.ttf")
    else:
        print("[main] Warning: nasalization.ttf not found in assets")

    # Initialize Core Managers
    config_manager = ConfigManager()
    monitor_manager = MonitorManager()
    overlay_manager = OverlayManager(config_manager, monitor_manager)

    # Self-heal the Windows startup entry: repairs a stale exe path after an
    # update/move and removes leftover entries when autostart is disabled.
    # (Only when frozen, so running from source never hijacks the installed app.)
    if getattr(sys, "frozen", False):
        AutoStartManager.sync_autostart(bool(config_manager.get("auto_start", False)))

    # Initialize Main Window
    main_window = MainWindow(config_manager, monitor_manager, overlay_manager)

    # Initialize System Tray
    initial_dim = config_manager.get("master_dimmer", 0)
    max_limit = config_manager.get("max_dim_limit", 95)
    tray_manager = TrayManager(
        icon_ico if os.path.exists(icon_ico) else icon_png,
        initial_dim=initial_dim,
        max_limit=max_limit,
        always_on_top=main_window.always_on_top,
    )

    # Connect Tray Signals
    def show_and_activate():
        main_window.show_and_activate()

    tray_manager.show_window_requested.connect(show_and_activate)
    tray_manager.minimize_requested.connect(main_window.hide)
    tray_manager.always_on_top_toggled.connect(main_window.set_always_on_top)
    main_window.always_on_top_changed.connect(tray_manager.set_always_on_top_state)
    tray_manager.dim_all_requested.connect(main_window.set_all_monitors)
    tray_manager.exit_requested.connect(lambda: (overlay_manager.close_all(), app.exit(0)))

    # Keep the tray menu above the topmost dimming overlays while it is open.
    if tray_manager.menu is not None:
        tray_manager.menu.aboutToShow.connect(overlay_manager.pause_raises)
        tray_manager.menu.aboutToHide.connect(overlay_manager.resume_raises)

    # A second launch (shortcut / Run key / double-click) raises this window.
    instance.show_requested.connect(show_and_activate)
    instance.start_polling()

    # Bidirectional synchronization: Main Window master slider updates Tray slider
    main_window.master_slider.valueChanged.connect(tray_manager.set_slider_value)

    # Check start minimized argument or config setting. If the tray is not
    # ready yet (Explorer can still be starting at login), show the dashboard
    # so the app can never end up running invisibly.
    start_minimized = ("--minimized" in sys.argv) or config_manager.get("start_minimized", False)
    if not start_minimized or not tray_manager.is_ready:
        main_window.show()
        # Guarantee the window is on-screen and above startup apps even if
        # Windows refuses it foreground focus during login.
        main_window.enforce_visible()
    else:
        tray_manager.show_message("RYZ Dimmer", "Application started minimized in system tray.")

    sys.exit(app.exec())
    return 0


if __name__ == "__main__":
    main()
