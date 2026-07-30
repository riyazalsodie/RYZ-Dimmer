from PyQt6.QtCore import Qt, pyqtSignal, QTimer, QRectF
from PyQt6.QtWidgets import (
    QWidget, QFrame, QVBoxLayout, QHBoxLayout, QLabel
)
from PyQt6.QtGui import QColor, QPainter, QBrush, QPen, QScreen, QPixmap, QPainterPath
from gui.slider import ModernSlider

class MonitorPreviewWidget(QFrame):
    """Visual display frame capturing the actual live screen contents of the target monitor."""
    def __init__(self, screen: QScreen = None, parent=None):
        super().__init__(parent)
        self.screen = screen
        self.setFixedSize(160, 80)
        self.dim_level = 0
        self.color_hex = "#000000"
        self.screen_pixmap = None
        self.setStyleSheet("""
            background-color: #05070A;
            border: 1px solid #1C232E;
            border-radius: 8px;
        """)

        # Timer to refresh live screen capture every 4 seconds
        self.refresh_timer = QTimer(self)
        self.refresh_timer.timeout.connect(self.capture_screen)
        self.refresh_timer.start(4000)

        # Initial screen capture
        QTimer.singleShot(100, self.capture_screen)

    def capture_screen(self):
        """Grabs a live screenshot of the target monitor screen."""
        if self.screen:
            try:
                full_pix = self.screen.grabWindow(0)
                if not full_pix.isNull():
                    self.screen_pixmap = full_pix.scaled(
                        152, 72, 
                        Qt.AspectRatioMode.KeepAspectRatioByExpanding, 
                        Qt.TransformationMode.SmoothTransformation
                    )
                    self.update()
            except Exception as e:
                print(f"[MonitorPreviewWidget] Screen capture error: {e}")

    def set_dim(self, dim_level: int, color_hex: str = "#000000"):
        self.dim_level = dim_level
        self.color_hex = color_hex
        self.update()

    def paintEvent(self, event):
        super().paintEvent(event)
        painter = QPainter(self)
        painter.setRenderHint(QPainter.RenderHint.Antialiasing, True)
        painter.setRenderHint(QPainter.RenderHint.SmoothPixmapTransform, True)
        
        rect = self.rect().adjusted(4, 4, -4, -4)
        rect_f = QRectF(rect)

        # Clip painter path to rounded rect
        clip_path = QPainterPath()
        clip_path.addRoundedRect(rect_f, 5.0, 5.0)
        painter.setClipPath(clip_path)

        # 1. Draw Real Live Screen Screenshot if available
        if self.screen_pixmap and not self.screen_pixmap.isNull():
            px_x = int(rect.x() + (rect.width() - self.screen_pixmap.width()) / 2)
            px_y = int(rect.y() + (rect.height() - self.screen_pixmap.height()) / 2)
            painter.drawPixmap(px_x, px_y, self.screen_pixmap)
        else:
            # Fallback simulated wallpaper base
            painter.setBrush(QBrush(QColor("#131922")))
            painter.setPen(Qt.PenStyle.NoPen)
            painter.drawRect(rect)
            
            painter.setBrush(QBrush(QColor("#00FF66")))
            painter.drawRoundedRect(rect.x() + 8, rect.y() + 8, 50, 26, 3, 3)
            
            painter.setBrush(QBrush(QColor("#242D3C")))
            painter.drawRoundedRect(rect.x() + 66, rect.y() + 8, 70, 40, 3, 3)
            
            painter.setBrush(QBrush(QColor("#000000")))
            painter.drawRect(rect.x() + 4, rect.bottom() - 10, rect.width() - 8, 7)

        # 2. Live Dimmer Overlay Simulation over Real Screen
        if self.dim_level > 0:
            qcolor = QColor(self.color_hex)
            alpha = int((self.dim_level / 100.0) * 235)
            overlay_color = QColor(qcolor.red(), qcolor.green(), qcolor.blue(), alpha)
            painter.setBrush(QBrush(overlay_color))
            painter.setPen(Qt.PenStyle.NoPen)
            painter.drawRect(rect)

        # Active glowing border indicator
        painter.setClipping(False)
        if self.dim_level > 0:
            painter.setBrush(Qt.BrushStyle.NoBrush)
            painter.setPen(QPen(QColor("#00FF66"), 1.2))
            painter.drawRoundedRect(rect_f, 5.0, 5.0)

class MonitorCard(QFrame):
    """Ultra-clean, modern control card for a single monitor."""
    dim_changed = pyqtSignal(str, int)  # monitor_name, dim_level

    def __init__(self, monitor_info, initial_dim: int = 0, max_dim_limit: int = 95, overlay_color: str = "#000000", parent=None):
        super().__init__(parent)
        self.monitor_info = monitor_info
        self.dim_level = initial_dim
        self.max_dim_limit = max_dim_limit
        self.overlay_color = overlay_color
        
        self.setObjectName("MonitorCard")
        self.setFixedSize(245, 275)
        self.init_ui()

    def init_ui(self):
        layout = QVBoxLayout(self)
        layout.setContentsMargins(14, 14, 14, 14)
        layout.setSpacing(8)
        
        # Header Bar: Display Index & Primary Badge
        top_bar = QHBoxLayout()
        top_bar.setSpacing(4)
        
        disp_tag = QLabel(f"Display {self.monitor_info.index}")
        disp_tag.setStyleSheet("font-size: 14px; font-weight: 800; color: #FFFFFF;")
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
        
        # Real Live Screen Preview Box
        preview_container = QHBoxLayout()
        self.preview = MonitorPreviewWidget(screen=self.monitor_info.screen)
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
        self.slider = ModernSlider(Qt.Orientation.Horizontal)
        self.slider.setRange(0, self.max_dim_limit)
        self.slider.setValue(self.dim_level)
        self.slider.setCursor(Qt.CursorShape.PointingHandCursor)
        self.slider.valueChanged.connect(self._on_slider_changed)
        layout.addWidget(self.slider)

    def set_max_dim_limit(self, max_limit: int):
        self.max_dim_limit = max_limit
        self.slider.setRange(0, max_limit)
        if self.dim_level > max_limit:
            self.set_dim(max_limit)

    def _on_slider_changed(self, val: int):
        self.dim_level = val
        self.dim_value_label.setText(f"{val}%")
        self.preview.set_dim(val, self.overlay_color)
        self.dim_changed.emit(self.monitor_info.name, val)

    def set_dim(self, val: int):
        val = min(val, self.max_dim_limit)
        self.slider.setValue(val)

    def set_overlay_color(self, hex_color: str):
        self.overlay_color = hex_color
        self.preview.set_dim(self.dim_level, hex_color)
