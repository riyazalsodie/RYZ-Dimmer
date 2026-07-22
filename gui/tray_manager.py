import os
from PyQt6.QtCore import QObject, pyqtSignal
from PyQt6.QtWidgets import QSystemTrayIcon, QMenu
from PyQt6.QtGui import QIcon, QAction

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
        self.tray_icon.setToolTip("RYZ Dimmer - Screen Dimmer Control")

        # Context Menu
        menu = QMenu()
        
        show_action = QAction("Show / Hide Dashboard", menu)
        show_action.triggered.connect(self.show_window_requested.emit)
        menu.addAction(show_action)

        menu.addSeparator()

        # Presets Submenu
        preset_menu = menu.addMenu("Master Dimmer Presets")
        for val in [0, 25, 50, 75, 90]:
            label = "Off (0%)" if val == 0 else f"{val}% Dim"
            action = QAction(label, preset_menu)
            action.triggered.connect(lambda _, v=val: self.master_dim_requested.emit(v))
            preset_menu.addAction(action)

        menu.addSeparator()

        settings_action = QAction("Settings", menu)
        settings_action.triggered.connect(self.open_settings_requested.emit)
        menu.addAction(settings_action)

        exit_action = QAction("Exit RYZ Dimmer", menu)
        exit_action.triggered.connect(self.exit_requested.emit)
        menu.addAction(exit_action)

        self.tray_icon.setContextMenu(menu)
        self.tray_icon.activated.connect(self._on_tray_activated)
        self.tray_icon.show()

    def _on_tray_activated(self, reason):
        if reason == QSystemTrayIcon.ActivationReason.Trigger:
            self.show_window_requested.emit()

    def show_message(self, title: str, message: str):
        if self.tray_icon and self.tray_icon.isVisible():
            self.tray_icon.showMessage(title, message, QSystemTrayIcon.MessageIcon.Information, 3000)
