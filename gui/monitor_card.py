from PyQt6.QtCore import Qt, pyqtSignal
from PyQt6.QtWidgets import (
    QWidget, QFrame, QVBoxLayout, QHBoxLayout, QLabel, 
    QSlider, QPushButton
)
from PyQt6.QtGui import QColor, QPainter, QBrush, QPen
from gui.animated_toggle import AnimatedToggleSwitch

class MonitorPreviewWidget(QFrame):
    """Miniature visual display frame simulating desktop screen and live dimming overlay."""
    def __init__(self, parent=None):
        super().__init__(parent)
        self.setFixedSize(150, 75)
        self.dim_level = 0
        self.color_hex = "#000000"
        self.setStyleSheet("""
            background-color: #05070A;
            border: 1px solid #1C232E;
            border-radius: 8px;
        """)

    def set_dim(self, dim_level: int, color_hex: str = "#000000"):
        self.dim_level = dim_level
        self.color_hex = color_hex
        self.update()

    def paintEvent(self, event):
        super().paintEvent(event)
        painter = QPainter(self)
        painter.setRenderHint(QPainter.RenderHint.Antialiasing, True)
        
        rect = self.rect().adjusted(4, 4, -4, -4)
        
        # Desktop wallpaper base
        painter.setBrush(QBrush(QColor("#131922")))
        painter.setPen(Qt.PenStyle.NoPen)
        painter.drawRoundedRect(rect, 5, 5)
        
        # Simulated app windows
        painter.setBrush(QBrush(QColor("#00FF66")))
        painter.drawRoundedRect(rect.x() + 8, rect.y() + 8, 48, 24, 3, 3)
        
        painter.setBrush(QBrush(QColor("#242D3C")))
        painter.drawRoundedRect(rect.x() + 62, rect.y() + 8, 66, 38, 3, 3)
        
        # Taskbar
        painter.setBrush(QBrush(QColor("#000000")))
        painter.drawRoundedRect(rect.x() + 4, rect.bottom() - 10, rect.width() - 8, 7, 2, 2)
        
        # Green status indicator dot on taskbar
        painter.setBrush(QBrush(QColor("#00FF66")))
        painter.drawEllipse(rect.x() + 8, rect.bottom() - 8, 3, 3)
        
        # Live Dimmer Overlay Simulation
        if self.dim_level > 0:
            qcolor = QColor(self.color_hex)
            alpha = int((self.dim_level / 100.0) * 235)
            overlay_color = QColor(qcolor.red(), qcolor.green(), qcolor.blue(), alpha)
            painter.setBrush(QBrush(overlay_color))
            painter.drawRoundedRect(rect, 5, 5)
            
            # Active glowing border indicator
            painter.setBrush(Qt.BrushStyle.NoBrush)
            painter.setPen(QPen(QColor("#00FF66"), 1.2))
            painter.drawRoundedRect(rect, 5, 5)

class MonitorCard(QFrame):
    """Interactive control card for a single monitor."""
    dim_changed = pyqtSignal(str, int)  # monitor_name, dim_level

    def __init__(self, monitor_info, initial_dim: int = 0, max_dim_limit: int = 95, overlay_color: str = "#000000", parent=None):
        super().__init__(parent)
        self.monitor_info = monitor_info
        self.dim_level = initial_dim
        self.max_dim_limit = max_dim_limit
        self.overlay_color = overlay_color
        self.preset_buttons = {}
        
        self.setObjectName("MonitorCard")
        self.setFixedSize(255, 330)
        self.init_ui()

    def init_ui(self):
        layout = QVBoxLayout(self)
        layout.setContentsMargins(12, 12, 12, 12)
        layout.setSpacing(6)
        
        # Header Bar: Display Index & Primary Badge
        top_bar = QHBoxLayout()
        top_bar.setSpacing(4)
        
        disp_tag = QLabel(f"Display {self.monitor_info.index}")
        disp_tag.setStyleSheet("font-size: 13px; font-weight: 800; color: #FFFFFF;")
        top_bar.addWidget(disp_tag)
        
        if self.monitor_info.is_primary:
            badge = QLabel("PRIMARY")
            badge.setObjectName("BadgePrimary")
            top_bar.addWidget(badge)
        else:
            badge = QLabel("DISPLAY")
            badge.setObjectName("BadgeSecondary")
            top_bar.addWidget(badge)
            
        top_bar.addStretch()
        layout.addLayout(top_bar)

        # Monitor Model Name
        model_label = QLabel(self.monitor_info.model_name)
        model_label.setStyleSheet("color: #00FF66; font-size: 11px; font-weight: bold;")
        model_label.setWordWrap(True)
        layout.addWidget(model_label)
        
        # Subtitle Info: Resolution & Refresh Rate
        res_label = QLabel(f"{self.monitor_info.width} × {self.monitor_info.height} @ {self.monitor_info.refresh_rate}Hz")
        res_label.setStyleSheet("color: #8E95A5; font-size: 10px; font-weight: 600;")
        layout.addWidget(res_label)
        
        # Live Screen Preview Box
        preview_container = QHBoxLayout()
        self.preview = MonitorPreviewWidget()
        self.preview.set_dim(self.dim_level, self.overlay_color)
        preview_container.addWidget(self.preview, alignment=Qt.AlignmentFlag.AlignCenter)
        layout.addLayout(preview_container)
        
        # Dimmer Percentage Badge
        dim_display_layout = QHBoxLayout()
        dim_display_layout.addStretch()
        
        self.dim_value_label = QLabel(f"{self.dim_level}%")
        self.dim_value_label.setObjectName("DimmerValueBadge")
        dim_display_layout.addWidget(self.dim_value_label)
        
        dim_tag = QLabel("DIMMED")
        dim_tag.setStyleSheet("color: #8E95A5; font-size: 10px; font-weight: 800; margin-left: 4px;")
        dim_display_layout.addWidget(dim_tag, alignment=Qt.AlignmentFlag.AlignBottom)
        
        dim_display_layout.addStretch()
        layout.addLayout(dim_display_layout)
        
        # Dimmer Slider (0 to max_dim_limit)
        self.slider = QSlider(Qt.Orientation.Horizontal)
        self.slider.setRange(0, self.max_dim_limit)
        self.slider.setValue(self.dim_level)
        self.slider.setCursor(Qt.CursorShape.PointingHandCursor)
        self.slider.valueChanged.connect(self._on_slider_changed)
        layout.addWidget(self.slider)
        
        # Quick Presets Buttons (0%, 25%, 50%, 75%, max_dim_limit%)
        self.presets_layout = QHBoxLayout()
        self.presets_layout.setSpacing(4)
        layout.addLayout(self.presets_layout)
        self._rebuild_preset_buttons()
        
        # Toggle Section (Button + Animated Toggle Switch)
        toggle_layout = QHBoxLayout()
        toggle_layout.setSpacing(8)

        self.toggle_btn = QPushButton("Turn Dimmer On")
        self.toggle_btn.setCursor(Qt.CursorShape.PointingHandCursor)
        self.toggle_btn.clicked.connect(self._toggle_dimmer)
        toggle_layout.addWidget(self.toggle_btn, stretch=1)

        self.toggle_switch = AnimatedToggleSwitch(checked=(self.dim_level > 0))
        self.toggle_switch.toggled.connect(self._on_switch_toggled)
        toggle_layout.addWidget(self.toggle_switch)

        layout.addLayout(toggle_layout)
        
        self.update_active_states()

    def _rebuild_preset_buttons(self):
        while self.presets_layout.count():
            item = self.presets_layout.takeAt(0)
            w = item.widget()
            if w:
                w.deleteLater()

        self.preset_buttons.clear()
        preset_vals = [0, 25, 50, 75, self.max_dim_limit]
        preset_vals = sorted(list(set(preset_vals)))

        for val in preset_vals:
            btn = QPushButton(f"{val}%")
            btn.setCursor(Qt.CursorShape.PointingHandCursor)
            btn.clicked.connect(lambda _, v=val: self.set_dim(v))
            self.preset_buttons[val] = btn
            self.presets_layout.addWidget(btn)

    def set_max_dim_limit(self, max_limit: int):
        self.max_dim_limit = max_limit
        self.slider.setRange(0, max_limit)
        if self.dim_level > max_limit:
            self.set_dim(max_limit)
        self._rebuild_preset_buttons()
        self.update_active_states()

    def _on_slider_changed(self, val: int):
        self.dim_level = val
        self.dim_value_label.setText(f"{val}%")
        self.preview.set_dim(val, self.overlay_color)
        self.update_active_states()
        self.dim_changed.emit(self.monitor_info.name, val)

    def set_dim(self, val: int):
        val = min(val, self.max_dim_limit)
        self.slider.setValue(val)

    def set_overlay_color(self, hex_color: str):
        self.overlay_color = hex_color
        self.preview.set_dim(self.dim_level, hex_color)

    def _toggle_dimmer(self):
        if self.dim_level > 0:
            self.set_dim(0)
        else:
            self.set_dim(50)

    def _on_switch_toggled(self, checked: bool):
        if checked and self.dim_level == 0:
            self.set_dim(50)
        elif not checked and self.dim_level > 0:
            self.set_dim(0)

    def update_active_states(self):
        is_dim_active = (self.dim_level > 0)
        self.toggle_btn.setText("Dimmer Active (Reset)" if is_dim_active else "Turn Dimmer On")
        self.toggle_switch.setChecked(is_dim_active, animate=True)
        
        if is_dim_active:
            self.toggle_btn.setStyleSheet("""
                QPushButton {
                    background-color: #00FF66;
                    color: #000000;
                    border: 1px solid #00FF66;
                    border-radius: 8px;
                    padding: 5px 10px;
                    font-size: 11px;
                    font-weight: 800;
                    min-height: 18px;
                }
                QPushButton:hover {
                    background-color: #33FF85;
                    border-color: #33FF85;
                }
            """)
        else:
            self.toggle_btn.setStyleSheet("""
                QPushButton {
                    background-color: #0A0D12;
                    color: #FFFFFF;
                    border: 1px solid #1C232E;
                    border-radius: 8px;
                    padding: 5px 10px;
                    font-size: 11px;
                    font-weight: 700;
                    min-height: 18px;
                }
                QPushButton:hover {
                    background-color: #121822;
                    border-color: #00FF66;
                    color: #00FF66;
                }
            """)

        for val, btn in self.preset_buttons.items():
            is_active = (self.dim_level == val)
            if is_active:
                btn.setStyleSheet("""
                    QPushButton {
                        background-color: #00FF66;
                        color: #000000;
                        border: 1px solid #00FF66;
                        border-radius: 6px;
                        padding: 4px 6px;
                        font-size: 10px;
                        font-weight: 800;
                        min-height: 16px;
                    }
                """)
            else:
                btn.setStyleSheet("""
                    QPushButton {
                        background-color: #0A0D12;
                        color: #FFFFFF;
                        border: 1px solid #1C232E;
                        border-radius: 6px;
                        padding: 4px 6px;
                        font-size: 10px;
                        font-weight: 700;
                        min-height: 16px;
                    }
                    QPushButton:hover {
                        background-color: #121822;
                        color: #00FF66;
                        border-color: #00FF66;
                    }
                """)
