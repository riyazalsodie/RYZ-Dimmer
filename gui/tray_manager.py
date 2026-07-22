import os
from PyQt6.QtCore import QObject, pyqtSignal, Qt
from PyQt6.QtWidgets import QSystemTrayIcon, QMenu
from PyQt6.QtGui import QIcon, QAction

from styles.theme import STYLESHEET

class TrayManager(QObject):
    show_window_requested = pyqtSignal()
    open_settings_requested = pyqtSignal()
    master_dim_requested = pyqtSignal(int)
    exit_requested = pyqtSignal()

    def __init__(self, icon_path: str, parent=None):
        super().__init__(parent)
        self.icon_path = icon_path
        self.tray_icon = None
        self.init_tray()

    def init_tray(self):
        if not QSystemTrayIcon.isSystemTrayAvailable():
            print("[TrayManager] System tray unavailable")
            return

        icon = QIcon(self.icon_path)
        self.tray_icon = QSystemTrayIcon(icon)
        self.tray_icon.setToolTip("RYZ Dimmer — Screen Dimmer Control")

        # Context Menu with OLED Black & Cyber Green Styling
        menu = QMenu()
        menu.setObjectName("TrayContextMenu")
        self._style_menu(menu)

        # Header Title (Disabled decorative item)
        title_action = QAction("⚡ RYZ DIMMER", menu)
        title_action.setEnabled(False)
        menu.addAction(title_action)

        menu.addSeparator()

        show_action = QAction("🖥️ Open Dashboard", menu)
        show_action.triggered.connect(self.show_window_requested.emit)
        menu.addAction(show_action)

        menu.addSeparator()

        # Presets Submenu
        preset_menu = menu.addMenu("🌙 Quick Dim Presets")
        self._style_menu(preset_menu)

        for val in [0, 25, 50, 75, 90]:
            label = "☀️ Turn Off Dimmer (0%)" if val == 0 else f"🌙 Dim {val}%"
            action = QAction(label, preset_menu)
            action.triggered.connect(lambda _, v=val: self.master_dim_requested.emit(v))
            preset_menu.addAction(action)

        menu.addSeparator()

        settings_action = QAction("⚙️ Settings", menu)
        settings_action.triggered.connect(self.open_settings_requested.emit)
        menu.addAction(settings_action)

        menu.addSeparator()

        exit_action = QAction("✕ Exit RYZ Dimmer", menu)
        exit_action.triggered.connect(self.exit_requested.emit)
        menu.addAction(exit_action)

        self.tray_icon.setContextMenu(menu)
        self.tray_icon.activated.connect(self._on_tray_activated)
        self.tray_icon.show()

    def _style_menu(self, menu: QMenu):
        """Applies rounded corners and OLED Cyber Green styling to context menu popups."""
        menu.setWindowFlags(menu.windowFlags() | Qt.WindowType.FramelessWindowHint | Qt.WindowType.NoDropShadowWindowHint)
        menu.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground, True)
        menu.setStyleSheet(STYLESHEET)

    def _on_tray_activated(self, reason):
        if reason == QSystemTrayIcon.ActivationReason.Trigger:
            self.show_window_requested.emit()

    def show_message(self, title: str, message: str):
        if self.tray_icon and self.tray_icon.isVisible():
            self.tray_icon.showMessage(title, message, QSystemTrayIcon.MessageIcon.Information, 3000)
