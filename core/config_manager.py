import copy
import os
import json
import winreg
from typing import Iterable, Optional
from PyQt6.QtCore import QObject, pyqtSignal

REG_SUBKEY = r"Software\RYZDimmer"

DEFAULT_CONFIG = {
    "monitors": {},             # monitor_name: dim_level (0-95)
    "master_dimmer": 0,         # 0-95
    "auto_start": False,
    "minimize_to_tray": True,
    "start_minimized": False,
    "always_on_top": True,      # Keep the dashboard above other windows
    "window_x": None,           # Last window position (None = auto-center)
    "window_y": None,
    "click_through": True,      # Always True
    "max_dim_limit": 95,
    "overlay_color": "#000000"
}


class ConfigManager(QObject):
    config_changed = pyqtSignal(dict)

    def __init__(self, old_json_path="config.json"):
        super().__init__()
        self.old_json_path = os.path.abspath(old_json_path)
        self.config = self.load_config()

    def _open_reg_key(self, access=winreg.KEY_READ):
        try:
            return winreg.OpenKey(winreg.HKEY_CURRENT_USER, REG_SUBKEY, 0, access)
        except FileNotFoundError:
            return None

    def load_config(self) -> dict:
        cfg = copy.deepcopy(DEFAULT_CONFIG)

        # Check if legacy config.json exists to perform migration to Registry
        if os.path.exists(self.old_json_path):
            try:
                with open(self.old_json_path, 'r', encoding='utf-8') as f:
                    json_data = json.load(f)
                    cfg.update(json_data)
                print(f"[ConfigManager] Migrating legacy config.json to Windows Registry (HKCU\\{REG_SUBKEY})...")
                self.config = cfg
                self.save_config()
                # Remove legacy config.json file
                os.remove(self.old_json_path)
                print("[ConfigManager] Migration complete. Legacy config.json removed.")
                return cfg
            except Exception as e:
                print(f"[ConfigManager] Migration error: {e}")

        # Read from Windows Registry HKCU\Software\RYZDimmer
        key = self._open_reg_key(winreg.KEY_READ)
        if key:
            try:
                # 1. monitors dict (JSON string)
                try:
                    mon_str, _ = winreg.QueryValueEx(key, "monitors")
                    cfg["monitors"] = json.loads(mon_str)
                except (FileNotFoundError, json.JSONDecodeError):
                    pass

                # 2. integer & boolean fields
                for int_key in ["master_dimmer", "max_dim_limit"]:
                    try:
                        val, _ = winreg.QueryValueEx(key, int_key)
                        cfg[int_key] = int(val)
                    except (FileNotFoundError, ValueError):
                        pass

                for bool_key in ["auto_start", "minimize_to_tray", "start_minimized", "always_on_top"]:
                    try:
                        val, _ = winreg.QueryValueEx(key, bool_key)
                        cfg[bool_key] = bool(val)
                    except FileNotFoundError:
                        pass

                # 3. overlay_color string
                try:
                    color_val, _ = winreg.QueryValueEx(key, "overlay_color")
                    cfg["overlay_color"] = color_val
                except FileNotFoundError:
                    pass

                # 4. last window position (stored as strings so negative
                #    coordinates on multi-monitor layouts survive)
                for pos_key in ["window_x", "window_y"]:
                    try:
                        pos_val, _ = winreg.QueryValueEx(key, pos_key)
                        cfg[pos_key] = int(pos_val)
                    except (FileNotFoundError, ValueError, TypeError):
                        pass

                winreg.CloseKey(key)
            except Exception as e:
                print(f"[ConfigManager] Registry read error: {e}")

        # Enforce click_through to always be True
        cfg["click_through"] = True
        return cfg

    def save_config(self):
        """Saves configuration settings directly into Windows Registry under HKCU\\Software\\RYZDimmer."""
        try:
            self.config["click_through"] = True
            key = winreg.CreateKey(winreg.HKEY_CURRENT_USER, REG_SUBKEY)

            # Store monitors as JSON string
            monitors_json = json.dumps(self.config.get("monitors", {}))
            winreg.SetValueEx(key, "monitors", 0, winreg.REG_SZ, monitors_json)

            # Store primitive values
            winreg.SetValueEx(key, "master_dimmer", 0, winreg.REG_DWORD, int(self.config.get("master_dimmer", 0)))
            winreg.SetValueEx(key, "auto_start", 0, winreg.REG_DWORD, 1 if self.config.get("auto_start", False) else 0)
            winreg.SetValueEx(key, "minimize_to_tray", 0, winreg.REG_DWORD, 1 if self.config.get("minimize_to_tray", True) else 0)
            winreg.SetValueEx(key, "start_minimized", 0, winreg.REG_DWORD, 1 if self.config.get("start_minimized", False) else 0)
            winreg.SetValueEx(key, "always_on_top", 0, winreg.REG_DWORD, 1 if self.config.get("always_on_top", True) else 0)
            winreg.SetValueEx(key, "click_through", 0, winreg.REG_DWORD, 1)
            winreg.SetValueEx(key, "max_dim_limit", 0, winreg.REG_DWORD, int(self.config.get("max_dim_limit", 95)))
            winreg.SetValueEx(key, "overlay_color", 0, winreg.REG_SZ, str(self.config.get("overlay_color", "#000000")))

            for pos_key in ["window_x", "window_y"]:
                pos_value = self.config.get(pos_key)
                if pos_value is None:
                    try:
                        winreg.DeleteValue(key, pos_key)
                    except FileNotFoundError:
                        pass
                else:
                    winreg.SetValueEx(key, pos_key, 0, winreg.REG_SZ, str(int(pos_value)))

            winreg.CloseKey(key)

            # Clean up config.json if it exists on disk
            if os.path.exists(self.old_json_path):
                try:
                    os.remove(self.old_json_path)
                except Exception:
                    pass

            self.config_changed.emit(self.config)
        except Exception as e:
            print(f"[ConfigManager] Error saving config to Registry: {e}")

    def get(self, key, default=None):
        if key == "click_through":
            return True
        return self.config.get(key, default if default is not None else DEFAULT_CONFIG.get(key))

    def set(self, key, value, save: bool = True):
        if key == "click_through":
            value = True
        self.config[key] = value
        if save:
            self.save_config()

    def get_monitor_dim(self, monitor_name: str, aliases: Optional[Iterable[str]] = None) -> int:
        """Return a monitor's dim level, healing lookups across renamed displays.

        Windows occasionally reports a monitor by its EDID model name on one
        boot and as ``\\\\.\\DISPLAYn`` on another. Looking up known aliases
        prevents saved dimming from being silently lost after a reboot.
        """
        monitors = self.config.get("monitors", {})
        if monitor_name in monitors:
            return monitors[monitor_name]
        for alias in aliases or ():
            if alias and alias in monitors:
                return monitors[alias]
        return 0

    def set_monitor_dim(self, monitor_name: str, dim_level: int, save=True):
        max_limit = self.get("max_dim_limit", 95)
        dim_level = max(0, min(dim_level, max_limit))
        if "monitors" not in self.config:
            self.config["monitors"] = {}
        self.config["monitors"][monitor_name] = dim_level
        if save:
            self.save_config()
