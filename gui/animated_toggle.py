from PyQt6.QtCore import Qt, QPropertyAnimation, pyqtProperty, QEasingCurve, pyqtSignal
from PyQt6.QtWidgets import QWidget
from PyQt6.QtGui import QColor, QPainter, QBrush, QPen

class AnimatedToggleSwitch(QWidget):
    """Modern animated pill toggle switch with smooth sliding handle animation."""
    toggled = pyqtSignal(bool)

    def __init__(self, checked=False, parent=None):
        super().__init__(parent)
        self._checked = checked
        self._handle_position = 1.0 if checked else 0.0
        
        self.setFixedSize(48, 24)
        self.setCursor(Qt.CursorShape.PointingHandCursor)

        self._anim = QPropertyAnimation(self, b"handle_position", self)
        self._anim.setDuration(180)
        self._anim.setEasingCurve(QEasingCurve.Type.OutCubic)

    @pyqtProperty(float)
    def handle_position(self):
        return self._handle_position

    @handle_position.setter
    def handle_position(self, pos: float):
        self._handle_position = pos
        self.update()

    def isChecked(self) -> bool:
        return self._checked

    def setChecked(self, checked: bool, animate: bool = True):
        if self._checked == checked and self._handle_position == (1.0 if checked else 0.0):
            return
        self._checked = checked
        target = 1.0 if checked else 0.0
        if animate:
            self._animate_to(target)
        else:
            self._handle_position = target
            self.update()
        self.toggled.emit(self._checked)

    def _animate_to(self, target: float):
        self._anim.stop()
        self._anim.setStartValue(self._handle_position)
        self._anim.setEndValue(target)
        self._anim.start()

    def mousePressEvent(self, event):
        if event.button() == Qt.MouseButton.LeftButton:
            self.setChecked(not self._checked, animate=True)

    def paintEvent(self, event):
        painter = QPainter(self)
        painter.setRenderHint(QPainter.RenderHint.Antialiasing, True)

        # Track background color interpolation
        if self._checked:
            bg_color = QColor("#00FF66")
            handle_color = QColor("#000000")
            border_color = QColor("#00FF66")
        else:
            bg_color = QColor("#0D1117")
            handle_color = QColor("#8E95A5")
            border_color = QColor("#222A36")

        rect = self.rect().adjusted(1, 1, -1, -1)
        radius = rect.height() / 2.0

        # Draw pill track
        painter.setBrush(QBrush(bg_color))
        painter.setPen(QPen(border_color, 1.2))
        painter.drawRoundedRect(rect, radius, radius)

        # Calculate animated handle X position
        handle_diameter = rect.height() - 4
        margin = 2
        min_x = rect.x() + margin
        max_x = rect.right() - handle_diameter - margin
        x_pos = min_x + (max_x - min_x) * self._handle_position

        # Draw sliding handle circle
        painter.setBrush(QBrush(handle_color))
        painter.setPen(Qt.PenStyle.NoPen)
        painter.drawEllipse(int(x_pos), int(rect.y() + margin), int(handle_diameter), int(handle_diameter))
