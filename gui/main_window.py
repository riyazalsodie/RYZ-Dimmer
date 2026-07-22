import os
import sys
from PyQt6.QtCore import Qt, QPoint, QSize
from PyQt6.QtWidgets import (
    QMainWindow, QWidget, QVBoxLayout, QHBoxLayout, QLabel, 
    QPushButton, QScrollArea, QStackedWidget, QFrame, QSlider,
    QGraphicsDropShadowEffect
)
from PyQt6.QtGui import QIcon, QPixmap, QColor, QMouseEvent

from gui.monitor_card import MonitorCard
from gui.settings_view import SettingsView
from styles.theme import STYLESHEET

class TitleBar(QFrame):
    """Custom frameless header bar with app logo, tab navigation, and window controls."""
    def __init__(self, parent=None):
        super().__init__(parent)
        self.setObjectName("HeaderFrame")
        self.setFixedHeight(54)
        self._drag_pos = None

        layout = QHBoxLayout(self)
        layout.setContentsMargins(16, 0, 16, 0)
        layout.setSpacing(16)

        # App Icon & Title
        icon_path = os.path.join(os.path.dirname(os.path.dirname(__file__)), "assets", "icon.png")
        if os.path.exists(icon_path):
            logo_label = QLabel()
            logo_label.setPixmap(QPixmap(icon_path).scaled(24, 24, Qt.AspectRatioMode.KeepAspectRatio, Qt.TransformationMode.SmoothTransformation))
            layout.addWidget(logo_label)

        title_label = QLabel("RYZ DIMMER")
        title_label.setObjectName("AppTitle")
        layout.addWidget(title_label)

        layout.addSpacing(20)

        # View Switcher Navigation Buttons
        self.btn_monitors = QPushButton("Monitors")
        self.btn_monitors.setCheckable(True)
        self.btn_monitors.setChecked(True)
        self.btn_monitors.setProperty("class", "NavButton")
        self.btn_monitors.setCursor(Qt.CursorShape.PointingHandCursor)
        layout.addWidget(self.btn_monitors)

        self.btn_settings = QPushButton("Settings")
        self.btn_settings.setCheckable(True)
        self.btn_settings.setProperty("class", "NavButton")
        self.btn_settings.setCursor(Qt.CursorShape.PointingHandCursor)
        layout.addWidget(self.btn_settings)

        layout.addStretch()

        # Window Controls: Minimize, Close
        self.btn_min = QPushButton("—")
        self.btn_min.setStyleSheet("background: transparent; border: none; font-weight: bold; font-size: 14px; color: #8E95A5;")
        self.btn_min.setFixedSize(32, 32)
        self.btn_min.setCursor(Qt.CursorShape.PointingHandCursor)
        layout.addWidget(self.btn_min)

        self.btn_close = QPushButton("✕")
        self.btn_close.setStyleSheet("background: transparent; border: none; font-weight: bold; font-size: 14px; color: #8E95A5;")
        self.btn_close.setFixedSize(32, 32)
        self.btn_close.setCursor(Qt.CursorShape.PointingHandCursor)
        self.btn_close.mouseOver = lambda: self.btn_close.setStyleSheet("color: #FF453A;")
        layout.addWidget(self.btn_close)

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

        # Frameless window configuration
        self.setWindowFlags(Qt.WindowType.FramelessWindowHint | Qt.WindowType.Window)
        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground, True)
        self.resize(960, 620)
        self.setMinimumSize(700, 550)

        self.init_ui()
        self.monitor_manager.screens_changed.connect(self.reload_monitors)
        self.overlay_manager.sync_overlays()

    def init_ui(self):
        # Outer container frame for rounded corners & shadow
        self.outer_frame = QFrame()
        self.outer_frame.setStyleSheet("""
            QFrame#OuterFrame {
                background-color: #050505;
                border: 1px solid #1F242C;
                border-radius: 16px;
            }
        """)
        self.outer_frame.setObjectName("OuterFrame")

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

        # Main Content Area: Stacked Widget (Dashboard vs Settings)
        self.stacked_widget = QStackedWidget()
        
        # 1. Monitors View
        self.monitors_view = QWidget()
        mon_layout = QVBoxLayout(self.monitors_view)
        mon_layout.setContentsMargins(24, 20, 24, 20)
        mon_layout.setSpacing(16)

        # Master Controls Section
        master_panel = QFrame()
        master_panel.setStyleSheet("""
            background-color: #101215;
            border: 1px solid #1E222A;
            border-radius: 14px;
        """)
        master_layout = QHBoxLayout(master_panel)
        master_layout.setContentsMargins(16, 12, 16, 12)
        master_layout.setSpacing(16)

        master_title = QLabel("Master Control:")
        master_title.setStyleSheet("font-weight: bold; color: #00FF66; font-size: 14px;")
        master_layout.addWidget(master_title)

        # Global Quick Preset Buttons
        btn_reset_all = QPushButton("Turn Off All")
        btn_reset_all.clicked.connect(lambda: self.set_all_monitors(0))
        master_layout.addWidget(btn_reset_all)

        btn_dim_30 = QPushButton("Dim All 30%")
        btn_dim_30.clicked.connect(lambda: self.set_all_monitors(30))
        master_layout.addWidget(btn_dim_30)

        btn_dim_60 = QPushButton("Dim All 60%")
        btn_dim_60.clicked.connect(lambda: self.set_all_monitors(60))
        master_layout.addWidget(btn_dim_60)

        btn_dim_80 = QPushButton("Dim All 80%")
        btn_dim_80.clicked.connect(lambda: self.set_all_monitors(80))
        master_layout.addWidget(btn_dim_80)

        master_layout.addStretch()

        mon_layout.addWidget(master_panel)

        # Horizontal Scroll Area for Monitors Cards
        cards_section_title = QLabel("Connected Monitors")
        cards_section_title.setStyleSheet("font-size: 15px; font-weight: bold; color: #FFFFFF;")
        mon_layout.addWidget(cards_section_title)

        self.scroll_area = QScrollArea()
        self.scroll_area.setWidgetResizable(True)
        self.scroll_area.setHorizontalScrollBarPolicy(Qt.ScrollBarPolicy.ScrollBarAsNeeded)
        self.scroll_area.setVerticalScrollBarPolicy(Qt.ScrollBarPolicy.ScrollBarAlwaysOff)

        self.cards_container = QWidget()
        self.cards_layout = QHBoxLayout(self.cards_container)
        self.cards_layout.setContentsMargins(8, 8, 8, 8)
        self.cards_layout.setSpacing(16)
        self.cards_layout.setAlignment(Qt.AlignmentFlag.AlignLeft)

        self.scroll_area.setWidget(self.cards_container)
        mon_layout.addWidget(self.scroll_area)

        self.stacked_widget.addWidget(self.monitors_view)

        # 2. Settings View
        self.settings_view = SettingsView(self.config_manager, self.overlay_manager)
        self.settings_view.settings_changed.connect(self._on_settings_updated)
        self.stacked_widget.addWidget(self.settings_view)

        outer_layout.addWidget(self.stacked_widget)
        self.setCentralWidget(self.outer_frame)

        self.setStyleSheet(STYLESHEET)
        self.reload_monitors()

    def reload_monitors(self):
        """Populates monitor cards into horizontal scroll layout."""
        # Clear existing cards
        while self.cards_layout.count():
            item = self.cards_layout.takeAt(0)
            widget = item.widget()
            if widget:
                widget.deleteLater()

        self.cards.clear()
        monitors = self.monitor_manager.get_monitors()
        overlay_color = self.config_manager.get("overlay_color", "#000000")

        for m in monitors:
            dim_val = self.config_manager.get_monitor_dim(m.name)
            card = MonitorCard(m, dim_val, overlay_color)
            card.dim_changed.connect(self._on_card_dim_changed)
            self.cards[m.name] = card
            self.cards_layout.addWidget(card)

        self.overlay_manager.sync_overlays()

    def _on_card_dim_changed(self, monitor_name: str, dim_level: int):
        self.overlay_manager.set_monitor_dim(monitor_name, dim_level)

    def set_all_monitors(self, dim_level: int):
        for card in self.cards.values():
            card.set_dim(dim_level)
        self.overlay_manager.set_all_monitors_dim(dim_level)

    def _show_monitors_view(self):
        self.title_bar.btn_monitors.setChecked(True)
        self.title_bar.btn_settings.setChecked(False)
        self.stacked_widget.setCurrentIndex(0)

    def _show_settings_view(self):
        self.title_bar.btn_monitors.setChecked(False)
        self.title_bar.btn_settings.setChecked(True)
        self.stacked_widget.setCurrentIndex(1)

    def _on_settings_updated(self):
        # Refresh color on cards
        color_hex = self.config_manager.get("overlay_color", "#000000")
        for card in self.cards.values():
            card.set_overlay_color(color_hex)

    def closeEvent(self, event):
        if self.config_manager.get("minimize_to_tray", True):
            event.ignore()
            self.hide()
        else:
            self.overlay_manager.close_all()
            event.accept()
