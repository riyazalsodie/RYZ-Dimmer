# OLED Black & Cyber Green Theme for RYZ Dimmer

OLED_BLACK = "#050505"
CARD_BLACK = "#101214"
CARD_HOVER = "#181B1F"
BORDER_DARK = "#22262E"
CYBER_GREEN = "#00FF66"
CYBER_GREEN_HOVER = "#33FF85"
CYBER_GREEN_DARK = "#00B347"
TEXT_PRIMARY = "#FFFFFF"
TEXT_MUTED = "#8E95A5"
TEXT_GREEN = "#80FFB5"
RED_ALERT = "#FF453A"

STYLESHEET = """
/* Global Application Styles */
QWidget {
    background-color: #050505;
    color: #FFFFFF;
    font-family: 'Segoe UI', 'Inter', -apple-system, sans-serif;
    font-size: 13px;
}

/* Scroll Area & Container */
QScrollArea {
    border: none;
    background-color: transparent;
}

QScrollArea > QWidget > QWidget {
    background-color: transparent;
}

/* Custom Scrollbars */
QScrollBar:horizontal {
    height: 10px;
    background: #0C0E10;
    border-radius: 5px;
    margin: 0px;
}

QScrollBar::handle:horizontal {
    background: #00FF66;
    min-width: 30px;
    border-radius: 5px;
}

QScrollBar::handle:horizontal:hover {
    background: #33FF85;
}

QScrollBar::add-line:horizontal, QScrollBar::sub-line:horizontal {
    width: 0px;
    background: none;
}

QScrollBar:vertical {
    width: 10px;
    background: #0C0E10;
    border-radius: 5px;
    margin: 0px;
}

QScrollBar::handle:vertical {
    background: #00FF66;
    min-height: 30px;
    border-radius: 5px;
}

QScrollBar::handle:vertical:hover {
    background: #33FF85;
}

QScrollBar::add-line:vertical, QScrollBar::sub-line:vertical {
    height: 0px;
    background: none;
}

/* Frameless Header & Nav Buttons */
#HeaderFrame {
    background-color: #0C0E10;
    border-bottom: 1px solid #1F232B;
    border-top-left-radius: 16px;
    border-top-right-radius: 16px;
}

#AppTitle {
    color: #00FF66;
    font-size: 16px;
    font-weight: bold;
    letter-spacing: 1px;
}

.NavButton {
    background-color: transparent;
    color: #8E95A5;
    border: 1px solid transparent;
    border-radius: 8px;
    padding: 6px 16px;
    font-weight: 600;
}

.NavButton:hover {
    color: #FFFFFF;
    background-color: #16191E;
}

.NavButton:checked {
    color: #050505;
    background-color: #00FF66;
    font-weight: bold;
    border: 1px solid #00FF66;
}

/* Action Buttons */
QPushButton {
    background-color: #14171C;
    color: #FFFFFF;
    border: 1px solid #242933;
    border-radius: 10px;
    padding: 8px 16px;
    font-weight: 600;
}

QPushButton:hover {
    background-color: #1E232B;
    border-color: #00FF66;
    color: #00FF66;
}

QPushButton:pressed {
    background-color: #00FF66;
    color: #050505;
}

QPushButton#PrimaryButton {
    background-color: #00FF66;
    color: #050505;
    border: 1px solid #00FF66;
    font-weight: bold;
}

QPushButton#PrimaryButton:hover {
    background-color: #33FF85;
    border-color: #33FF85;
}

/* Preset Pill Buttons */
.PresetButton {
    background-color: #12151A;
    color: #8E95A5;
    border: 1px solid #20252E;
    border-radius: 6px;
    padding: 4px 8px;
    font-size: 11px;
    font-weight: bold;
}

.PresetButton:hover {
    background-color: #00FF66;
    color: #050505;
    border-color: #00FF66;
}

/* Sliders */
QSlider::groove:horizontal {
    border: 1px solid #20242C;
    height: 8px;
    background: #0E1013;
    margin: 0px;
    border-radius: 4px;
}

QSlider::sub-page:horizontal {
    background: qlineargradient(x1:0, y1:0, x2:1, y2:0, stop:0 #00B347, stop:1 #00FF66);
    border-radius: 4px;
}

QSlider::handle:horizontal {
    background: #FFFFFF;
    border: 2px solid #00FF66;
    width: 20px;
    height: 20px;
    margin: -6px 0;
    border-radius: 10px;
}

QSlider::handle:horizontal:hover {
    background: #00FF66;
    border: 2px solid #FFFFFF;
}

/* Cards */
#MonitorCard {
    background-color: #101215;
    border: 1px solid #1E222A;
    border-radius: 16px;
}

#MonitorCard:hover {
    border: 1px solid #00FF66;
    background-color: #13161A;
}

/* Badges & Labels */
#BadgePrimary {
    background-color: rgba(0, 255, 102, 0.15);
    color: #00FF66;
    border: 1px solid #00FF66;
    border-radius: 6px;
    padding: 2px 8px;
    font-size: 10px;
    font-weight: bold;
}

#BadgeSecondary {
    background-color: rgba(142, 149, 165, 0.1);
    color: #8E95A5;
    border: 1px solid #2A2F3A;
    border-radius: 6px;
    padding: 2px 8px;
    font-size: 10px;
}

#DimmerValueBadge {
    color: #00FF66;
    font-size: 22px;
    font-weight: bold;
}

/* Group Boxes / Settings Section */
#SettingsSection {
    background-color: #101215;
    border: 1px solid #1E222A;
    border-radius: 16px;
    padding: 16px;
}

/* Checkboxes & Radio Buttons */
QCheckBox {
    spacing: 10px;
    color: #FFFFFF;
    font-weight: 500;
}

QCheckBox::indicator {
    width: 18px;
    height: 18px;
    border-radius: 5px;
    border: 1px solid #2C323E;
    background-color: #0E1013;
}

QCheckBox::indicator:hover {
    border-color: #00FF66;
}

QCheckBox::indicator:checked {
    background-color: #00FF66;
    border-color: #00FF66;
    image: url(none);
}

/* Combobox */
QComboBox {
    background-color: #14171C;
    color: #FFFFFF;
    border: 1px solid #242933;
    border-radius: 8px;
    padding: 6px 12px;
}

QComboBox:hover {
    border-color: #00FF66;
}

QComboBox::drop-down {
    border: none;
    width: 24px;
}

QComboBox QAbstractItemView {
    background-color: #101215;
    border: 1px solid #00FF66;
    selection-background-color: #00FF66;
    selection-color: #050505;
}
"""
