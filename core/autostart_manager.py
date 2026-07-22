import sys
import os
import winreg

APP_NAME = "RYZDimmer"

class AutoStartManager:
    @staticmethod
    def get_executable_command() -> str:
        """Returns command line string to run on startup."""
        if getattr(sys, 'frozen', False):
            # PyInstaller binary executable
            exe_path = sys.executable
            return f'"{exe_path}" --minimized'
        else:
            # Running as script via python/pythonw
            py_exe = sys.executable
            if py_exe.endswith("python.exe"):
                pyw = os.path.join(os.path.dirname(py_exe), "pythonw.exe")
                if os.path.exists(pyw):
                    py_exe = pyw
            script_path = os.path.abspath(sys.argv[0])
            return f'"{py_exe}" "{script_path}" --minimized'

    @classmethod
    def is_autostart_enabled(cls) -> bool:
        try:
            key = winreg.OpenKey(
                winreg.HKEY_CURRENT_USER,
                r"Software\Microsoft\Windows\CurrentVersion\Run",
                0,
                winreg.KEY_READ
            )
            val, _ = winreg.QueryValueEx(key, APP_NAME)
            winreg.CloseKey(key)
            return bool(val)
        except Exception:
            return False

    @classmethod
    def set_autostart(cls, enable: bool) -> bool:
        try:
            key = winreg.OpenKey(
                winreg.HKEY_CURRENT_USER,
                r"Software\Microsoft\Windows\CurrentVersion\Run",
                0,
                winreg.KEY_SET_VALUE
            )
            if enable:
                cmd = cls.get_executable_command()
                winreg.SetValueEx(key, APP_NAME, 0, winreg.REG_SZ, cmd)
                print(f"[AutoStartManager] Enabled registry startup: {cmd}")
            else:
                try:
                    winreg.DeleteValue(key, APP_NAME)
                    print("[AutoStartManager] Disabled registry startup")
                except FileNotFoundError:
                    pass
            winreg.CloseKey(key)
            return True
        except Exception as e:
            print(f"[AutoStartManager] Registry error: {e}")
            return False
