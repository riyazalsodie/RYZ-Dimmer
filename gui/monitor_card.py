from PyQt6.QtCore import Qt, pyqtSignal, QSize
from PyQt6.QtWidgets import (
    QWidget, QFrame, QVBoxLayout, QHBoxLayout, QLabel, 
    QSlider, QPushButton, QGraphicsDropShadowEffect
)
from PyQt6.QtGui import QColor, QPainter, QBrush, QPen

class MonitorPreviewWidget(QFrame):
    """Miniature visual display frame simulating dimming effect."""
    def __init__(self, parent=None):
        super().__init__(parent)
        self.setFixedSize(180, 100)
        self.dim_level = 0
        self.color_hex = "#000000"
        self.setStyleSheet("""
            background-color: #0A0D10;
            border: 2px solid #202632;
            border-radius: 10px;
        """)

    def set_dim(self, dim_level: int, color_hex: str = "#000000"):
        self.dim_level = dim_level
        self.color_hex = color_hex
        self.update()

    def paintEvent(self, event):
        super().paintEvent(event)
        painter = QPainter(self)
        painter.setRenderHint(QPainter.RenderHint.Antialiasing)
        
        rect = self.rect().adjusted(4, 4, -4, -4)
        
        # Simulate desktop wallpaper background (cyber gradient)
        bg_brush = QBrush(QColor("#161A22"))
        painter.setBrush(bg_brush)
        painter.setPen(Qt.PenStyle.NoPen)
        painter.drawRoundedRect(rect, 6, 6)
        
        # Simulate desktop UI elements (mini taskbar & windows)
        painter.setBrush(QBrush(QColor("#00FF66")))
        painter.drawRoundedRect(rect.x() + 10, rect.y() + 15, 60, 30, 4, 4)
        
        painter.setBrush(QBrush(QColor("#2A313E")))
        painter.drawRoundedRect(rect.x() + 80, rect.y() + 15, 80, 45, 4, 4)
        
        painter.setBrush(QBrush(QColor("#0D1015")))
        painter.drawRoundedRect(rect.x() + 5, rect.bottom() - 12, rect.width() - 10, 8, 2, 2)
        
        # Draw Dimmer Overlay simulation
        if self.dim_level > 0:
            qcolor = QColor(self.color_hex)
            alpha = int((self.dim_level / 100.0) * 230)
            overlay_color = QColor(qcolor.red(), qcolor.green(), qcolor.blue(), alpha)
            painter.setBrush(QBrush(overlay_color))
            painter.drawRoundedRect(rect, 6, 6)

class MonitorCard(QFrame):
    """Interactive control card for a single monitor."""
    dim_changed = pyqtSignal(str, int)  # monitor_name, dim_level

    def __init__(self, monitor_info, initial_dim: int = 0, overlay_color: str = "#000000", parent=None):
        super().__init__(parent)
        self.monitor_info = monitor_info
        self.dim_level = initial_dim
        self.overlay_color = overlay_color
        
        self.setObjectName("MonitorCard")
        self.setFixedSize(280, 420)
        
        self.init_ui()

    def init_ui(self):
        layout = QVBoxLayout(self)
        layout.setContentsMargins(18, 18, 18, 18)
        layout.setSpacing(12)
        
        # Top Header: Monitor Name & Primary Badge
        top_bar = QHBoxLayout()
        top_bar.setSpacing(6)
        
        title_label = QLabel(f"Display {self.monitor_info.index}")
        title_label.setStyleSheet("font-size: 16px; font-weight: bold; color: #FFFFFF;")
        top_bar.addWidget(title_label)
        
        if self.monitor_info.is_primary:
            badge = QLabel("PRIMARY")
            badge.setObjectName("BadgePrimary")
            top_bar.addWidget(badge)
        else:
            badge = QLabel("SECONDARY")
            badge.setObjectName("BadgeSecondary")
            top_bar.addWidget(badge)
            
        top_bar.addStretch()
        layout.addLayout(top_bar)
        
        # Subtitle: Resolution & Refresh Rate
        res_label = QLabel(f"{self.monitor_info.width}x{self.monitor_info.height} @ {self.monitor_info.refresh_rate}Hz")
        res_label.setStyleSheet("color: #8E95A5; font-size: 11px; font-weight: 500;")
        layout.addWidget(res_label)
        
        # Live Miniature Monitor Screen Preview
        preview_container = QHBoxLayout()
        self.preview = MonitorPreviewWidget()
        self.preview.set_dim(self.dim_level, self.overlay_color)
        preview_container.addWidget(self.preview, alignment=Qt.AlignmentFlag.AlignCenter)
        layout.addLayout(preview_container)
        
        # Dimmer Level Big Percentage Display
        dim_display_layout = QHBoxLayout()
        dim_display_layout.addStretch()
        
        self.dim_value_label = QLabel(f"{self.dim_level}%")
        self.dim_value_label.setObjectName("DimmerValueBadge")
        dim_display_layout.addWidget(self.dim_value_label)
        
        dim_tag = QLabel("DIMMED")
        dim_tag.setStyleSheet("color: #8E95A5; font-size: 11px; font-weight: bold; margin-left: 4px;")
        dim_display_layout.addWidget(dim_tag, alignment=Qt.AlignmentFlag.AlignBottom)
        
        dim_display_layout.addStretch()
        layout.addLayout(dim_display_layout)
        
        # Slider
        self.slider = QSlider(Qt.Orientation.Horizontal)
        self.slider.setRange(0, 90)
        self.slider.setValue(self.dim_level)
        self.slider.valueChanged.connect(self._on_slider_changed)
        layout.addWidget(self.slider)
        
        # Quick Presets Buttons (0%, 25%, 50%, 75%, 90%)
        presets_layout = QHBoxLayout()
        presets_layout.setSpacing(6)
        
        for val in [0, 25, 50, 75, 90]:
            btn = QPushButton(f"{val}%")
            btn.setProperty("class", "PresetButton")
            btn.setCursor(Qt.CursorShape.PointingHandCursor)
            btn.clicked.connect(lambda _, v=val: self.set_dim(v))
            presets_layout.addWidget(btn)
            
        layout.addLayout(presets_layout)
        
        # Toggle Overlay Button
        self.toggle_btn = QPushButton("Toggle Dimmer")
        self.toggle_btn.setCursor(Qt.CursorShape.PointingHandCursor)
        self.toggle_btn.clicked.connect(self._toggle_dimmer)
        layout.addWidget(self.toggle_btn)
        
        self.update_button_style()

    def _on_slider_changed(self, val: int):
        self.dim_level = val
        self.dim_value_label.setText(f"{val}%")
        self.preview.set_dim(val, self.overlay_color)
        self.update_button_style()
        self.dim_changed.emit(self.monitor_info.name, val)

    def set_dim(self, val: int):
        self.slider.setValue(val)

    def set_overlay_color(self, hex_color: str):
        self.overlay_color = hex_color
        self.preview.set_dim(self.dim_level, hex_color)

    def _toggle_dimmer(self):
        if self.dim_level > 0:
            self.set_dim(0)
        else:
            self.set_dim(50)

    def update_button_style(self):
        if self.dim_level > 0:
            self.toggle_btn.setText("Active (Click to Reset)")
            self.toggle_btn.setObjectName("PrimaryButton")
        else:
            self.toggle_btn.setText("Turn Dimmer On")
            self.toggle_btn.setObjectName("")
        self.toggle_btn.setStyle(self.toggle_btn.style())
