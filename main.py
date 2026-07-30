import sys
import os
from PyQt6.QtCore import Qt
from PyQt6.QtWidgets import QApplication
from PyQt6.QtGui import QIcon, QFontDatabase

from core.config_manager import ConfigManager
from core.monitor_manager import MonitorManager
from core.overlay_manager import OverlayManager
from gui.main_window import MainWindow
from gui.tray_manager import TrayManager
from assets.icon import generate_icons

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

    # Initialize Main Window
    main_window = MainWindow(config_manager, monitor_manager, overlay_manager)
    
    # Initialize System Tray
    initial_dim = config_manager.get("master_dimmer", 0)
    max_limit = config_manager.get("max_dim_limit", 95)
    tray_manager = TrayManager(
        icon_ico if os.path.exists(icon_ico) else icon_png,
        initial_dim=initial_dim,
        max_limit=max_limit
    )
    
    # Connect Tray Signals
    def show_and_activate():
        main_window.showNormal()
        main_window.raise_()
        main_window.activateWindow()

    tray_manager.show_window_requested.connect(show_and_activate)
    tray_manager.dim_all_requested.connect(main_window.set_all_monitors)
    tray_manager.exit_requested.connect(lambda: (overlay_manager.close_all(), app.quit()))

    # Bidirectional synchronization: Main Window master slider updates Tray slider
    main_window.master_slider.valueChanged.connect(tray_manager.set_slider_value)

    # Check start minimized argument or config setting
    start_minimized = ("--minimized" in sys.argv) or config_manager.get("start_minimized", False)
    if not start_minimized:
        main_window.show()
    else:
        tray_manager.show_message("RYZ Dimmer", "Application started minimized in system tray.")

    sys.exit(app.exec())

if __name__ == "__main__":
    main()
