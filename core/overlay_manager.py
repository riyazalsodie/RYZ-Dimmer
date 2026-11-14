import ctypes
import sys
from typing import Callable, Dict, Optional

from PyQt6.QtCore import Qt, QRect, QTimer, QObject
from PyQt6.QtGui import QColor, QGuiApplication, QPainter
from PyQt6.QtWidgets import QWidget

from core.win32_utils import (
    IS_WINDOWS,
    set_topmost,
)

# Windows API Constants for click-through frameless overlay
GWL_EXSTYLE = -20
WS_EX_TOPMOST = 0x00000008
WS_EX_LAYERED = 0x00080000
WS_EX_TRANSPARENT = 0x00000020
WS_EX_TOOLWINDOW = 0x00000080
WS_EX_NOACTIVATE = 0x08000000

SWP_NOMOVE = 0x0002
SWP_NOSIZE = 0x0001
SWP_NOZORDER = 0x0004
SWP_FRAMECHANGED = 0x0020
SWP_NOACTIVATE = 0x0010

_OVERLAY_REQUIRED_EX_STYLES = (
    WS_EX_TOPMOST | WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE
)

if sys.platform == "win32":
    _user32 = ctypes.WinDLL("user32", use_last_error=True)
    _user32.GetWindowLongW.argtypes = [ctypes.c_void_p, ctypes.c_int]
    _user32.GetWindowLongW.restype = ctypes.c_long
    _user32.SetWindowLongW.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_long]
    _user32.SetWindowLongW.restype = ctypes.c_long
    _user32.SetWindowPos.argtypes = [
        ctypes.c_void_p, ctypes.c_void_p,
        ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_uint,
    ]
    _user32.SetWindowPos.restype = ctypes.c_int
else:
    _user32 = None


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
            if self.isVisible():
                self.hide()
        else:
            self.update()  # Trigger repaint
            if not self.isVisible():
                self.show()
                self.raise_()
                self.apply_win32_styles()
            self.keep_on_top()

    def set_overlay_color(self, hex_color: str):
        self.color_hex = hex_color
        if self.isVisible():
            self.update()

    def refresh_geometry(self, geometry: QRect):
        if self.geometry() != geometry:
            self.setGeometry(geometry)
            self.update()
            self.keep_on_top()

    def keep_on_top(self):
        """Forces the window to stay at the top of the Z-order without grabbing focus."""
        if not self.isVisible():
            return
        if IS_WINDOWS:
            set_topmost(self, True)
        else:
            self.raise_()

    def apply_win32_styles(self):
        """Applies click-through + topmost Win32 extended styles."""
        if not IS_WINDOWS:
            return
        try:
            hwnd = int(self.winId())
            if not hwnd:
                return

            ex_style = _user32.GetWindowLongW(hwnd, GWL_EXSTYLE)

            ex_style |= _OVERLAY_REQUIRED_EX_STYLES
            _user32.SetWindowLongW(hwnd, GWL_EXSTYLE, ex_style)
            # Force window frame & style update, then re-assert topmost.
            _user32.SetWindowPos(
                hwnd, 0, 0, 0, 0, 0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED
            )
            set_topmost(self, True)
        except Exception as e:
            print(f"[DimmerOverlayWindow] Error setting win32 ex_style: {e}")

    def validate_win32_styles(self):
        """Re-applies styles only if Windows dropped any of them (display sleep, etc.)."""
        if not IS_WINDOWS or not self.isVisible():
            return
        try:
            hwnd = int(self.winId())
            if not hwnd:
                return
            ex_style = _user32.GetWindowLongW(hwnd, GWL_EXSTYLE)
            if (ex_style & _OVERLAY_REQUIRED_EX_STYLES) != _OVERLAY_REQUIRED_EX_STYLES:
                self.apply_win32_styles()
        except Exception:
            pass

    def showEvent(self, event):
        super().showEvent(event)
        self.apply_win32_styles()
        self.keep_on_top()


class OverlayManager(QObject):
    """Manages overlay windows across all monitors and self-heals their state."""

    WATCHDOG_INTERVAL_MS = 1200

    def __init__(self, config_manager, monitor_manager):
        super().__init__()
        self.config_manager = config_manager
        self.monitor_manager = monitor_manager
        self.overlays: Dict[str, DimmerOverlayWindow] = {}
        self._raise_callback: Optional[Callable[[], None]] = None
        self._syncing = False
        self._raises_paused = False

        # A single watchdog owns z-order enforcement for every overlay and then
        # raises the dashboard above them. Centralizing it prevents the UI and
        # the dimming layer from endlessly fighting each other in the Z-order.
        self.watchdog_timer = QTimer(self)
        self.watchdog_timer.setInterval(self.WATCHDOG_INTERVAL_MS)
        self.watchdog_timer.timeout.connect(self.enforce_state)
        self.watchdog_timer.start()

    def set_raise_callback(self, callback: Optional[Callable[[], None]]):
        """Callback invoked after overlays are raised so the UI can stay above them."""
        self._raise_callback = callback

    def pause_raises(self):
        """Temporarily stop re-raising overlays (used while a tray menu is open)."""
        self._raises_paused = True

    def resume_raises(self):
        self._raises_paused = False
        self.enforce_state()

    def _create_overlay(self, name: str, geometry: QRect, color_hex: str) -> DimmerOverlayWindow:
        overlay = DimmerOverlayWindow(geometry, color_hex)
        self.overlays[name] = overlay
        return overlay

    def sync_overlays(self):
        """Re-creates or updates overlays matching current monitors."""
        if self._syncing:
            return
        self._syncing = True
        try:
            monitors = self.monitor_manager.get_monitors()
            current_names = {m.name for m in monitors}

            # Remove overlays for disconnected monitors
            for name in list(self.overlays.keys()):
                if name not in current_names:
                    overlay = self.overlays.pop(name)
                    overlay.close()
                    overlay.deleteLater()

            color_hex = self.config_manager.get("overlay_color", "#000000")

            for m in monitors:
                dim_level = self.config_manager.get_monitor_dim(m.name, m.aliases)
                if m.name in self.overlays:
                    overlay = self.overlays[m.name]
                    overlay.refresh_geometry(m.geometry)
                    overlay.set_overlay_color(color_hex)
                    overlay.set_dim_level(dim_level)
                else:
                    overlay = self._create_overlay(m.name, m.geometry, color_hex)
                    overlay.set_dim_level(dim_level)
                overlay.keep_on_top()
        finally:
            self._syncing = False

    def _heal_screen_geometry(self) -> bool:
        """Keep overlay geometry in sync with the live QScreen layout.

        Returns True when a full monitor resync is required (new display).
        """
        screens = QGuiApplication.screens()
        live = {screen.name(): screen for screen in screens}

        # Drop overlays for screens that no longer exist.
        for name in list(self.overlays.keys()):
            if name not in live:
                overlay = self.overlays.pop(name)
                overlay.close()
                overlay.deleteLater()

        # Update geometry for existing overlays.
        for name, overlay in self.overlays.items():
            screen = live.get(name)
            if screen is None:
                continue
            overlay.refresh_geometry(screen.geometry())

        # A new display appeared - rebuild the monitor list (cached WMI makes this cheap).
        return bool(set(live.keys()) - set(self.overlays.keys()))

    def enforce_state(self):
        """Watchdog: self-heal overlays and enforce topmost z-order.

        Runs periodically so the dimming layer comes back to the top after
        display sleep, resolution changes, Explorer restarts, fullscreen apps
        stealing topmost, or a reboot.
        """
        try:
            needs_resync = self._heal_screen_geometry()
            if needs_resync:
                self.sync_overlays()

            for overlay in self.overlays.values():
                overlay.validate_win32_styles()
                if overlay.current_dim_level > 0 and not overlay.isVisible():
                    # Windows/Explorer can hide tool windows after a display
                    # power cycle - bring the dim layer back automatically.
                    overlay.show()
                    overlay.apply_win32_styles()

            # A tray context menu / popup must stay above the dim layer.
            if self._raises_paused:
                return

            for overlay in self.overlays.values():
                overlay.keep_on_top()

            if callable(self._raise_callback):
                try:
                    self._raise_callback()
                except Exception as exc:
                    print(f"[OverlayManager] raise callback error: {exc}")
        except Exception as e:
            print(f"[OverlayManager] watchdog error: {e}")

    def set_monitor_dim(self, monitor_name: str, dim_level: int):
        self.config_manager.set_monitor_dim(monitor_name, dim_level)
        if monitor_name in self.overlays:
            self.overlays[monitor_name].set_dim_level(dim_level)
        else:
            self.sync_overlays()

    def set_all_monitors_dim(self, dim_level: int):
        for m in self.monitor_manager.get_monitors():
            self.set_monitor_dim(m.name, dim_level)

    def update_overlay_color(self, hex_color: str):
        self.config_manager.set("overlay_color", hex_color)
        for overlay in self.overlays.values():
            overlay.set_overlay_color(hex_color)

    def close_all(self):
        self.watchdog_timer.stop()
        for overlay in self.overlays.values():
            overlay.close()
        self.overlays.clear()
