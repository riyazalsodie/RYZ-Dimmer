import sys
import ctypes
from typing import Dict
from PyQt6.QtCore import Qt, QRect, QTimer
from PyQt6.QtWidgets import QWidget
from PyQt6.QtGui import QColor, QPainter, QBrush

# Windows API Constants for click-through frameless overlay
GWL_EXSTYLE = -20
WS_EX_LAYERED = 0x00080000
WS_EX_TRANSPARENT = 0x00000020
WS_EX_TOOLWINDOW = 0x00000080
WS_EX_NOACTIVATE = 0x08000000

SWP_NOMOVE = 0x0002
SWP_NOSIZE = 0x0001
SWP_NOZORDER = 0x0004
SWP_FRAMECHANGED = 0x0020

class DimmerOverlayWindow(QWidget):
    """Full-screen frameless overlay window covering a single monitor."""
    def __init__(self, geometry: QRect, color_hex: str = "#000000"):
        super().__init__()
        self.color_hex = color_hex
        self.current_dim_level = 0  # 0 - 95

        # Frameless, Always on Top, Tool Window (no taskbar icon), No Focus
        self.setWindowFlags(
            Qt.WindowType.FramelessWindowHint |
            Qt.WindowType.WindowStaysOnTopHint |
            Qt.WindowType.Tool |
            Qt.WindowType.WindowDoesNotAcceptFocus |
            Qt.WindowType.WindowTransparentForInput
        )

        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground, True)
        self.setAttribute(Qt.WidgetAttribute.WA_ShowWithoutActivating, True)
        self.setAttribute(Qt.WidgetAttribute.WA_TransparentForMouseEvents, True)

        self.setGeometry(geometry)

        # Periodically ensure overlay stays on top (prevents going behind windows when switching apps)
        self.topmost_timer = QTimer(self)
        self.topmost_timer.timeout.connect(self.keep_on_top)
        self.topmost_timer.start(1000)

    def paintEvent(self, event):
        """Paints the translucent dimming overlay onto the window rect."""
        if self.current_dim_level <= 0:
            return

        painter = QPainter(self)
        painter.setRenderHint(QPainter.RenderHint.Antialiasing, False)
        
        qcolor = QColor(self.color_hex)
        alpha = int((self.current_dim_level / 100.0) * 255)
        overlay_color = QColor(qcolor.red(), qcolor.green(), qcolor.blue(), alpha)

        painter.fillRect(self.rect(), overlay_color)

    def set_dim_level(self, dim_level: int):
        """Sets dimming percentage (0 = no dimming, 95 = 95% opacity)."""
        self.current_dim_level = max(0, min(dim_level, 95))
        
        if self.current_dim_level <= 0:
            self.hide()
        else:
            self.update()  # Trigger repaint
            if not self.isVisible():
                self.show()
                self.raise_()
                if sys.platform == "win32":
                    self.apply_win32_styles()
                self.keep_on_top()

    def set_overlay_color(self, hex_color: str):
        self.color_hex = hex_color
        if self.isVisible():
            self.update()

    def keep_on_top(self):
        """Forces the window to stay at the top of the Z-order without grabbing focus."""
        if self.isVisible():
            if sys.platform == "win32":
                try:
                    hwnd = int(self.winId())
                    if hwnd:
                        user32 = ctypes.windll.user32
                        # HWND_TOPMOST = -1, SWP_NOACTIVATE = 0x0010
                        user32.SetWindowPos(hwnd, -1, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | 0x0010)
                except Exception as e:
                    print(f"[DimmerOverlayWindow] keep_on_top error: {e}")
            else:
                self.raise_()

    def apply_win32_styles(self):
        """Applies WS_EX_TRANSPARENT via Win32 API to make mouse clicks pass 100% through to underlying windows."""
        try:
            hwnd = int(self.winId())
            if not hwnd:
                return

            user32 = ctypes.windll.user32
            ex_style = user32.GetWindowLongW(hwnd, GWL_EXSTYLE)

            # ALWAYS enforce WS_EX_TRANSPARENT, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_NOACTIVATE
            ex_style |= (WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE)

            user32.SetWindowLongW(hwnd, GWL_EXSTYLE, ex_style)
            # Force window frame & style update
            user32.SetWindowPos(hwnd, 0, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED)
        except Exception as e:
            print(f"[DimmerOverlayWindow] Error setting win32 ex_style: {e}")

class OverlayManager:
    """Manages overlay windows across all monitors."""
    def __init__(self, config_manager, monitor_manager):
        self.config_manager = config_manager
        self.monitor_manager = monitor_manager
        self.overlays: Dict[str, DimmerOverlayWindow] = {}

    def sync_overlays(self):
        """Re-creates or updates overlays matching current monitors."""
        monitors = self.monitor_manager.get_monitors()
        current_names = {m.name for m in monitors}

        # Remove overlays for disconnected monitors
        for name in list(self.overlays.keys()):
            if name not in current_names:
                self.overlays[name].close()
                del self.overlays[name]

        color_hex = self.config_manager.get("overlay_color", "#000000")

        for m in monitors:
            dim_level = self.config_manager.get_monitor_dim(m.name)
            if m.name in self.overlays:
                overlay = self.overlays[m.name]
                overlay.setGeometry(m.geometry)
                overlay.set_overlay_color(color_hex)
                overlay.set_dim_level(dim_level)
            else:
                overlay = DimmerOverlayWindow(m.geometry, color_hex)
                self.overlays[m.name] = overlay
                overlay.set_dim_level(dim_level)

    def set_monitor_dim(self, monitor_name: str, dim_level: int):
        self.config_manager.set_monitor_dim(monitor_name, dim_level)
        if monitor_name in self.overlays:
            self.overlays[monitor_name].set_dim_level(dim_level)

    def set_all_monitors_dim(self, dim_level: int):
        for m in self.monitor_manager.get_monitors():
            self.set_monitor_dim(m.name, dim_level)

    def update_overlay_color(self, hex_color: str):
        self.config_manager.set("overlay_color", hex_color)
        for overlay in self.overlays.values():
            overlay.set_overlay_color(hex_color)

    def close_all(self):
        for overlay in self.overlays.values():
            overlay.close()
        self.overlays.clear()
