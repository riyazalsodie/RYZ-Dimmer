import sys
import os
import winreg

APP_NAME = "RYZDimmer"
RUN_SUBKEY = r"Software\Microsoft\Windows\CurrentVersion\Run"


class AutoStartManager:
    APP_NAME = APP_NAME

    @staticmethod
    def get_executable_command() -> str:
        """Returns the command line that should run when Windows starts.

        NOTE: we intentionally do NOT force ``--minimized`` here. Whether the
        dashboard opens or starts in the tray is controlled by the user's
        "Minimize to tray on startup" setting. Forcing --minimized used to make
        the window disappear after every reboot even when the user expected it
        to be visible on top.
        """
        if getattr(sys, "frozen", False):
            # PyInstaller binary executable
            exe_path = sys.executable
            return f'"{exe_path}" --autostart'
        else:
            # Running as script via python/pythonw
            py_exe = sys.executable
            if py_exe.endswith("python.exe"):
                pyw = os.path.join(os.path.dirname(py_exe), "pythonw.exe")
                if os.path.exists(pyw):
                    py_exe = pyw
            script_path = os.path.abspath(sys.argv[0])
            return f'"{py_exe}" "{script_path}" --autostart'

    @classmethod
    def get_registered_command(cls) -> str:
        """Returns the currently registered Run-key command, or an empty string."""
        try:
            key = winreg.OpenKey(winreg.HKEY_CURRENT_USER, RUN_SUBKEY, 0, winreg.KEY_READ)
            try:
                val, _ = winreg.QueryValueEx(key, cls.APP_NAME)
                return str(val or "")
            finally:
                winreg.CloseKey(key)
        except Exception:
            return ""

    @staticmethod
    def _normalize(command: str) -> str:
        """Normalize a command string for comparison (quotes/case/whitespace)."""
        return " ".join(command.strip().strip('"').replace('"', "").split()).lower()

    @classmethod
    def is_autostart_enabled(cls) -> bool:
        return bool(cls.get_registered_command().strip())

    @classmethod
    def set_autostart(cls, enable: bool) -> bool:
        try:
            # CreateKey also creates the Run key if it is somehow missing
            key = winreg.CreateKeyEx(
                winreg.HKEY_CURRENT_USER,
                RUN_SUBKEY,
                0,
                winreg.KEY_SET_VALUE | winreg.KEY_READ,
            )
            try:
                if enable:
                    cmd = cls.get_executable_command()
                    winreg.SetValueEx(key, cls.APP_NAME, 0, winreg.REG_SZ, cmd)
                    print(f"[AutoStartManager] Enabled registry startup: {cmd}")
                else:
                    try:
                        winreg.DeleteValue(key, cls.APP_NAME)
                        print("[AutoStartManager] Disabled registry startup")
                    except FileNotFoundError:
                        pass
            finally:
                winreg.CloseKey(key)
            return True
        except Exception as e:
            print(f"[AutoStartManager] Registry error: {e}")
            return False

    @classmethod
    def sync_autostart(cls, enabled: bool, repair_path: bool = True) -> bool:
        """Self-heal the Run-key entry against the current executable path.

        - enabled + missing entry          -> create it
        - enabled + stale path/arguments   -> rewrite it (e.g. after an update)
        - disabled + leftover entry        -> remove it
        """
        registered = cls.get_registered_command()
        desired = cls.get_executable_command() if enabled else ""

        if not enabled:
            if registered:
                return cls.set_autostart(False)
            return True

        if not repair_path:
            return bool(registered)

        if cls._normalize(registered) != cls._normalize(desired):
            return cls.set_autostart(True)
        return True
