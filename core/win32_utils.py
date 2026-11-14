"""Win32 window helpers used to keep RYZ Dimmer reliably visible and on top.

All helpers are safe to import/call on non-Windows platforms; they simply
become no-ops there.
"""

from __future__ import annotations

import ctypes
import sys
from typing import Union

from PyQt6.QtCore import QRect, Qt
from PyQt6.QtGui import QGuiApplication
from PyQt6.QtWidgets import QWidget

IS_WINDOWS = sys.platform == "win32"

HWND_TOPMOST = -1
HWND_NOTOPMOST = -2
SWP_NOSIZE = 0x0001
SWP_NOMOVE = 0x0002
SWP_NOACTIVATE = 0x0010
SWP_SHOWWINDOW = 0x0040
SW_SHOW = 5
SW_RESTORE = 9

if IS_WINDOWS:
    _user32 = ctypes.windll.user32
    _kernel32 = ctypes.windll.kernel32

    _user32.SetWindowPos.argtypes = [
        ctypes.c_void_p,
        ctypes.c_void_p,
        ctypes.c_int,
        ctypes.c_int,
        ctypes.c_int,
        ctypes.c_int,
        ctypes.c_uint,
    ]
    _user32.SetWindowPos.restype = ctypes.c_int
    _user32.GetForegroundWindow.restype = ctypes.c_void_p
    _user32.GetWindowThreadProcessId.argtypes = [
        ctypes.c_void_p,
        ctypes.POINTER(ctypes.c_ulong),
    ]
    _user32.GetWindowThreadProcessId.restype = ctypes.c_ulong
    _user32.AttachThreadInput.argtypes = [
        ctypes.c_ulong,
        ctypes.c_ulong,
        ctypes.c_int,
    ]
    _user32.AttachThreadInput.restype = ctypes.c_int
    _user32.BringWindowToTop.argtypes = [ctypes.c_void_p]
    _user32.BringWindowToTop.restype = ctypes.c_int
    _user32.SetForegroundWindow.argtypes = [ctypes.c_void_p]
    _user32.SetForegroundWindow.restype = ctypes.c_int
    _user32.ShowWindow.argtypes = [ctypes.c_void_p, ctypes.c_int]
    _user32.ShowWindow.restype = ctypes.c_int
    _user32.IsIconic.argtypes = [ctypes.c_void_p]
    _user32.IsIconic.restype = ctypes.c_int
    _kernel32.GetCurrentThreadId.restype = ctypes.c_ulong
else:  # pragma: no cover - project targets Windows
    _user32 = None
    _kernel32 = None


def hwnd_of(window: Union[QWidget, int, None]) -> int:
    """Return a native HWND for a QWidget (or pass an int through)."""
    if window is None:
        return 0
    if isinstance(window, int):
        return window
    try:
        return int(window.winId())
    except Exception:
        return 0


def set_topmost(window: Union[QWidget, int, None], enabled: bool = True) -> bool:
    """Pin/unpin a window to the top of the Z-order without activating it."""
    hwnd = hwnd_of(window)
    if not IS_WINDOWS or not hwnd:
        return False
    try:
        insert_after = HWND_TOPMOST if enabled else HWND_NOTOPMOST
        _user32.SetWindowPos(
            hwnd,
            insert_after,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
        return True
    except Exception as exc:
        print(f"[win32_utils] set_topmost error: {exc}")
        return False


def force_foreground(window: Union[QWidget, int, None]) -> bool:
    """Restore, raise and focus a window even when Windows' foreground lock is on."""
    hwnd = hwnd_of(window)
    if not IS_WINDOWS or not hwnd:
        return False
    try:
        # Only un-minimize; don't un-maximize a window that the user snapped.
        _user32.ShowWindow(hwnd, SW_RESTORE if _user32.IsIconic(hwnd) else SW_SHOW)

        foreground = _user32.GetForegroundWindow()
        foreground_tid = 0
        if foreground:
            foreground_tid = _user32.GetWindowThreadProcessId(foreground, None)
        current_tid = _kernel32.GetCurrentThreadId()

        attached = False
        if foreground_tid and foreground_tid != current_tid:
            attached = bool(_user32.AttachThreadInput(foreground_tid, current_tid, True))

        _user32.BringWindowToTop(hwnd)
        _user32.SetForegroundWindow(hwnd)

        if attached:
            _user32.AttachThreadInput(foreground_tid, current_tid, False)
        return True
    except Exception as exc:
        print(f"[win32_utils] force_foreground error: {exc}")
        return False


def _intersection_area(a: QRect, b: QRect) -> int:
    inter = a.intersected(b)
    if inter.isEmpty():
        return 0
    return max(0, inter.width()) * max(0, inter.height())


def ensure_window_on_screen(window: QWidget, margin: int = 8) -> None:
    """Move the window back inside a visible screen, centering it if it is lost.

    This protects against monitors being unplugged/re-arranged, Windows picking a
    bad default position, or the window ending up entirely off-screen after a
    restart. The whole window (including its title/header controls) is kept
    reachable.
    """
    screens = QGuiApplication.screens()
    if not screens:
        return

    primary = QGuiApplication.primaryScreen() or screens[0]
    if window.windowFlags() & Qt.WindowType.FramelessWindowHint:
        # RYZ Dimmer is frameless; frameGeometry() can include invisible
        # shadow margins and make the clamp drift.
        frame = window.geometry()
    else:
        frame = window.frameGeometry()

    best_screen = None
    best_area = 0
    for screen in screens:
        area = _intersection_area(frame, screen.availableGeometry())
        if area > best_area:
            best_area = area
            best_screen = screen

    if best_area <= 0:
        # The window is entirely off-screen - re-center it on the primary monitor.
        target = primary.availableGeometry()
        new_x = target.x() + max(0, (target.width() - frame.width()) // 2)
        new_y = target.y() + max(0, (target.height() - frame.height()) // 2)
        window.move(new_x, new_y)
        return

    geo = best_screen.availableGeometry()

    # If the window is wider/taller than the available screen (small display,
    # high scaling), shrink it so the right-hand window controls stay reachable.
    max_width = geo.width() - (margin * 2)
    if frame.width() > max_width >= window.minimumWidth():
        frame.setWidth(max_width)
        window.resize(max_width, frame.height())

    max_height = geo.height() - (margin * 2)
    if frame.height() > max_height >= window.minimumHeight():
        frame.setHeight(max_height)
        window.resize(frame.width(), max_height)

    if frame.width() + (margin * 2) <= geo.width():
        min_x = geo.left() + margin
        max_x = geo.right() - frame.width() + 1 - margin
        new_x = min(max(frame.x(), min_x), max_x)
    else:
        new_x = geo.left() + margin

    if frame.height() + (margin * 2) <= geo.height():
        min_y = geo.top() + margin
        max_y = geo.bottom() - frame.height() + 1 - margin
        new_y = min(max(frame.y(), min_y), max_y)
    else:
        new_y = geo.top() + margin

    if new_x != frame.x() or new_y != frame.y():
        window.move(new_x, new_y)


def center_on_primary(window: QWidget) -> None:
    """Center the window on the primary screen's available area."""
    primary = QGuiApplication.primaryScreen()
    if not primary:
        return
    geo = primary.availableGeometry()
    x = geo.x() + max(0, (geo.width() - window.width()) // 2)
    y = geo.y() + max(0, (geo.height() - window.height()) // 2)
    window.move(x, y)
