from PyQt6.QtCore import Qt, pyqtSignal
from PyQt6.QtWidgets import (
    QWidget, QVBoxLayout, QHBoxLayout, QLabel, QSlider, QFrame
)
from core.autostart_manager import AutoStartManager
from gui.animated_toggle import AnimatedToggleSwitch

class SettingsView(QWidget):
    settings_changed = pyqtSignal()

    def __init__(self, config_manager, overlay_manager, parent=None):
        super().__init__(parent)
        self.config_manager = config_manager
        self.overlay_manager = overlay_manager
        self.init_ui()

    def init_ui(self):
        main_layout = QVBoxLayout(self)
        main_layout.setContentsMargins(24, 24, 24, 24)
        main_layout.setSpacing(20)

        # Header Title
        header = QLabel("Application Settings")
        header.setStyleSheet("font-size: 20px; font-weight: bold; color: #FFFFFF; background: transparent;")
        main_layout.addWidget(header)

        # Settings Container Card
        card = QFrame()
        card.setObjectName("SettingsSection")
        card_layout = QVBoxLayout(card)
        card_layout.setSpacing(18)

        # 1. Auto Boot with Windows
        row1 = QHBoxLayout()
        lbl1 = QLabel("Run RYZ Dimmer automatically when Windows starts")
        lbl1.setStyleSheet("color: #FFFFFF; font-weight: 600; font-size: 13px; background: transparent;")
        row1.addWidget(lbl1)
        row1.addStretch()

        self.toggle_autostart = AnimatedToggleSwitch(checked=AutoStartManager.is_autostart_enabled())
        self.toggle_autostart.toggled.connect(self._on_autostart_toggled)
        row1.addWidget(self.toggle_autostart)
        card_layout.addLayout(row1)

        # 2. Minimize to Tray on Close
        row2 = QHBoxLayout()
        lbl2 = QLabel("Minimize to system tray when closing window")
        lbl2.setStyleSheet("color: #FFFFFF; font-weight: 600; font-size: 13px; background: transparent;")
        row2.addWidget(lbl2)
        row2.addStretch()

        self.toggle_tray_close = AnimatedToggleSwitch(checked=self.config_manager.get("minimize_to_tray", True))
        self.toggle_tray_close.toggled.connect(lambda v: self.config_manager.set("minimize_to_tray", v))
        row2.addWidget(self.toggle_tray_close)
        card_layout.addLayout(row2)

        # 3. Minimize to Tray on Startup
        row3 = QHBoxLayout()
        lbl3 = QLabel("Minimize to tray on startup")
        lbl3.setStyleSheet("color: #FFFFFF; font-weight: 600; font-size: 13px; background: transparent;")
        row3.addWidget(lbl3)
        row3.addStretch()

        self.toggle_start_minimized = AnimatedToggleSwitch(checked=self.config_manager.get("start_minimized", False))
        self.toggle_start_minimized.toggled.connect(lambda v: self.config_manager.set("start_minimized", v))
        row3.addWidget(self.toggle_start_minimized)
        card_layout.addLayout(row3)

        # Divider
        divider1 = QFrame()
        divider1.setStyleSheet("background-color: #1E222A; max-height: 1px;")
        card_layout.addWidget(divider1)

        # 4. Max Dimming Safety Cap
        cap_layout = QVBoxLayout()
        cap_header_layout = QHBoxLayout()
        
        cap_label = QLabel("Maximum Dimming Safety Cap:")
        cap_label.setStyleSheet("color: #FFFFFF; font-weight: 500; background: transparent;")
        cap_header_layout.addWidget(cap_label)

        max_limit = self.config_manager.get("max_dim_limit", 95)
        self.cap_val_label = QLabel(f"{max_limit}%")
        self.cap_val_label.setStyleSheet("color: #00FF66; font-weight: bold; background: transparent;")
        cap_header_layout.addWidget(self.cap_val_label)
        cap_header_layout.addStretch()
        cap_layout.addLayout(cap_header_layout)

        self.cap_slider = QSlider(Qt.Orientation.Horizontal)
        self.cap_slider.setRange(50, 95)
        self.cap_slider.setValue(max_limit)
        self.cap_slider.setCursor(Qt.CursorShape.PointingHandCursor)
        self.cap_slider.valueChanged.connect(self._on_cap_slider_changed)
        cap_layout.addWidget(self.cap_slider)

        card_layout.addLayout(cap_layout)

        main_layout.addWidget(card)
        main_layout.addStretch()

    def _on_autostart_toggled(self, checked: bool):
        success = AutoStartManager.set_autostart(checked)
        self.config_manager.set("auto_start", checked)
        if not success:
            self.toggle_autostart.setChecked(not checked)

    def _on_cap_slider_changed(self, val: int):
        self.cap_val_label.setText(f"{val}%")
        self.config_manager.set("max_dim_limit", val)
        self.settings_changed.emit()
