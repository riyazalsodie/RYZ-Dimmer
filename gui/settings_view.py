import math
from PyQt6.QtCore import Qt, pyqtSignal, QTimer, QUrl, QRectF
from PyQt6.QtWidgets import (
    QWidget, QVBoxLayout, QHBoxLayout, QLabel, QFrame
)
from PyQt6.QtGui import QPainter, QLinearGradient, QColor, QFont, QPen, QDesktopServices, QFontMetrics
from gui.slider import ModernSlider
from core.autostart_manager import AutoStartManager
from gui.animated_toggle import AnimatedToggleSwitch

class DeveloperCreditsLabel(QLabel):
    """Custom label showing centered 'DEVELOPED BY R ! Y 4 Z' with a modern animated green gradient effect."""
    def __init__(self, prefix="DEVELOPED BY ", author="R ! Y 4 Z", url="https://riyazz.dev", parent=None):
        super().__init__(parent)
        self.prefix = prefix
        self.author = author
        self.url = url
        self.anim_time = 0.0
        self._is_hovered = False

        self.setCursor(Qt.CursorShape.PointingHandCursor)
        self.setFixedHeight(24)
        self.setFixedWidth(320) # Plenty of width to center and show badge on hover

        # Smooth 50fps animation timer
        self.timer = QTimer(self)
        self.timer.timeout.connect(self._update_animation)
        self.timer.start(20)

    def _update_animation(self):
        self.anim_time = (self.anim_time + 0.04) % (2.0 * math.pi)
        self.update()

    def enterEvent(self, event):
        self._is_hovered = True
        self.update()
        super().enterEvent(event)

    def leaveEvent(self, event):
        self._is_hovered = False
        self.update()
        super().leaveEvent(event)

    def mousePressEvent(self, event):
        if event.button() == Qt.MouseButton.LeftButton:
            QDesktopServices.openUrl(QUrl(self.url))
            event.accept()
        else:
            super().mousePressEvent(event)

    def paintEvent(self, event):
        painter = QPainter(self)
        painter.setRenderHint(QPainter.RenderHint.Antialiasing, True)

        # Base Font Settings using Nasalization
        font = QFont("Nasalization")
        font.setPixelSize(10)
        font.setWeight(QFont.Weight.Bold)
        font.setLetterSpacing(QFont.SpacingType.AbsoluteSpacing, 0.8)
        painter.setFont(font)

        fm = QFontMetrics(font)
        prefix_w = fm.horizontalAdvance(self.prefix)
        author_w = fm.horizontalAdvance(self.author)
        total_w = prefix_w + author_w
        w = self.width()

        # Calculate start X to center the entire text
        start_x = int((w - total_w) / 2.0)

        # 1. Draw "DEVELOPED BY " in sleek gray
        painter.setPen(QColor("#8E95A5"))
        prefix_rect = QRectF(start_x, 0, prefix_w, self.height())
        painter.drawText(prefix_rect, Qt.AlignmentFlag.AlignLeft | Qt.AlignmentFlag.AlignVCenter, self.prefix)

        # 2. Draw "R ! Y 4 Z" in animated green & white shimmer
        author_x = start_x + prefix_w
        gradient = QLinearGradient(author_x, 0, author_x + author_w, 0)

        # Shimmer position cycles from -0.3 to 1.3 across the text width
        shimmer_pos = -0.3 + 1.6 * (self.anim_time / (2.0 * math.pi))
        
        green_color = QColor("#00FF66")
        white_color = QColor("#FFFFFF")
        
        # Calculate stops for a smooth moving white band
        s_left = max(0.0, min(1.0, shimmer_pos - 0.15))
        s_mid = max(0.0, min(1.0, shimmer_pos))
        s_right = max(0.0, min(1.0, shimmer_pos + 0.15))
        
        gradient.setColorAt(0.0, green_color)
        if s_left > 0.0:
            gradient.setColorAt(s_left, green_color)
        gradient.setColorAt(s_mid, white_color)
        if s_right < 1.0:
            gradient.setColorAt(s_right, green_color)
        gradient.setColorAt(1.0, green_color)

        pen = QPen()
        pen.setBrush(gradient)
        painter.setPen(pen)

        author_rect = QRectF(author_x, 0, author_w, self.height())
        painter.drawText(author_rect, Qt.AlignmentFlag.AlignLeft | Qt.AlignmentFlag.AlignVCenter, self.author)

        # 3. Draw hover effects (Underline under author name & dynamic green badge)
        if self._is_hovered:
            # Underline the author
            rect = self.rect()
            underline_y = int(rect.height() / 2.0 + fm.height() / 2.0 - 1)
            painter.setPen(QPen(green_color, 1.2))
            painter.drawLine(author_x, underline_y, author_x + author_w, underline_y)

            # Draw "↗ (riyazz.dev)" link badge using Nasalization
            badge_font = QFont("Nasalization")
            badge_font.setPixelSize(9)
            badge_font.setWeight(QFont.Weight.Bold)
            painter.setFont(badge_font)
            painter.setPen(QPen(QColor("#00FF66")))

            badge_x = author_x + author_w + 6
            badge_rect = QRectF(badge_x, 0, w - badge_x, self.height())
            painter.drawText(badge_rect, Qt.AlignmentFlag.AlignLeft | Qt.AlignmentFlag.AlignVCenter, "↗ (riyazz.dev)")

class SettingsView(QWidget):
    settings_changed = pyqtSignal()

    def __init__(self, config_manager, overlay_manager, parent=None):
        super().__init__(parent)
        self.config_manager = config_manager
        self.overlay_manager = overlay_manager
        self.init_ui()

    def init_ui(self):
        main_layout = QVBoxLayout(self)
        main_layout.setContentsMargins(24, 20, 24, 16)
        main_layout.setSpacing(16)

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

        self.cap_slider = ModernSlider(Qt.Orientation.Horizontal)
        self.cap_slider.setRange(50, 95)
        self.cap_slider.setValue(max_limit)
        self.cap_slider.setCursor(Qt.CursorShape.PointingHandCursor)
        self.cap_slider.valueChanged.connect(self._on_cap_slider_changed)
        cap_layout.addWidget(self.cap_slider)

        card_layout.addLayout(cap_layout)

        main_layout.addWidget(card)
        main_layout.addStretch()

        # Footer Developer Credits with Compact 10px Font Size & Center Alignment
        footer_layout = QHBoxLayout()
        footer_layout.addStretch()

        self.author_label = DeveloperCreditsLabel("DEVELOPED BY ", "R ! Y 4 Z", "https://riyazz.dev")
        footer_layout.addWidget(self.author_label)

        footer_layout.addStretch()
        main_layout.addLayout(footer_layout)

    def _on_autostart_toggled(self, checked: bool):
        success = AutoStartManager.set_autostart(checked)
        self.config_manager.set("auto_start", checked)
        if not success:
            self.toggle_autostart.setChecked(not checked)

    def _on_cap_slider_changed(self, val: int):
        self.cap_val_label.setText(f"{val}%")
        self.config_manager.set("max_dim_limit", val)
        self.settings_changed.emit()
