import sys
from typing import List, Dict
from PyQt6.QtCore import QObject, pyqtSignal
from PyQt6.QtGui import QGuiApplication, QScreen

if sys.platform == "win32":
    try:
        import win32api
    except ImportError:
        win32api = None
else:
    win32api = None

class MonitorInfo:
    def __init__(self, screen: QScreen, index: int):
        self.screen = screen
        self.index = index
        self.name = screen.name()
        self.geometry = screen.geometry()
        self.is_primary = (screen == QGuiApplication.primaryScreen())
        self.width = self.geometry.width()
        self.height = self.geometry.height()
        self.x = self.geometry.x()
        self.y = self.geometry.y()
        self.refresh_rate = int(screen.refreshRate())
        
        # Determine human readable monitor model name
        self.model_name = self._get_friendly_name()

    def _get_friendly_name(self) -> str:
        """Retrieves actual hardware model / device name of the monitor."""
        manu = self.screen.manufacturer()
        model = self.screen.model()
        
        if manu and model and manu != "Unknown" and model != "Unknown":
            return f"{manu} {model}"
        elif model and model != "Unknown":
            return model
            
        if sys.platform == "win32" and win32api:
            try:
                # Enumerate display device monitor string
                dev = win32api.EnumDisplayDevices(self.name, 0)
                if dev and dev.DeviceString:
                    return dev.DeviceString
            except Exception:
                pass
                
        # Clean fallback for Windows screen names like \\.\DISPLAY1
        clean_name = self.name.replace("\\\\.\\", "").replace("DISPLAY", "Display ")
        return f"Monitor ({clean_name})"

    def to_dict(self) -> dict:
        return {
            "index": self.index,
            "name": self.name,
            "model_name": self.model_name,
            "is_primary": self.is_primary,
            "resolution": f"{self.width}x{self.height}",
            "position": f"({self.x}, {self.y})",
            "refresh_rate": f"{self.refresh_rate} Hz"
        }

class MonitorManager(QObject):
    screens_changed = pyqtSignal()

    def __init__(self):
        super().__init__()
        app = QGuiApplication.instance()
        if app:
            app.screenAdded.connect(self._on_screens_changed)
            app.screenRemoved.connect(self._on_screens_changed)
            app.primaryScreenChanged.connect(self._on_screens_changed)

    def _on_screens_changed(self, *args):
        self.screens_changed.emit()

    def get_monitors(self) -> List[MonitorInfo]:
        screens = QGuiApplication.screens()
        monitors = []
        for idx, screen in enumerate(screens):
            monitors.append(MonitorInfo(screen, idx + 1))
        return monitors

    def get_monitor_by_name(self, name: str) -> MonitorInfo | None:
        for m in self.get_monitors():
            if m.name == name:
                return m
        return None
