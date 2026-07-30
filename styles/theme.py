# OLED Pure Black (#000000) & Cyber Green Modern Theme for RYZ Dimmer

STYLESHEET = """
/* Global Application Settings - Pure Pitch Black */
QWidget {
    background-color: #000000;
    color: #FFFFFF;
    font-family: 'Nasalization', 'Segoe UI', 'Inter', -apple-system, sans-serif;
    font-size: 13px;
    selection-background-color: #00FF66;
    selection-color: #000000;
}

/* System Tray Context Menu with Rounded Corners */
QMenu {
    background-color: #000000;
    border: 1px solid #1C232E;
    border-radius: 12px;
    padding: 6px;
}

QMenu::item {
    background-color: transparent;
    color: #FFFFFF;
    border-radius: 6px;
    padding: 6px 14px;
    font-weight: 600;
    font-size: 12px;
}

QMenu::item:selected {
    background-color: #00FF66;
    color: #000000;
    font-weight: 800;
}

QMenu::item:disabled {
    color: #00FF66;
    font-weight: 800;
    background: transparent;
}

QMenu::separator {
    height: 1px;
    background-color: #1A202A;
    margin: 4px 6px;
}

/* Custom Cyber Green Floating Tooltip Badge */
QToolTip {
    background-color: #05070A;
    color: #00FF66;
    border: 1px solid #00FF66;
    border-radius: 6px;
    padding: 4px 8px;
    font-family: 'Segoe UI', sans-serif;
    font-size: 11px;
    font-weight: 700;
}

/* Outer Window Frame with Rounded Corners */
QFrame#OuterFrame {
    background-color: #000000;
    border: 1px solid #1E2530;
    border-radius: 20px;
}

/* Header Frame */
#HeaderFrame {
    background-color: #000000;
    border-bottom: 1px solid #181E26;
    border-top-left-radius: 20px;
    border-top-right-radius: 20px;
}

#AppTitle {
    color: #00FF66;
    font-size: 17px;
    font-weight: 800;
    letter-spacing: 1.5px;
    background-color: transparent;
}

/* Navigation Buttons */
QPushButton.NavButton {
    background-color: #000000;
    color: #8E95A5;
    border: 1px solid #1A202A;
    border-radius: 10px;
    padding: 8px 20px;
    font-weight: 700;
    font-size: 13px;
}

QPushButton.NavButton:hover {
    color: #00FF66;
    border-color: #00FF66;
    background-color: #080808;
}

QPushButton.NavButton:checked {
    color: #000000;
    background-color: #00FF66;
    font-weight: 800;
    border: 1px solid #00FF66;
}

/* Master Control Panel */
#MasterPanel {
    background-color: #050505;
    border: 1px solid #1E2530;
    border-radius: 16px;
    padding: 10px;
}

/* Scroll Area & Custom Green Scrollbar */
QScrollArea {
    border: none;
    background-color: transparent;
}

QScrollArea > QWidget > QWidget {
    background-color: transparent;
}

QScrollBar:horizontal {
    height: 8px;
    background: #000000;
    border-radius: 4px;
    margin: 0px;
}

QScrollBar::handle:horizontal {
    background: #00FF66;
    min-width: 30px;
    border-radius: 4px;
}

QScrollBar::handle:horizontal:hover {
    background: #00FF66;
}

QScrollBar::add-line:horizontal, QScrollBar::sub-line:horizontal {
    width: 0px;
    background: none;
}

QScrollBar:vertical {
    width: 8px;
    background: #000000;
    border-radius: 4px;
    margin: 0px;
}

QScrollBar::handle:vertical {
    background: #00FF66;
    min-height: 30px;
    border-radius: 4px;
}

QScrollBar::handle:vertical:hover {
    background: #00FF66;
}

QScrollBar::add-line:vertical, QScrollBar::sub-line:vertical {
    height: 0px;
    background: none;
}

/* Monitor Cards */
#MonitorCard {
    background-color: #050505;
    border: 1px solid #1E2530;
    border-radius: 18px;
}

#MonitorCard:hover {
    border: 1px solid #00FF66;
}

/* Badges */
#BadgePrimary {
    background-color: rgba(0, 255, 102, 0.15);
    color: #00FF66;
    border: 1px solid #00FF66;
    border-radius: 6px;
    padding: 3px 8px;
    font-size: 10px;
    font-weight: 800;
    letter-spacing: 0.5px;
}

#BadgeSecondary {
    background-color: rgba(142, 149, 165, 0.1);
    color: #8E95A5;
    border: 1px solid #232A36;
    border-radius: 6px;
    padding: 3px 8px;
    font-size: 10px;
    font-weight: 600;
}

#DimmerValueBadge {
    color: #00FF66;
    font-size: 26px;
    font-weight: 800;
    background-color: transparent;
}

/* Preset Pill Buttons */
QPushButton.PresetButton {
    background-color: #0A0D12;
    color: #FFFFFF;
    border: 1px solid #1C232E;
    border-radius: 10px;
    padding: 6px 12px;
    font-size: 12px;
    font-weight: 700;
    min-height: 20px;
}

QPushButton.PresetButton:hover {
    background-color: #121822;
    color: #00FF66;
    border-color: #00FF66;
}

QPushButton.PresetButton[active="true"] {
    background-color: #00FF66;
    color: #000000;
    border: 1px solid #00FF66;
    font-weight: 800;
}

/* Card Main Toggle Button */
QPushButton#ToggleDimmerBtn {
    background-color: #0A0D12;
    color: #FFFFFF;
    border: 1px solid #1C232E;
    border-radius: 12px;
    padding: 8px 16px;
    font-size: 12px;
    font-weight: 700;
    min-height: 24px;
}

QPushButton#ToggleDimmerBtn:hover {
    border-color: #00FF66;
    color: #00FF66;
    background-color: #121822;
}

QPushButton#ToggleDimmerBtn[active="true"] {
    background-color: #00FF66;
    color: #000000;
    border: 1px solid #00FF66;
    font-weight: 800;
}

/* Generic Action Buttons */
QPushButton {
    background-color: #07090C;
    color: #FFFFFF;
    border: 1px solid #1C232E;
    border-radius: 10px;
    padding: 8px 16px;
    font-weight: 600;
}

QPushButton:hover {
    background-color: #101620;
    border-color: #00FF66;
    color: #00FF66;
}

QPushButton:pressed {
    background-color: #00FF66;
    color: #000000;
}
/* Settings Card Sections */
#SettingsSection {
    background-color: #050505;
    border: 1px solid #1E2530;
    border-radius: 18px;
    padding: 20px;
}

/* Form Inputs & Checkboxes */
QCheckBox {
    spacing: 12px;
    color: #FFFFFF;
    font-weight: 600;
    font-size: 13px;
    background-color: transparent;
}

QCheckBox::indicator {
    width: 20px;
    height: 20px;
    border-radius: 6px;
    border: 1px solid #28313F;
    background-color: #000000;
}

QCheckBox::indicator:hover {
    border-color: #00FF66;
}

QCheckBox::indicator:checked {
    background-color: #00FF66;
    border-color: #00FF66;
}
"""
