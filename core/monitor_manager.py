import sys
from typing import List, Dict
from PyQt6.QtCore import QObject, pyqtSignal
from PyQt6.QtGui import QGuiApplication, QScreen

if sys.platform == "win32":
    try:
        import win32api
        import win32com.client
    except ImportError:
        win32api = None
        win32com = None
else:
    win32api = None
    win32com = None

def get_wmi_monitor_names() -> List[str]:
    """Queries WMI WmiMonitorID to read real hardware model names directly from monitor EDID firmware chips."""
    names = []
    if sys.platform != "win32":
        return names
    try:
        wmi = win32com.client.GetObject("winmgmts:\\\\.\\root\\wmi")
        monitors = wmi.ExecQuery("SELECT * FROM WmiMonitorID")
        for m in monitors:
            name_chars = getattr(m, "UserFriendlyName", None)
            if name_chars:
                name_str = "".join(chr(c) for c in name_chars if c > 0).strip()
                if name_str and name_str.lower() not in ["generic pnp monitor", "generic pnp", "standard monitor"]:
                    names.append(name_str)
    except Exception:
        pass
    return names

class MonitorInfo:
    def __init__(self, screen: QScreen, index: int, wmi_name: str = ""):
        self.screen = screen
        self.index = index
        self.wmi_name = wmi_name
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

    def _clean_model_string(self, raw_str: str) -> str:
        """Purges OS driver vendor artifacts like 'osoft', 'Microsoft', 'Generic PnP' from monitor name."""
        if not raw_str:
            return ""
        
        garbage_terms = [
            "microsoft", "osoft", "generic", "pnp", "plug", "play",
            "standard", "unknown", "(standard monitor types)"
        ]
        
        words = raw_str.split()
        clean_words = []
        for w in words:
            w_lower = w.lower()
            if w_lower not in garbage_terms and not any(g in w_lower for g in ["microsoft", "osoft"]):
                clean_words.append(w)
                
        if clean_words:
            return " ".join(clean_words)
        return raw_str

    def _get_friendly_name(self) -> str:
        """Retrieves actual hardware model / device name of the monitor without generic OS driver prefixes."""
        manu = (self.screen.manufacturer() or "").strip()
        model = (self.screen.model() or "").strip()
        
        generic_vendors = ["microsoft", "osoft", "generic", "standard", "unknown", "(standard monitor types)"]
        
        # 1. Try WMI EDID decoded UserFriendlyName if available
        if self.wmi_name:
            clean_wmi = self._clean_model_string(self.wmi_name)
            if clean_wmi and clean_wmi.lower() not in generic_vendors:
                return clean_wmi

        # 2. Try screen.model() and screen.manufacturer()
        if model:
            clean_mod = self._clean_model_string(model)
            if clean_mod and clean_mod.lower() not in generic_vendors:
                if manu and manu.lower() not in generic_vendors:
                    clean_manu = self._clean_model_string(manu)
                    if clean_manu and not clean_mod.lower().startswith(clean_manu.lower()):
                        return f"{clean_manu} {clean_mod}"
                return clean_mod

        # 3. Try Win32 EnumDisplayDevices
        if sys.platform == "win32" and win32api:
            try:
                dev = win32api.EnumDisplayDevices(self.name, 0)
                if dev and dev.DeviceString:
                    device_str = dev.DeviceString.strip()
                    clean_dev = self._clean_model_string(device_str)
                    if clean_dev and clean_dev.lower() not in generic_vendors:
                        return clean_dev
            except Exception:
                pass

        # 4. Fallback: If generic PnP monitor, format cleanly
        clean_name = self.name.replace("\\\\.\\", "").replace("DISPLAY", "Display ")
        return f"Generic PnP Monitor"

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
        wmi_names = get_wmi_monitor_names()
        monitors = []
        for idx, screen in enumerate(screens):
            wmi_name = wmi_names[idx] if idx < len(wmi_names) else ""
            monitors.append(MonitorInfo(screen, idx + 1, wmi_name))
        return monitors

    def get_monitor_by_name(self, name: str) -> MonitorInfo | None:
        for m in self.get_monitors():
            if m.name == name:
                return m
        return None
