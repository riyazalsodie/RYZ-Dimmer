from PyQt6.QtCore import Qt, QPointF, QRectF, pyqtProperty, QPropertyAnimation, QEasingCurve
from PyQt6.QtWidgets import QSlider
from PyQt6.QtGui import QPainter, QBrush, QPen, QColor

class ModernSlider(QSlider):
    """
    A premium, custom-painted slider widget featuring smooth hover 
    and press animations, neon cyber-green accents, and a precise click-to-position behavior.
    """
    def __init__(self, orientation=Qt.Orientation.Horizontal, parent=None):
        super().__init__(orientation, parent)
        self._hover_progress = 0.0
        self._press_progress = 0.0
        self._is_pressed = False
        self._is_hovered = False

        # Hover size/glow animation
        self.hover_anim = QPropertyAnimation(self, b"hover_progress", self)
        self.hover_anim.setDuration(120)
        self.hover_anim.setEasingCurve(QEasingCurve.Type.OutCubic)

        # Press size/glow animation
        self.press_anim = QPropertyAnimation(self, b"press_progress", self)
        self.press_anim.setDuration(120)
        self.press_anim.setEasingCurve(QEasingCurve.Type.OutCubic)

        self.setCursor(Qt.CursorShape.PointingHandCursor)
        # Ensure we track mouse movement even when not clicked to handle hover transitions smoothly
        self.setMouseTracking(True)
        # Set a fixed height to prevent vertical clipping of the animated handle & glow halo
        self.setFixedHeight(32)

    @pyqtProperty(float)
    def hover_progress(self):
        return self._hover_progress

    @hover_progress.setter
    def hover_progress(self, val):
        self._hover_progress = val
        self.update()

    @pyqtProperty(float)
    def press_progress(self):
        return self._press_progress

    @press_progress.setter
    def press_progress(self, val):
        self._press_progress = val
        self.update()

    def _update_hover_animation(self, active: bool):
        self.hover_anim.stop()
        self.hover_anim.setStartValue(self._hover_progress)
        self.hover_anim.setEndValue(1.0 if active else 0.0)
        self.hover_anim.start()

    def _update_press_animation(self, active: bool):
        self.press_anim.stop()
        self.press_anim.setStartValue(self._press_progress)
        self.press_anim.setEndValue(1.0 if active else 0.0)
        self.press_anim.start()

    def enterEvent(self, event):
        self._is_hovered = True
        self._update_hover_animation(True)
        super().enterEvent(event)

    def leaveEvent(self, event):
        self._is_hovered = False
        self._update_hover_animation(False)
        super().leaveEvent(event)

    def mousePressEvent(self, event):
        if event.button() == Qt.MouseButton.LeftButton:
            self._is_pressed = True
            self._update_press_animation(True)
            self._update_value_from_pos(event.position().x())
            event.accept()
        else:
            super().mousePressEvent(event)

    def mouseMoveEvent(self, event):
        # Update hover state check
        if self._is_pressed:
            self._update_value_from_pos(event.position().x())
            event.accept()
        else:
            super().mouseMoveEvent(event)

    def mouseReleaseEvent(self, event):
        if event.button() == Qt.MouseButton.LeftButton:
            self._is_pressed = False
            self._update_press_animation(False)
            event.accept()
        else:
            super().mouseReleaseEvent(event)

    def _update_value_from_pos(self, x):
        margin = 16
        w = self.width() - 2 * margin
        if w <= 0:
            return
        rx = x - margin
        val = self.minimum() + ((self.maximum() - self.minimum()) * rx) / w
        val = max(self.minimum(), min(self.maximum(), int(round(val))))
        self.setValue(val)

    def _value_to_x(self, val):
        margin = 16
        w = self.width() - 2 * margin
        if w <= 0:
            return margin
        span = self.maximum() - self.minimum()
        if span == 0:
            return margin
        percentage = (val - self.minimum()) / span
        return margin + (percentage * w)

    def paintEvent(self, event):
        # We perform custom painting completely, bypassing standard QSlider appearance
        painter = QPainter(self)
        painter.setRenderHint(QPainter.RenderHint.Antialiasing, True)

        margin = 16
        cy = self.height() / 2.0
        val_x = self._value_to_x(self.value())

        # 1. Groove (background track)
        groove_height = 4.0
        groove_rect = QRectF(margin, cy - groove_height / 2.0, self.width() - 2 * margin, groove_height)
        
        painter.setPen(Qt.PenStyle.NoPen)
        # Premium dark grey background track
        painter.setBrush(QBrush(QColor("#161D26")))
        painter.drawRoundedRect(groove_rect, 2.0, 2.0)

        # 2. Active Track Fill (neon cyber green)
        if val_x > margin:
            active_rect = QRectF(margin, cy - groove_height / 2.0, val_x - margin, groove_height)
            painter.setBrush(QBrush(QColor("#00FF66")))
            painter.drawRoundedRect(active_rect, 2.0, 2.0)

        # 3. Handle radius calculations
        # Base radius: 5px
        # Hover increases by 2.5px
        # Press increases by another 1.5px
        r = 5.0 + (2.5 * self._hover_progress) + (1.5 * self._press_progress)

        # 4. Animated Glowing Halo
        halo_opacity = (0.25 * self._hover_progress) + (0.25 * self._press_progress)
        if halo_opacity > 0:
            # Halo radius expands dynamically
            halo_r = r + (3.0 * self._hover_progress) + (3.0 * self._press_progress)
            halo_color = QColor("#00FF66")
            halo_color.setAlphaF(halo_opacity)
            painter.setBrush(QBrush(halo_color))
            painter.drawEllipse(QPointF(val_x, cy), halo_r, halo_r)

        # 5. Draw Handle (thumb)
        # Outer handle body (solid cyber green)
        painter.setBrush(QBrush(QColor("#00FF66")))
        painter.setPen(QPen(QColor("#000000"), 1.8))
        painter.drawEllipse(QPointF(val_x, cy), r, r)

        # 6. Inner Dot indicator
        if self._hover_progress > 0 or self._press_progress > 0:
            inner_r = max(1.0, r - 3.5)
            painter.setBrush(QBrush(QColor("#000000")))
            painter.setPen(Qt.PenStyle.NoPen)
            painter.drawEllipse(QPointF(val_x, cy), inner_r, inner_r)
