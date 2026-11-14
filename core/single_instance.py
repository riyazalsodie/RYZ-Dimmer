"""Single-instance guard with a 'show dashboard' request.

If the user launches RYZ Dimmer again (desktop shortcut, Run key, etc.) the
second process exits immediately and asks the already-running instance to come
to the front. This prevents duplicate trays/windows and the "my window went
behind / disappeared" behaviour caused by two copies fighting each other.

Implementation uses QSharedMemory (a named file mapping on Windows), which is
atomic across processes. A small polling timer lets the primary instance react
to a request without needing a network server.
"""

from PyQt6.QtCore import QObject, QSharedMemory, QTimer, pyqtSignal


class SingleInstanceGuard(QObject):
    show_requested = pyqtSignal()

    def __init__(self, key: str, parent=None):
        super().__init__(parent)
        self.key = key
        self.is_primary = False
        # Keep the memory object alive for the whole process lifetime.
        self.memory = QSharedMemory(key)

        # create() is atomic: exactly one process gets the segment.
        self.is_primary = self.memory.create(1)

        if not self.is_primary:
            self._request_show()
            return

        self.memory.lock()
        self.memory.data()[0] = b"\x00"
        self.memory.unlock()

        self._poll_timer = QTimer(self)
        self._poll_timer.setInterval(300)
        self._poll_timer.timeout.connect(self._check_request)

    def start_polling(self):
        """Start listening for show requests (call after connecting the signal)."""
        if self.is_primary and not self._poll_timer.isActive():
            self._poll_timer.start()

    def _request_show(self):
        """Secondary process: leave a flag for the primary, then exit."""
        if not self.memory.attach():
            return
        try:
            self.memory.lock()
            self.memory.data()[0] = b"\x01"
            self.memory.unlock()
        finally:
            self.memory.detach()

    def _check_request(self):
        # The primary is attached for its whole lifetime (create() attaches).
        try:
            self.memory.lock()
            requested = self.memory.data().asstring(1) == b"\x01"
            if requested:
                self.memory.data()[0] = b"\x00"
            self.memory.unlock()
        except Exception as exc:
            print(f"[SingleInstanceGuard] poll error: {exc}")
            return

        if requested:
            self.show_requested.emit()
