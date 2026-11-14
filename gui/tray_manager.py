from PyQt6.QtCore import QObject, QTimer, pyqtSignal, Qt
from PyQt6.QtWidgets import QSystemTrayIcon, QMenu, QWidgetAction, QWidget, QHBoxLayout, QLabel
from PyQt6.QtGui import QIcon, QAction

from styles.theme import STYLESHEET
from gui.slider import ModernSlider

class SliderMenuAction(QWidgetAction):
    """Custom menu action that embeds a ModernSlider with a dynamic value label into QMenu."""
    def __init__(self, initial_val: int, max_limit: int, callback, parent=None):
        super().__init__(parent)
        self.callback = callback

        # Create container widget
        self.container = QWidget()
        self.container.setStyleSheet("background: transparent; color: #FFFFFF;")

        layout = QHBoxLayout(self.container)
        layout.setContentsMargins(16, 4, 16, 4)
        layout.setSpacing(10)

        # Dynamic label showing current master dim level
        self.label = QLabel(f"Dim: {initial_val}%")
        self.label.setStyleSheet("font-weight: 800; color: #00FF66; font-size: 11px; font-family: 'Nasalization';")
        layout.addWidget(self.label)

        # Embed the ModernSlider custom widget
        self.slider = ModernSlider(Qt.Orientation.Horizontal)
        self.slider.setRange(0, max_limit)
        self.slider.setValue(initial_val)
        self.slider.setFixedWidth(120)
        self.slider.valueChanged.connect(self._on_value_changed)
        layout.addWidget(self.slider)

        self.setDefaultWidget(self.container)

    def _on_value_changed(self, val):
        self.label.setText(f"Dim: {val}%")
        self.callback(val)

class TrayManager(QObject):
    show_window_requested = pyqtSignal()
    minimize_requested = pyqtSignal()
    always_on_top_toggled = pyqtSignal(bool)
    dim_all_requested = pyqtSignal(int)
    exit_requested = pyqtSignal()

    def __init__(self, icon_path: str, initial_dim: int = 0, max_limit: int = 95,
                 always_on_top: bool = True, parent=None):
        super().__init__(parent)
        self.icon_path = icon_path
        self.initial_dim = initial_dim
        self.max_limit = max_limit
        self.always_on_top = always_on_top
        self.tray_icon = None
        self.slider_action = None
        self.menu = None
        self.action_always_on_top = None
        self._retry_timer = QTimer(self)
        self._retry_timer.setInterval(2000)
        self._retry_timer.timeout.connect(self.init_tray)
        self.init_tray()

    def init_tray(self):
        if self.tray_icon is not None:
            return

        if not QSystemTrayIcon.isSystemTrayAvailable():
            # At login Explorer's tray can take a moment to appear. Retry
            # instead of silently running with no way to restore the window.
            print("[TrayManager] System tray unavailable - retrying...")
            if not self._retry_timer.isActive():
                self._retry_timer.start()
            return

        self._retry_timer.stop()
        icon = QIcon(self.icon_path)
        self.tray_icon = QSystemTrayIcon(icon)
        self.tray_icon.setToolTip("RYZ Dimmer — Screen Dimmer Control")

        # Ultra-clean pitch-black context menu
        menu = QMenu()
        menu.setObjectName("TrayContextMenu")
        self._style_menu(menu)
        self.menu = menu

        # Header Title
        title_action = QAction("⚡ RYZ DIMMER", menu)
        title_action.setEnabled(False)
        menu.addAction(title_action)

        menu.addSeparator()

        # Open Action
        open_action = QAction("🎛 Open Dashboard", menu)
        open_action.triggered.connect(self.show_window_requested.emit)
        menu.addAction(open_action)

        # Minimize Action (always available even if the header is unreachable)
        minimize_action = QAction("🗕 Minimize to Tray", menu)
        minimize_action.triggered.connect(self.minimize_requested.emit)
        menu.addAction(minimize_action)

        # Always-on-top toggle, synced with the pin button in the dashboard
        self.action_always_on_top = QAction("📌 Always on Top", menu)
        self.action_always_on_top.setCheckable(True)
        self.action_always_on_top.setChecked(bool(self.always_on_top))
        self.action_always_on_top.toggled.connect(self.always_on_top_toggled.emit)
        menu.addAction(self.action_always_on_top)

        # Embedded Slider Control Action
        self.slider_action = SliderMenuAction(
            self.initial_dim,
            self.max_limit,
            self.dim_all_requested.emit,
            menu
        )
        menu.addAction(self.slider_action)

        menu.addSeparator()

        # Exit Action
        exit_action = QAction("✕ Exit RYZ Dimmer", menu)
        exit_action.triggered.connect(self.exit_requested.emit)
        menu.addAction(exit_action)

        self.tray_icon.setContextMenu(menu)
        self.tray_icon.activated.connect(self._on_tray_activated)
        self.tray_icon.show()

    @property
    def is_ready(self) -> bool:
        return self.tray_icon is not None

    def set_slider_value(self, val: int):
        """Allows main window changes to synchronize back to the tray slider."""
        if self.slider_action:
            self.slider_action.slider.blockSignals(True)
            self.slider_action.slider.setValue(val)
            self.slider_action.label.setText(f"Dim: {val}%")
            self.slider_action.slider.blockSignals(False)

    def set_always_on_top_state(self, enabled: bool):
        """Sync the tray checkbox without re-emitting the toggle signal."""
        self.always_on_top = bool(enabled)
        if self.action_always_on_top is not None:
            self.action_always_on_top.blockSignals(True)
            self.action_always_on_top.setChecked(bool(enabled))
            self.action_always_on_top.blockSignals(False)

    def _style_menu(self, menu: QMenu):
        """Applies rounded corners and pure pitch-black styling to context menu popups."""
        menu.setWindowFlags(
            menu.windowFlags()
            | Qt.WindowType.FramelessWindowHint
            | Qt.WindowType.NoDropShadowWindowHint
            | Qt.WindowType.WindowStaysOnTopHint
        )
        menu.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground, True)
        menu.setStyleSheet(STYLESHEET)

    def _on_tray_activated(self, reason):
        if reason in (QSystemTrayIcon.ActivationReason.Trigger, QSystemTrayIcon.ActivationReason.DoubleClick):
            self.show_window_requested.emit()

    def show_message(self, title: str, message: str):
        if self.tray_icon and self.tray_icon.isVisible():
            self.tray_icon.showMessage(title, message, QSystemTrayIcon.MessageIcon.Information, 3000)
