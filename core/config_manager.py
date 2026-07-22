import os
import json
from PyQt6.QtCore import QObject, pyqtSignal

DEFAULT_CONFIG = {
    "monitors": {},             # monitor_name or id: dim_level (0-90)
    "master_dimmer": 0,         # 0-90
    "auto_start": False,
    "minimize_to_tray": True,
    "start_minimized": False,
    "click_through": True,
    "max_dim_limit": 90,
    "overlay_color": "#000000"
}

class ConfigManager(QObject):
    config_changed = pyqtSignal(dict)
    
    def __init__(self, config_file="config.json"):
        super().__init__()
        self.config_file = os.path.abspath(config_file)
        self.config = self.load_config()
        
    def load_config(self) -> dict:
        cfg = DEFAULT_CONFIG.copy()
        if os.path.exists(self.config_file):
            try:
                with open(self.config_file, 'r', encoding='utf-8') as f:
                    data = json.load(f)
                    cfg.update(data)
            except Exception as e:
                print(f"[ConfigManager] Error loading config: {e}")
        return cfg

    def save_config(self):
        try:
            with open(self.config_file, 'w', encoding='utf-8') as f:
                json.dump(self.config, f, indent=4)
            self.config_changed.emit(self.config)
        except Exception as e:
            print(f"[ConfigManager] Error saving config: {e}")

    def get(self, key, default=None):
        return self.config.get(key, default if default is not None else DEFAULT_CONFIG.get(key))

    def set(self, key, value, save=True):
        self.config[key] = value
        if save:
            self.save_config()

    def get_monitor_dim(self, monitor_name: str) -> int:
        monitors = self.config.get("monitors", {})
        return monitors.get(monitor_name, 0)

    def set_monitor_dim(self, monitor_name: str, dim_level: int, save=True):
        max_limit = self.get("max_dim_limit", 90)
        dim_level = max(0, min(dim_level, max_limit))
        if "monitors" not in self.config:
            self.config["monitors"] = {}
        self.config["monitors"][monitor_name] = dim_level
        if save:
            self.save_config()
