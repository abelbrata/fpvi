"""Makes the pictures in docs/media and the menu's logo (src/logo.bgra) from the originals in images/.

    python tools/logo.py        (needs Pillow and numpy)
"""
from pathlib import Path
import numpy as np
from PIL import Image

root = Path(__file__).resolve().parent.parent
media = root / "docs/media"
logo = Image.open(root / "images/logo.png").convert("RGBA")
px = np.array(logo)
px[px[..., 3] < 10] = 0  # a haze nobody sees, but it widens the picture
logo = Image.fromarray(px).crop((66, 158, 2116, 594))


def scaled(im, w):
    """Resized with premultiplied alpha, so no dark or light edges appear."""
    return im.convert("RGBa").resize((w, round(im.height * w / im.width)), Image.LANCZOS)


menu = scaled(logo, 640)
r, g, b, a = [np.array(c) for c in menu.split()]
(root / "src/logo.bgra").write_bytes(np.dstack([b, g, r, a]).astype(np.uint8).tobytes())
print("menu logo", menu.size)
scaled(logo, 640).convert("RGBA").save(media / "logo.png", optimize=True)

drone = logo.crop((1235, 0, 2050, 436))
icon = Image.new("RGBA", (815, 815))
icon.paste(drone, (0, 190))
scaled(icon, 96).convert("RGBA").save(media / "icon.png", optimize=True)
Image.open(root / "images/banner.png").convert("RGB").resize((2000, 667), Image.LANCZOS).save(media / "fpvi-banner.webp", quality=86, method=6)
