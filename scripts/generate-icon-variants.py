"""Generate PNG (32x32, 128x128) and multi-size ICO variants for Gemini Desktop.

Usage:
    python scripts/generate-icon-variants.py

Reads square icon sources from `icone/` (excludes horizontal wordmark `gemini-text.svg`)
and outputs:
  - src-tauri/icons/variants/<id>-32.png
  - src-tauri/icons/variants/<id>-128.png
  - src-tauri/icons/variants/<id>.ico
  - ui/icons/<id>.png
"""

import os
from PIL import Image, ImageDraw

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC_DIR = os.path.join(ROOT, "icone")
TAURI_OUT = os.path.join(ROOT, "src-tauri", "icons", "variants")
UI_OUT = os.path.join(ROOT, "ui", "icons")

ICO_SIZES = [(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)]


def save_variant(img: Image.Image, vid: str) -> None:
    img.save(os.path.join(TAURI_OUT, f"{vid}.ico"), format="ICO", sizes=ICO_SIZES)
    img.resize((32, 32), Image.Resampling.LANCZOS).save(
        os.path.join(TAURI_OUT, f"{vid}-32.png"), format="PNG"
    )
    img128 = img.resize((128, 128), Image.Resampling.LANCZOS)
    img128.save(os.path.join(TAURI_OUT, f"{vid}-128.png"), format="PNG")
    img128.save(os.path.join(UI_OUT, f"{vid}.png"), format="PNG")
    print(f"Generated variant '{vid}' ({img.size[0]}x{img.size[1]})")


def main() -> None:
    os.makedirs(TAURI_OUT, exist_ok=True)
    os.makedirs(UI_OUT, exist_ok=True)

    base = Image.open(os.path.join(SRC_DIR, "gemini-1024.png")).convert("RGBA")
    alpha = base.split()[3]

    # 1. Official colored star (transparent background)
    save_variant(base, "color")

    # 2. Monochrome light (for dark themes / dark taskbar)
    white = Image.new("RGBA", base.size, (248, 249, 250, 255))
    white.putalpha(alpha)
    save_variant(white, "mono_light")

    # 3. Monochrome dark (for light themes / light taskbar)
    dark = Image.new("RGBA", base.size, (28, 30, 34, 255))
    dark.putalpha(alpha)
    save_variant(dark, "mono_dark")

    # 4. White rounded tile from gemini.webp
    webp_path = os.path.join(SRC_DIR, "gemini.webp")
    if os.path.exists(webp_path):
        webp = Image.open(webp_path).convert("RGBA")
        w, h = webp.size
        mask = Image.new("L", (w, h), 0)
        draw = ImageDraw.Draw(mask)
        radius = int(min(w, h) * 0.22)
        draw.rounded_rectangle((0, 0, w - 1, h - 1), radius=radius, fill=255)
        webp.putalpha(mask)
        save_variant(webp, "tile_white")


if __name__ == "__main__":
    main()
