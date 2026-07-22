import os
import sys
from PyQt6.QtCore import (
    Qt, QPoint, QSize, QRectF, QPropertyAnimation, QEasingCurve, QParallelAnimationGroup
)
from PyQt6.QtWidgets import (
    QMainWindow, QWidget, QVBoxLayout, QHBoxLayout, QLabel, 
    QPushButton, QScrollArea, QStackedWidget, QFrame, QSlider,
    QGraphicsOpacityEffect
)
from PyQt6.QtGui import QIcon, QPixmap, QColor, QMouseEvent, QPainterPath, QRegion

from gui.monitor_card import MonitorCard
from gui.settings_view import SettingsView
from styles.theme import STYLESHEET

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
    """Custom frameless header bar with app logo, tab navigation, pin-to-top button, and window controls."""
    def __init__(self, parent=None):
        super().__init__(parent)
        self.setObjectName("HeaderFrame")
        self.setFixedHeight(48)
        self._drag_pos = None
        self.is_pinned = False

        layout = QHBoxLayout(self)
        layout.setContentsMargins(16, 0, 16, 0)
        layout.setSpacing(12)

        assets_dir = os.path.join(os.path.dirname(os.path.dirname(__file__)), "assets")
        self.pin_off_path = os.path.join(assets_dir, "pin_off.svg")
        self.pin_on_path = os.path.join(assets_dir, "pin_on.svg")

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

        layout.addSpacing(14)

        # Navigation Bar Pills
        self.btn_monitors = QPushButton("Monitors Dashboard")
        self.btn_monitors.setCheckable(True)
        self.btn_monitors.setChecked(True)
        self.btn_monitors.setCursor(Qt.CursorShape.PointingHandCursor)
        layout.addWidget(self.btn_monitors)

        self.btn_settings = QPushButton("Settings")
        self.btn_settings.setCheckable(True)
        self.btn_settings.setCursor(Qt.CursorShape.PointingHandCursor)
        layout.addWidget(self.btn_settings)

        layout.addStretch()

        # Pin to Top Button (Left of Minimize)
        self.btn_pin = QPushButton()
        if os.path.exists(self.pin_off_path):
            self.btn_pin.setIcon(QIcon(self.pin_off_path))
            self.btn_pin.setIconSize(QSize(16, 16))
        self.btn_pin.setToolTip("Always on Top (Disabled)")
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
        self.btn_pin.setCursor(Qt.CursorShape.PointingHandCursor)
        self.btn_pin.clicked.connect(self.toggle_always_on_top)
        layout.addWidget(self.btn_pin)

        # Minimize Button (SVG)
        self.btn_min = QPushButton()
        min_svg_path = os.path.join(assets_dir, "minimize.svg")
        if os.path.exists(min_svg_path):
            self.btn_min.setIcon(QIcon(min_svg_path))
            self.btn_min.setIconSize(QSize(16, 16))
        self.btn_min.setToolTip("Minimize")
        self.btn_min.setStyleSheet("""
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
        self.btn_min.setFixedSize(30, 30)
        self.btn_min.setCursor(Qt.CursorShape.PointingHandCursor)
        layout.addWidget(self.btn_min)

        # Close Button (SVG)
        self.btn_close = QPushButton()
        close_svg_path = os.path.join(assets_dir, "close.svg")
        if os.path.exists(close_svg_path):
            self.btn_close.setIcon(QIcon(close_svg_path))
            self.btn_close.setIconSize(QSize(16, 16))
        self.btn_close.setToolTip("Close")
        self.btn_close.setStyleSheet("""
            QPushButton {
                background: transparent;
                border: none;
                border-radius: 6px;
                padding: 4px;
            }
            QPushButton:hover {
                background-color: #381216;
            }
        """)
        self.btn_close.setFixedSize(30, 30)
        self.btn_close.setCursor(Qt.CursorShape.PointingHandCursor)
        layout.addWidget(self.btn_close)

    def toggle_always_on_top(self):
        self.is_pinned = not self.is_pinned
        win = self.window()
        
        if self.is_pinned:
            win.setWindowFlags(win.windowFlags() | Qt.WindowType.WindowStaysOnTopHint)
            if os.path.exists(self.pin_on_path):
                self.btn_pin.setIcon(QIcon(self.pin_on_path))
            self.btn_pin.setToolTip("Always on Top (Enabled)")
        else:
            win.setWindowFlags(win.windowFlags() & ~Qt.WindowType.WindowStaysOnTopHint)
            if os.path.exists(self.pin_off_path):
                self.btn_pin.setIcon(QIcon(self.pin_off_path))
            self.btn_pin.setToolTip("Always on Top (Disabled)")
            
        win.show()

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
    def __init__(self, config_manager, monitor_manager, overlay_manager):
        super().__init__()
        self.config_manager = config_manager
        self.monitor_manager = monitor_manager
        self.overlay_manager = overlay_manager
        self.cards = {}
        self._updating_master_slider = False

        # Frameless window configuration with rounded corner mask
        self.setWindowFlags(Qt.WindowType.FramelessWindowHint | Qt.WindowType.Window)
        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground, True)
        self.resize(650, 520)
        self.setMinimumSize(380, 480)

        self.init_ui()
        self.monitor_manager.screens_changed.connect(self.reload_monitors)
        self.overlay_manager.sync_overlays()

    def resizeEvent(self, event):
        """Enforces a smooth 20px rounded corner mask across the entire window frame."""
        super().resizeEvent(event)
        path = QPainterPath()
        path.addRoundedRect(QRectF(self.rect()), 20, 20)
        region = QRegion(path.toFillPolygon().toPolygon())
        self.setMask(region)

    def init_ui(self):
        self.outer_frame = QFrame()
        self.outer_frame.setObjectName("OuterFrame")
        self.outer_frame.setStyleSheet("""
            QFrame#OuterFrame {
                background-color: #000000;
                border: 1px solid #1E2530;
                border-radius: 20px;
            }
        """)

        outer_layout = QVBoxLayout(self.outer_frame)
        outer_layout.setContentsMargins(0, 0, 0, 0)
        outer_layout.setSpacing(0)

        # TitleBar Header
        self.title_bar = TitleBar(self)
        self.title_bar.btn_monitors.clicked.connect(self._show_monitors_view)
        self.title_bar.btn_settings.clicked.connect(self._show_settings_view)
        self.title_bar.btn_min.clicked.connect(self.showMinimized)
        self.title_bar.btn_close.clicked.connect(self.close)
        outer_layout.addWidget(self.title_bar)

        # Main Content Area: Animated Stacked Widget (Dashboard vs Settings)
        self.stacked_widget = AnimatedStackedWidget()
        self.stacked_widget.setStyleSheet("""
            QStackedWidget {
                background-color: #000000;
                border-bottom-left-radius: 20px;
                border-bottom-right-radius: 20px;
            }
        """)
        
        # 1. Monitors View
        self.monitors_view = QWidget()
        self.monitors_view.setStyleSheet("""
            QWidget {
                background-color: #000000;
                border-bottom-left-radius: 20px;
                border-bottom-right-radius: 20px;
            }
        """)
        mon_layout = QVBoxLayout(self.monitors_view)
        mon_layout.setContentsMargins(18, 12, 18, 16)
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
        self.master_slider = QSlider(Qt.Orientation.Horizontal)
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
                background-color: #000000;
                border-bottom-left-radius: 20px;
                border-bottom-right-radius: 20px;
            }
        """)
        self.settings_view.settings_changed.connect(self._on_settings_updated)
        self.stacked_widget.addWidget(self.settings_view)

        outer_layout.addWidget(self.stacked_widget)
        self.setCentralWidget(self.outer_frame)

        self.setStyleSheet(STYLESHEET)
        self._update_nav_styles()
        self.reload_monitors()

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
            dim_val = self.config_manager.get_monitor_dim(m.name)
            card = MonitorCard(m, dim_val, max_limit, overlay_color)
            card.dim_changed.connect(self._on_card_dim_changed)
            self.cards[m.name] = card
            self.cards_layout.addWidget(card)

        # Calculate comfortable window width for connected cards with generous padding
        num_mon = len(monitors)
        card_w = 255
        spacing = 14
        padding = 85
        needed_width = (num_mon * card_w) + max(0, (num_mon - 1) * spacing) + padding
        
        fit_width = max(650, min(needed_width, 1100))
        self.resize(fit_width, 520)

        self.overlay_manager.sync_overlays()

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

    def _update_nav_styles(self):
        is_mon = self.title_bar.btn_monitors.isChecked()
        if is_mon:
            self.title_bar.btn_monitors.setStyleSheet("""
                background-color: #00FF66;
                color: #000000;
                font-weight: 800;
                border: 1px solid #00FF66;
                border-radius: 8px;
                padding: 5px 14px;
                font-size: 11px;
            """)
            self.title_bar.btn_settings.setStyleSheet("""
                background-color: #000000;
                color: #8E95A5;
                font-weight: 700;
                border: 1px solid #1A202A;
                border-radius: 8px;
                padding: 5px 14px;
                font-size: 11px;
            """)
        else:
            self.title_bar.btn_monitors.setStyleSheet("""
                background-color: #000000;
                color: #8E95A5;
                font-weight: 700;
                border: 1px solid #1A202A;
                border-radius: 8px;
                padding: 5px 14px;
                font-size: 11px;
            """)
            self.title_bar.btn_settings.setStyleSheet("""
                background-color: #00FF66;
                color: #000000;
                font-weight: 800;
                border: 1px solid #00FF66;
                border-radius: 8px;
                padding: 5px 14px;
                font-size: 11px;
            """)

    def _show_monitors_view(self):
        self.title_bar.btn_monitors.setChecked(True)
        self.title_bar.btn_settings.setChecked(False)
        self._update_nav_styles()
        self.stacked_widget.setCurrentIndexAnimated(0)

    def _show_settings_view(self):
        self.title_bar.btn_monitors.setChecked(False)
        self.title_bar.btn_settings.setChecked(True)
        self._update_nav_styles()
        self.stacked_widget.setCurrentIndexAnimated(1)

    def _on_settings_updated(self):
        color_hex = self.config_manager.get("overlay_color", "#000000")
        max_limit = self.config_manager.get("max_dim_limit", 95)
        
        self.master_slider.setRange(0, max_limit)
        
        for card in self.cards.values():
            card.set_overlay_color(color_hex)
            card.set_max_dim_limit(max_limit)

    def closeEvent(self, event):
        if self.config_manager.get("minimize_to_tray", True):
            event.ignore()
            self.hide()
        else:
            self.overlay_manager.close_all()
            event.accept()
