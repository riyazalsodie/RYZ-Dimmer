from PyQt6.QtCore import Qt, pyqtSignal
from PyQt6.QtWidgets import (
    QWidget, QVBoxLayout, QHBoxLayout, QLabel, QCheckBox,
    QSlider, QComboBox, QFrame, QPushButton, QScrollArea
)
from core.autostart_manager import AutoStartManager

COLOR_OPTIONS = [
    ("OLED Pitch Black", "#000000"),
    ("Warm Amber (Eye Care)", "#1C1000"),
    ("Soft Night Red", "#1C0505"),
    ("Deep Blue Tint", "#000B1C")
]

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
        header.setStyleSheet("font-size: 20px; font-weight: bold; color: #FFFFFF;")
        main_layout.addWidget(header)

        # Settings Container Card
        card = QFrame()
        card.setObjectName("SettingsSection")
        card_layout = QVBoxLayout(card)
        card_layout.setSpacing(18)

        # 1. Auto Boot with Windows
        self.chk_autostart = QCheckBox("Run RYZ Dimmer automatically when Windows starts")
        self.chk_autostart.setChecked(AutoStartManager.is_autostart_enabled())
        self.chk_autostart.toggled.connect(self._on_autostart_toggled)
        card_layout.addWidget(self.chk_autostart)

        # 2. Minimize to Tray on Close
        self.chk_tray_close = QCheckBox("Minimize to system tray when closing window")
        self.chk_tray_close.setChecked(self.config_manager.get("minimize_to_tray", True))
        self.chk_tray_close.toggled.connect(lambda v: self.config_manager.set("minimize_to_tray", v))
        card_layout.addWidget(self.chk_tray_close)

        # 3. Start Minimized
        self.chk_start_minimized = QCheckBox("Start application minimized to tray")
        self.chk_start_minimized.setChecked(self.config_manager.get("start_minimized", False))
        self.chk_start_minimized.toggled.connect(lambda v: self.config_manager.set("start_minimized", v))
        card_layout.addWidget(self.chk_start_minimized)

        # Divider
        divider1 = QFrame()
        divider1.setStyleSheet("background-color: #1E222A; max-height: 1px;")
        card_layout.addWidget(divider1)

        # 4. Click-Through Overlays
        self.chk_click_through = QCheckBox("Enable Click-Through Overlay (mouse clicks pass through overlay)")
        self.chk_click_through.setChecked(self.config_manager.get("click_through", True))
        self.chk_click_through.toggled.connect(self._on_click_through_toggled)
        card_layout.addWidget(self.chk_click_through)

        # Divider
        divider2 = QFrame()
        divider2.setStyleSheet("background-color: #1E222A; max-height: 1px;")
        card_layout.addWidget(divider2)

        # 5. Overlay Color Selector
        color_layout = QHBoxLayout()
        color_label = QLabel("Overlay Tint Color:")
        color_label.setStyleSheet("color: #FFFFFF; font-weight: 500;")
        color_layout.addWidget(color_label)

        self.color_combo = QComboBox()
        current_color = self.config_manager.get("overlay_color", "#000000")
        selected_idx = 0
        for idx, (name, hex_code) in enumerate(COLOR_OPTIONS):
            self.color_combo.addItem(name, hex_code)
            if hex_code.lower() == current_color.lower():
                selected_idx = idx

        self.color_combo.setCurrentIndex(selected_idx)
        self.color_combo.currentIndexChanged.connect(self._on_color_changed)
        color_layout.addWidget(self.color_combo)
        color_layout.addStretch()
        card_layout.addLayout(color_layout)

        # 6. Max Dimming Safety Cap
        cap_layout = QVBoxLayout()
        cap_header_layout = QHBoxLayout()
        
        cap_label = QLabel("Maximum Dimming Safety Cap:")
        cap_label.setStyleSheet("color: #FFFFFF; font-weight: 500;")
        cap_header_layout.addWidget(cap_label)

        self.cap_val_label = QLabel(f"{self.config_manager.get('max_dim_limit', 90)}%")
        self.cap_val_label.setStyleSheet("color: #00FF66; font-weight: bold;")
        cap_header_layout.addWidget(self.cap_val_label)
        cap_header_layout.addStretch()
        cap_layout.addLayout(cap_header_layout)

        self.cap_slider = QSlider(Qt.Orientation.Horizontal)
        self.cap_slider.setRange(50, 95)
        self.cap_slider.setValue(self.config_manager.get("max_dim_limit", 90))
        self.cap_slider.valueChanged.connect(self._on_cap_slider_changed)
        cap_layout.addWidget(self.cap_slider)

        card_layout.addLayout(cap_layout)

        main_layout.addWidget(card)
        main_layout.addStretch()

    def _on_autostart_toggled(self, checked: bool):
        success = AutoStartManager.set_autostart(checked)
        self.config_manager.set("auto_start", checked)
        if not success:
            self.chk_autostart.setChecked(not checked)

    def _on_click_through_toggled(self, checked: bool):
        self.overlay_manager.update_click_through(checked)

    def _on_color_changed(self, idx: int):
        hex_code = self.color_combo.currentData()
        self.overlay_manager.update_overlay_color(hex_code)
        self.settings_changed.emit()

    def _on_cap_slider_changed(self, val: int):
        self.cap_val_label.setText(f"{val}%")
        self.config_manager.set("max_dim_limit", val)
        self.settings_changed.emit()
