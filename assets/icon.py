import os
import math
from PIL import Image, ImageDraw

def generate_icons(output_dir=None):
    if output_dir is None:
        output_dir = os.path.dirname(os.path.abspath(__file__))
    os.makedirs(output_dir, exist_ok=True)

    icon_png_path = os.path.join(output_dir, "icon.png")
    icon_ico_path = os.path.join(output_dir, "icon.ico")

    # The assets are already bundled by PyInstaller - don't spend startup time
    # regenerating them on every launch.
    if os.path.exists(icon_png_path) and os.path.exists(icon_ico_path):
        return icon_png_path, icon_ico_path

    # Generate 256x256 high-res app icon
    size = 256
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)
    
    margin = 16
    radius = 48
    
    # Background rounded rect (OLED dark black background)
    draw.rounded_rectangle(
        [margin, margin, size - margin, size - margin],
        radius=radius,
        fill=(10, 15, 12, 255),
        outline=(0, 255, 102, 255),
        width=6
    )
    
    # Sun / Dimmer Ring Motif
    center = size // 2
    r_outer = 64
    
    # Draw arc / sun ring
    draw.ellipse(
        [center - r_outer, center - r_outer, center + r_outer, center + r_outer],
        outline=(0, 255, 102, 255),
        width=10
    )
    
    # Half filled inner circle for dimmer representation
    draw.pieslice(
        [center - r_outer + 8, center - r_outer + 8, center + r_outer - 8, center + r_outer - 8],
        start=90,
        end=270,
        fill=(0, 255, 102, 200)
    )
    
    # Rays around dimmer ring
    num_rays = 8
    for i in range(num_rays):
        angle = i * (2 * math.pi / num_rays)
        x1 = center + int((r_outer + 14) * math.cos(angle))
        y1 = center + int((r_outer + 14) * math.sin(angle))
        x2 = center + int((r_outer + 24) * math.cos(angle))
        y2 = center + int((r_outer + 24) * math.sin(angle))
        draw.line([x1, y1, x2, y2], fill=(0, 255, 102, 255), width=6)
        
    img.save(icon_png_path, "PNG")
    img.save(icon_ico_path, format="ICO", sizes=[(256, 256), (128, 128), (64, 64), (32, 32), (16, 16)])
    print(f"Generated icons at {icon_png_path} and {icon_ico_path}")
    return icon_png_path, icon_ico_path

if __name__ == "__main__":
    generate_icons()
