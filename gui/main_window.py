import os
from PyQt6.QtCore import (
    Qt, QEvent, QPoint, QPointF, QSize, QRectF, QTimer, QPropertyAnimation, QEasingCurve,
    QParallelAnimationGroup, pyqtProperty, pyqtSignal
)
from PyQt6.QtWidgets import (
    QMainWindow, QWidget, QVBoxLayout, QHBoxLayout, QLabel,
    QPushButton, QScrollArea, QStackedWidget, QFrame,
    QGraphicsOpacityEffect, QSystemTrayIcon, QApplication
)
from PyQt6.QtGui import QIcon, QPixmap, QColor, QMouseEvent, QPainter, QBrush, QPen

from gui.monitor_card import MonitorCard
from gui.slider import ModernSlider
from gui.settings_view import SettingsView
from styles.theme import STYLESHEET
from core.win32_utils import (
    IS_WINDOWS,
    center_on_primary,
    ensure_window_on_screen,
    force_foreground,
    set_topmost,
)

class AntiAliasedOuterFrame(QFrame):
    """Custom QFrame that paints anti-aliased 20px rounded corners with 32-bit alpha transparency."""
    def paintEvent(self, event):
        painter = QPainter(self)
        painter.setRenderHint(QPainter.RenderHint.Antialiasing, True)
        painter.setRenderHint(QPainter.RenderHint.SmoothPixmapTransform, True)
        
        rect = QRectF(self.rect()).adjusted(0.6, 0.6, -0.6, -0.6)
        
        # Paint ultra-smooth 20px anti-aliased rounded outer frame
        painter.setBrush(QBrush(QColor("#000000")))
        painter.setPen(QPen(QColor("#1E2530"), 1.2))
        painter.drawRoundedRect(rect, 20.0, 20.0)

class RotatingIconButton(QPushButton):
    """Custom icon button with smooth 180° rotation animation when clicked."""
    def __init__(self, svg_path: str, parent=None):
        super().__init__(parent)
        self.svg_path = svg_path
        self._rotation_angle = 0.0
        
        self.setIcon(QIcon(svg_path))
        self.setIconSize(QSize(18, 18))
        self.setFixedSize(30, 30)
        self.setCursor(Qt.CursorShape.PointingHandCursor)
        self.setStyleSheet("""
            QPushButton {
                background: transparent;
                border: none;
                border-radius: 6px;
                padding: 4px;
            }
            QPushButton:hover {
                background-color: #101010;
            }
        """)

        self._anim = QPropertyAnimation(self, b"rotation_angle", self)
        self._anim.setDuration(300)
        self._anim.setEasingCurve(QEasingCurve.Type.OutCubic)

    @pyqtProperty(float)
    def rotation_angle(self):
        return self._rotation_angle

    @rotation_angle.setter
    def rotation_angle(self, angle: float):
        self._rotation_angle = angle
        self.update()

    def rotate_to(self, target_angle: float):
        self._anim.stop()
        self._anim.setStartValue(self._rotation_angle)
        self._anim.setEndValue(target_angle)
        self._anim.start()

    def paintEvent(self, event):
        if self._rotation_angle != 0.0:
            painter = QPainter(self)
            painter.setRenderHint(QPainter.RenderHint.Antialiasing, True)
            painter.setRenderHint(QPainter.RenderHint.SmoothPixmapTransform, True)

            rect = self.rect()
            painter.translate(rect.center())
            painter.rotate(self._rotation_angle)
            painter.translate(-rect.center())

            pixmap = QIcon(self.svg_path).pixmap(self.iconSize())
            if pixmap.isNull():
                # SVG engine unavailable; fall back to text/stylesheet paint.
                super().paintEvent(event)
                return
            x = int((self.width() - pixmap.width()) / 2)
            y = int((self.height() - pixmap.height()) / 2)
            painter.drawPixmap(x, y, pixmap)
        else:
            super().paintEvent(event)

class WindowControlButton(QPushButton):
    """Minimize/Close button that paints its own glyph.

    Drawing the glyph with QPainter means the controls can never disappear just
    because an SVG plugin/asset failed to load in a packaged build, and the
    thicker high-contrast strokes stay readable even while the screen is dimmed.
    """

    def __init__(self, kind: str, parent=None):
        super().__init__(parent)
        self.kind = kind
        self._hovered = False

        self.setFixedSize(32, 30)
        self.setFocusPolicy(Qt.FocusPolicy.NoFocus)
        self.setCursor(Qt.CursorShape.PointingHandCursor)

        if kind == "close":
            self.setToolTip("Close")
            self.setStyleSheet("""
                QPushButton {
                    background: transparent;
                    border: none;
                    border-radius: 7px;
                    padding: 0px;
                }
                QPushButton:hover {
                    background-color: #45131A;
                }
                QPushButton:pressed {
                    background-color: #6B1A24;
                    border: none;
                }
            """)
        else:
            self.setToolTip("Minimize")
            self.setStyleSheet("""
                QPushButton {
                    background: transparent;
                    border: none;
                    border-radius: 7px;
                    padding: 0px;
                }
                QPushButton:hover {
                    background-color: #141A22;
                }
                QPushButton:pressed {
                    background-color: #1C2530;
                    border: none;
                }
            """)

    def enterEvent(self, event):
        self._hovered = True
        self.update()
        super().enterEvent(event)

    def leaveEvent(self, event):
        self._hovered = False
        self.update()
        super().leaveEvent(event)

    def paintEvent(self, event):
        # Let Qt paint the stylesheet hover background first.
        super().paintEvent(event)

        painter = QPainter(self)
        painter.setRenderHint(QPainter.RenderHint.Antialiasing, True)

        if self.kind == "close":
            color = QColor("#FF6B7A") if self._hovered else QColor("#E6EBF2")
        else:
            color = QColor("#FFFFFF") if self._hovered else QColor("#D5DCE6")

        pen = QPen(color, 1.8)
        pen.setCapStyle(Qt.PenCapStyle.RoundCap)
        painter.setPen(pen)

        cx = self.width() / 2.0
        cy = self.height() / 2.0

        if self.kind == "close":
            half = 5.0
            painter.drawLine(QPointF(cx - half, cy - half), QPointF(cx + half, cy + half))
            painter.drawLine(QPointF(cx - half, cy + half), QPointF(cx + half, cy - half))
        else:
            painter.drawLine(QPointF(cx - 6.0, cy), QPointF(cx + 6.0, cy))


class AnimatedStackedWidget(QStackedWidget):
    """Custom QStackedWidget featuring smooth direction-aware slide & fade animations during page transitions."""
    def __init__(self, parent=None):
        super().__init__(parent)
        self.anim_group = None

    def setCurrentIndexAnimated(self, index: int):
        old_index = self.currentIndex()
        if old_index == index:
            return

        next_widget = self.widget(index)
        if not next_widget:
            return

        # Determine slide direction: moving right if index > old_index, else moving left
        direction = 1 if index > old_index else -1
        offset_x = 60 * direction  # 60px slide distance

        # Prepare incoming widget graphics opacity effect
        opacity_effect = QGraphicsOpacityEffect(next_widget)
        next_widget.setGraphicsEffect(opacity_effect)
        opacity_effect.setOpacity(0.0)

        start_pos = QPoint(offset_x, 0)
        end_pos = QPoint(0, 0)

        next_widget.move(start_pos)
        super().setCurrentIndex(index)

        # 1. Opacity Fade Animation (0.0 -> 1.0)
        anim_fade = QPropertyAnimation(opacity_effect, b"opacity")
        anim_fade.setDuration(280)
        anim_fade.setStartValue(0.0)
        anim_fade.setEndValue(1.0)
        anim_fade.setEasingCurve(QEasingCurve.Type.OutCubic)

        # 2. Position Slide Animation (offset_x -> 0)
        anim_pos = QPropertyAnimation(next_widget, b"pos")
        anim_pos.setDuration(280)
        anim_pos.setStartValue(start_pos)
        anim_pos.setEndValue(end_pos)
        anim_pos.setEasingCurve(QEasingCurve.Type.OutCubic)

        # Play slide & fade simultaneously
        self.anim_group = QParallelAnimationGroup(self)
        self.anim_group.addAnimation(anim_fade)
        self.anim_group.addAnimation(anim_pos)
        self.anim_group.finished.connect(lambda: (
            next_widget.setGraphicsEffect(None),
            next_widget.move(0, 0)
        ))
        self.anim_group.start()

class TitleBar(QFrame):
    """Custom frameless header bar with app logo, rotating settings icon button, pin-to-top button, and window controls."""
    topmost_toggled = pyqtSignal(bool)

    def __init__(self, parent=None, always_on_top: bool = False):
        super().__init__(parent)
        self.setObjectName("HeaderFrame")
        self.setFixedHeight(50)
        self._drag_pos = None
        self.is_pinned = bool(always_on_top)

        layout = QHBoxLayout(self)
        layout.setContentsMargins(16, 0, 16, 0)
        layout.setSpacing(12)

        assets_dir = os.path.join(os.path.dirname(os.path.dirname(__file__)), "assets")
        self.pin_off_path = os.path.join(assets_dir, "pin_off.svg")
        self.pin_on_path = os.path.join(assets_dir, "pin_on.svg")
        self.settings_svg_path = os.path.join(assets_dir, "settings.svg")

        # App Icon & Title
        icon_path = os.path.join(assets_dir, "icon.png")
        if os.path.exists(icon_path):
            logo_label = QLabel()
            logo_label.setStyleSheet("background: transparent;")
            logo_label.setPixmap(QPixmap(icon_path).scaled(22, 22, Qt.AspectRatioMode.KeepAspectRatio, Qt.TransformationMode.SmoothTransformation))
            layout.addWidget(logo_label)

        title_label = QLabel("RYZ DIMMER")
        title_label.setObjectName("AppTitle")
        layout.addWidget(title_label)

        layout.addStretch()

        # Pin to Top Button (Left of Settings)
        self.btn_pin = QPushButton()
        self.btn_pin.setToolTip("Always on Top")
        self.btn_pin.setStyleSheet("""
            QPushButton {
                background: transparent;
                border: none;
                border-radius: 6px;
                padding: 4px;
            }
            QPushButton:hover {
                background-color: #101010;
            }
        """)
        self.btn_pin.setFixedSize(30, 30)
        self.btn_pin.setFocusPolicy(Qt.FocusPolicy.NoFocus)
        self.btn_pin.setCursor(Qt.CursorShape.PointingHandCursor)
        self.btn_pin.clicked.connect(self.toggle_always_on_top)
        layout.addWidget(self.btn_pin)

        # Settings Gear Button with 180° rotation animation
        self.btn_settings = RotatingIconButton(self.settings_svg_path)
        self.btn_settings.setToolTip("Toggle Settings Page")
        self.btn_settings.setFocusPolicy(Qt.FocusPolicy.NoFocus)
        if QIcon(self.settings_svg_path).pixmap(QSize(18, 18)).isNull():
            # SVG engine unavailable - keep the button usable with a text glyph.
            self.btn_settings.setText("⚙")
        layout.addWidget(self.btn_settings)

        # Minimize Button (painted, no external asset dependency)
        self.btn_min = WindowControlButton("minimize")
        self.btn_min.clicked.connect(lambda: self.window().showMinimized())
        layout.addWidget(self.btn_min)

        # Close Button (painted, no external asset dependency)
        self.btn_close = WindowControlButton("close")
        layout.addWidget(self.btn_close)

        self._apply_pin_appearance()

    def _apply_pin_appearance(self):
        """Update pin icon/tooltip from the current state without changing z-order."""
        path = self.pin_on_path if self.is_pinned else self.pin_off_path
        icon = QIcon(path) if os.path.exists(path) else QIcon()
        if icon.pixmap(QSize(16, 16)).isNull():
            self.btn_pin.setIcon(QIcon())
            self.btn_pin.setText("●" if self.is_pinned else "○")
        else:
            self.btn_pin.setText("")
            self.btn_pin.setIcon(icon)
            self.btn_pin.setIconSize(QSize(16, 16))
        self.btn_pin.setToolTip("Always on Top (Enabled)" if self.is_pinned else "Always on Top (Disabled)")

    def set_always_on_top(self, enabled: bool):
        """Reflect the window's actual always-on-top state without re-queuing a signal."""
        self.is_pinned = bool(enabled)
        self._apply_pin_appearance()

    def toggle_always_on_top(self):
        self.set_always_on_top(not self.is_pinned)
        self.topmost_toggled.emit(self.is_pinned)

    def mousePressEvent(self, event: QMouseEvent):
        if event.button() == Qt.MouseButton.LeftButton:
            self._drag_pos = event.globalPosition().toPoint() - self.window().frameGeometry().topLeft()
            event.accept()

    def mouseMoveEvent(self, event: QMouseEvent):
        if event.buttons() == Qt.MouseButton.LeftButton and self._drag_pos:
            self.window().move(event.globalPosition().toPoint() - self._drag_pos)
            event.accept()

    def mouseReleaseEvent(self, event: QMouseEvent):
        self._drag_pos = None

class MainWindow(QMainWindow):
    always_on_top_changed = pyqtSignal(bool)

    def __init__(self, config_manager, monitor_manager, overlay_manager):
        super().__init__()
        self.config_manager = config_manager
        self.monitor_manager = monitor_manager
        self.overlay_manager = overlay_manager
        self.cards = {}
        self._updating_master_slider = False
        self._is_settings_open = False
        self._always_on_top = bool(self.config_manager.get("always_on_top", True))
        self._restoring_position = True

        # Frameless window configuration with 32-bit alpha transparency.
        # Always-on-top is managed through Win32 (SetWindowPos) instead of the
        # Qt hint, so toggling the pin never recreates/hides the window and Qt
        # cannot silently re-enable topmost after the user turns it off.
        self.setWindowFlags(Qt.WindowType.FramelessWindowHint | Qt.WindowType.Window)
        self.setWindowTitle("RYZ Dimmer")
        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground, True)
        self.resize(542, 465)
        self.setMinimumSize(420, 440)

        # Debounced position persistence (registry writes should not happen on
        # every pixel of a drag).
        self._save_position_timer = QTimer(self)
        self._save_position_timer.setSingleShot(True)
        self._save_position_timer.setInterval(600)
        self._save_position_timer.timeout.connect(self._save_window_position)

        self.init_ui()
        self.monitor_manager.screens_changed.connect(self.reload_monitors)
        self.overlay_manager.sync_overlays()

        # Overlays raise themselves every watchdog tick; this callback then
        # keeps the dashboard above them so its header controls stay visible.
        self.overlay_manager.set_raise_callback(self._raise_above_overlays)

        self._restore_window_position()
        self._restoring_position = False

        # Re-assert topmost after startup apps / Explorer have finished loading.
        QTimer.singleShot(800, self._reassert_topmost)
        QTimer.singleShot(2500, self._reassert_topmost)

    def init_ui(self):
        # Use custom AntiAliasedOuterFrame for ultra-smooth 20px vector rounded corners
        self.outer_frame = AntiAliasedOuterFrame()
        self.outer_frame.setObjectName("OuterFrame")

        outer_layout = QVBoxLayout(self.outer_frame)
        outer_layout.setContentsMargins(0, 0, 0, 0)
        outer_layout.setSpacing(0)

        # TitleBar Header
        self.title_bar = TitleBar(self, always_on_top=self._always_on_top)
        self.title_bar.btn_settings.clicked.connect(self.toggle_settings_page)
        self.title_bar.btn_close.clicked.connect(self.close)
        self.title_bar.topmost_toggled.connect(self.set_always_on_top)
        outer_layout.addWidget(self.title_bar)

        # Main Content Area: Animated Stacked Widget (Dashboard vs Settings)
        self.stacked_widget = AnimatedStackedWidget()
        self.stacked_widget.setStyleSheet("""
            QStackedWidget {
                background-color: transparent;
                border-bottom-left-radius: 20px;
                border-bottom-right-radius: 20px;
            }
        """)
        
        # 1. Monitors View
        self.monitors_view = QWidget()
        self.monitors_view.setStyleSheet("""
            QWidget {
                background-color: transparent;
                border-bottom-left-radius: 20px;
                border-bottom-right-radius: 20px;
            }
        """)
        mon_layout = QVBoxLayout(self.monitors_view)
        mon_layout.setContentsMargins(18, 12, 18, 14)
        mon_layout.setSpacing(10)

        # Top: Horizontal Scroll Area for Monitors Cards
        cards_section_title = QLabel("Connected Monitors")
        cards_section_title.setStyleSheet("font-size: 12px; font-weight: 800; color: #FFFFFF; letter-spacing: 0.5px; background: transparent;")
        mon_layout.addWidget(cards_section_title)

        self.scroll_area = QScrollArea()
        self.scroll_area.setWidgetResizable(True)
        self.scroll_area.setHorizontalScrollBarPolicy(Qt.ScrollBarPolicy.ScrollBarAlwaysOff)
        self.scroll_area.setVerticalScrollBarPolicy(Qt.ScrollBarPolicy.ScrollBarAlwaysOff)
        self.scroll_area.setStyleSheet("""
            QScrollArea {
                background-color: transparent;
                border: none;
            }
        """)

        self.cards_container = QWidget()
        self.cards_container.setStyleSheet("background-color: transparent;")
        self.cards_layout = QHBoxLayout(self.cards_container)
        self.cards_layout.setContentsMargins(0, 0, 0, 0)
        self.cards_layout.setSpacing(14)
        self.cards_layout.setAlignment(Qt.AlignmentFlag.AlignLeft)

        self.scroll_area.setWidget(self.cards_container)
        mon_layout.addWidget(self.scroll_area, stretch=1)

        # Bottom: Master Control Panel (Sleek 1-line bar matching cards width)
        master_panel = QFrame()
        master_panel.setObjectName("MasterPanel")
        master_layout = QHBoxLayout(master_panel)
        master_layout.setContentsMargins(14, 8, 14, 8)
        master_layout.setSpacing(10)

        master_title = QLabel("Master Control:")
        master_title.setStyleSheet("font-weight: 800; color: #00FF66; font-size: 12px; background: transparent;")
        master_layout.addWidget(master_title)

        self.master_val_label = QLabel("0%")
        self.master_val_label.setStyleSheet("font-weight: 800; color: #00FF66; font-size: 13px; background: transparent;")
        master_layout.addWidget(self.master_val_label)

        # Master Dimmer Slider
        max_limit = self.config_manager.get("max_dim_limit", 95)
        self.master_slider = ModernSlider(Qt.Orientation.Horizontal)
        self.master_slider.setRange(0, max_limit)
        self.master_slider.setValue(0)
        self.master_slider.setCursor(Qt.CursorShape.PointingHandCursor)
        self.master_slider.valueChanged.connect(self._on_master_slider_changed)
        master_layout.addWidget(self.master_slider, stretch=1)

        mon_layout.addWidget(master_panel)

        self.stacked_widget.addWidget(self.monitors_view)

        # 2. Settings View
        self.settings_view = SettingsView(self.config_manager, self.overlay_manager)
        self.settings_view.setStyleSheet("""
            QWidget {
                background-color: transparent;
                border-bottom-left-radius: 20px;
                border-bottom-right-radius: 20px;
            }
        """)
        self.settings_view.settings_changed.connect(self._on_settings_updated)
        self.stacked_widget.addWidget(self.settings_view)

        outer_layout.addWidget(self.stacked_widget)
        self.setCentralWidget(self.outer_frame)

        self.setStyleSheet(STYLESHEET)
        self.reload_monitors()

    # ------------------------------------------------------------------
    # Window visibility / always-on-top management
    # ------------------------------------------------------------------
    @property
    def always_on_top(self) -> bool:
        return self._always_on_top

    def set_always_on_top(self, enabled: bool, persist: bool = True):
        """Enable/disable always-on-top without recreating the native window."""
        enabled = bool(enabled)
        self._always_on_top = enabled

        if persist:
            self.config_manager.set("always_on_top", enabled)

        self.title_bar.set_always_on_top(enabled)

        if IS_WINDOWS:
            # Win32 toggle keeps the window mapped, so the header controls never
            # blink out (setWindowFlags() would hide/recreate the window).
            set_topmost(self, enabled)
        else:
            self.setWindowFlags(
                (self.windowFlags() | Qt.WindowType.WindowStaysOnTopHint)
                if enabled
                else (self.windowFlags() & ~Qt.WindowType.WindowStaysOnTopHint)
            )
            self.show()

        if enabled:
            self._reassert_topmost()
            self.raise_()

        self.always_on_top_changed.emit(enabled)

    def _reassert_topmost(self):
        if self._always_on_top and self.isVisible() and not self.isMinimized():
            set_topmost(self, True)

    def _raise_above_overlays(self):
        """Called by OverlayManager after it raises the dimming layers."""
        self._reassert_topmost()

    def show_and_activate(self):
        """Reliably bring the dashboard to the front (tray click / 2nd launch)."""
        # NOTE: avoid QWidget.windowState() here - PyQt6 6.10/Qt 6.10 on some
        # Windows builds crashes when the returned QFlags value is converted.
        # showNormal() + the native SW_RESTORE in force_foreground() handle the
        # minimized case reliably.
        self.showNormal()
        ensure_window_on_screen(self)
        self.raise_()
        self.activateWindow()

        if self._always_on_top:
            set_topmost(self, True)

        force_foreground(self)

        # Windows sometimes ignores the first foreground request while a
        # startup app is still initializing - retry briefly.
        QTimer.singleShot(120, self._post_show_enforce)
        QTimer.singleShot(500, self._post_show_enforce)

    def enforce_visible(self):
        """Public hook: keep the window on-screen and above other windows."""
        self._post_show_enforce()

    def _post_show_enforce(self):
        if not self.isVisible() or self.isMinimized():
            return
        ensure_window_on_screen(self)
        if self._always_on_top:
            set_topmost(self, True)

    def _restore_window_position(self):
        x = self.config_manager.get("window_x")
        y = self.config_manager.get("window_y")
        if x is None or y is None:
            center_on_primary(self)
        else:
            try:
                self.move(int(x), int(y))
            except (TypeError, ValueError):
                center_on_primary(self)
        ensure_window_on_screen(self)

    def _save_window_position(self):
        # Windows reports (-32000, -32000) for minimized windows - never persist
        # that as the user's preferred position.
        if self.isMinimized():
            return
        self.config_manager.set("window_x", int(self.x()), save=False)
        self.config_manager.set("window_y", int(self.y()))

    def moveEvent(self, event):
        super().moveEvent(event)
        if not self._restoring_position:
            self._save_position_timer.start()

    def showEvent(self, event):
        super().showEvent(event)
        QTimer.singleShot(0, self._post_show_enforce)
        self.overlay_manager.enforce_state()

    def hideEvent(self, event):
        self._save_position_timer.stop()
        self._save_window_position()
        super().hideEvent(event)

    def changeEvent(self, event):
        super().changeEvent(event)
        if event.type() in (QEvent.Type.WindowStateChange, QEvent.Type.ActivationChange):
            if self.isVisible() and not self.isMinimized():
                if self.isActiveWindow():
                    self._reassert_topmost()
                else:
                    # The overlay watchdog re-asserts our topmost position on
                    # its next tick; no need to fight it here.
                    pass

    def toggle_settings_page(self):
        self._is_settings_open = not self._is_settings_open
        target_index = 1 if self._is_settings_open else 0
        target_angle = 180.0 if self._is_settings_open else 0.0

        # Animate gear icon 180° rotation
        self.title_bar.btn_settings.rotate_to(target_angle)

        # Slide & fade page transition
        self.stacked_widget.setCurrentIndexAnimated(target_index)

    def reload_monitors(self):
        """Populates monitor cards and resizes window to fit exact width of connected monitor cards."""
        while self.cards_layout.count():
            item = self.cards_layout.takeAt(0)
            widget = item.widget()
            if widget:
                widget.deleteLater()

        self.cards.clear()
        monitors = self.monitor_manager.get_monitors()
        overlay_color = self.config_manager.get("overlay_color", "#000000")
        max_limit = self.config_manager.get("max_dim_limit", 95)

        for m in monitors:
            dim_val = self.config_manager.get_monitor_dim(m.name, m.aliases)
            card = MonitorCard(m, dim_val, max_limit, overlay_color)
            card.dim_changed.connect(self._on_card_dim_changed)
            self.cards[m.name] = card
            self.cards_layout.addWidget(card)

        # Calculate exact window width for connected cards (18px left + cards + spacing + 18px right + 2px border)
        num_mon = len(monitors)
        card_w = 245
        spacing = 14
        margin_padding = 38  # 18px left + 18px right + 2px frame border
        needed_width = (num_mon * card_w) + max(0, (num_mon - 1) * spacing) + margin_padding
        
        fit_width = max(542, min(needed_width, 1100))
        self.resize(fit_width, 465)

        self.overlay_manager.sync_overlays()

        # After a monitor is plugged/unplugged or the resolution changes, make
        # sure the dashboard (and its close/minimize controls) stays reachable.
        if not self._restoring_position:
            ensure_window_on_screen(self)

    def _on_master_slider_changed(self, val: int):
        if self._updating_master_slider:
            return
        self.master_val_label.setText(f"{val}%")
        self.set_all_monitors(val)

    def _on_card_dim_changed(self, monitor_name: str, dim_level: int):
        self.overlay_manager.set_monitor_dim(monitor_name, dim_level)

    def set_all_monitors(self, dim_level: int):
        self._updating_master_slider = True
        self.master_slider.setValue(dim_level)
        self.master_val_label.setText(f"{dim_level}%")
        self._updating_master_slider = False

        for card in self.cards.values():
            card.set_dim(dim_level)
        self.overlay_manager.set_all_monitors_dim(dim_level)
        self.config_manager.set("master_dimmer", dim_level)

    def _on_settings_updated(self):
        color_hex = self.config_manager.get("overlay_color", "#000000")
        max_limit = self.config_manager.get("max_dim_limit", 95)
        
        self.master_slider.setRange(0, max_limit)
        
        for card in self.cards.values():
            card.set_overlay_color(color_hex)
            card.set_max_dim_limit(max_limit)

    def closeEvent(self, event):
        self._save_position_timer.stop()
        self._save_window_position()

        # Never hide into a tray that does not exist (e.g. Explorer still
        # starting at login) - that would leave the app unreachable.
        tray_available = QSystemTrayIcon.isSystemTrayAvailable()
        if self.config_manager.get("minimize_to_tray", True) and tray_available:
            event.ignore()
            self.hide()
        else:
            self.overlay_manager.close_all()
            event.accept()
            app = QApplication.instance()
            if app is not None:
                app.exit(0)
