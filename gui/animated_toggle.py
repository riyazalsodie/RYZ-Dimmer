from PyQt6.QtCore import Qt, QPropertyAnimation, pyqtProperty, QEasingCurve, pyqtSignal, QRectF
from PyQt6.QtWidgets import QWidget
from PyQt6.QtGui import QColor, QPainter, QBrush, QPen, QFont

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

class AnimatedTabSegmentSwitch(QWidget):
    """Spacious, modern iOS/macOS-style animated segment control for top tab switching."""
    tab_changed = pyqtSignal(int)

    def __init__(self, tabs=["Monitors Dashboard", "Settings"], parent=None):
        super().__init__(parent)
        self.tabs = tabs
        self._active_index = 0
        self._anim_pos = 0.0
        
        self.setFixedHeight(34)
        self.setFixedWidth(275)
        self.setCursor(Qt.CursorShape.PointingHandCursor)

        self._anim = QPropertyAnimation(self, b"anim_pos", self)
        self._anim.setDuration(200)
        self._anim.setEasingCurve(QEasingCurve.Type.OutCubic)

    @pyqtProperty(float)
    def anim_pos(self):
        return self._anim_pos

    @anim_pos.setter
    def anim_pos(self, pos: float):
        self._anim_pos = pos
        self.update()

    def set_active_index(self, index: int, animate: bool = True):
        if index == self._active_index and self._anim_pos == float(index):
            return
        self._active_index = index
        target = float(index)
        if animate:
            self._anim.stop()
            self._anim.setStartValue(self._anim_pos)
            self._anim.setEndValue(target)
            self._anim.start()
        else:
            self._anim_pos = target
            self.update()
        self.tab_changed.emit(index)

    def mousePressEvent(self, event):
        if event.button() == Qt.MouseButton.LeftButton:
            segment_width = self.width() / float(len(self.tabs))
            click_x = event.position().x()
            clicked_idx = min(int(click_x / segment_width), len(self.tabs) - 1)
            self.set_active_index(clicked_idx, animate=True)

    def paintEvent(self, event):
        painter = QPainter(self)
        painter.setRenderHint(QPainter.RenderHint.Antialiasing, True)

        rect = self.rect().adjusted(1, 1, -1, -1)
        
        # 1. Base Track Background
        painter.setBrush(QBrush(QColor("#080B10")))
        painter.setPen(QPen(QColor("#1C232E"), 1))
        painter.drawRoundedRect(rect, 10, 10)

        # 2. Calculate Sliding Cyber Green Pill Handle Position
        num_tabs = len(self.tabs)
        segment_w = (rect.width() - 4) / float(num_tabs)
        handle_x = rect.x() + 2 + (self._anim_pos * segment_w)
        handle_rect = QRectF(handle_x, rect.y() + 2, segment_w, rect.height() - 4)

        # 3. Draw Cyber Green Pill Handle
        painter.setBrush(QBrush(QColor("#00FF66")))
        painter.setPen(Qt.PenStyle.NoPen)
        painter.drawRoundedRect(handle_rect, 8, 8)

        # 4. Render Tab Labels
        font = QFont("Nasalization", 10, QFont.Weight.Bold)
        painter.setFont(font)

        for idx, text in enumerate(self.tabs):
            tab_x = rect.x() + 2 + (idx * segment_w)
            tab_rect = QRectF(tab_x, rect.y(), segment_w, rect.height())

            # Interpolate text color: Black (#000000) when active, Gray (#8E95A5) when inactive
            dist_to_active = abs(self._anim_pos - float(idx))
            if dist_to_active < 0.5:
                painter.setPen(QPen(QColor("#000000")))
            else:
                painter.setPen(QPen(QColor("#8E95A5")))

            painter.drawText(tab_rect, Qt.AlignmentFlag.AlignCenter, text)
