"""Build WarrantyFetch icon assets from assets/source/warrantyfetch_icon.png.

Outputs (in assets/):
  logo_256.rgba  - full-bleed 256x256 RGBA, embedded for the in-app logo and window icon
  icon.png       - 1024x1024 macOS app icon (Apple grid: 824px body, 100px margin)
  icon.ico       - Windows icon, 16-256 px
Run: python3 tools/make_icon.py
"""
import os
from PIL import Image

here = os.path.dirname(os.path.abspath(__file__))
assets = os.path.join(here, "..", "assets")
src = Image.open(os.path.join(assets, "source", "warrantyfetch_icon.png")).convert("RGBA")

# Crop to the opaque rounded square, dropping the soft drop-shadow fringe.
alpha = src.getchannel("A")
body = alpha.point(lambda v: 255 if v > 200 else 0).getbbox()
img = src.crop(body)
side = max(img.size)
square = Image.new("RGBA", (side, side), (0, 0, 0, 0))
square.paste(img, ((side - img.size[0]) // 2, (side - img.size[1]) // 2))
r, g, b, a = square.split()
a = a.point(lambda v: 0 if v < 40 else min(255, int((v - 40) * 255 / 160)))
square = Image.merge("RGBA", (r, g, b, a))

full = square.resize((256, 256), Image.LANCZOS)
open(os.path.join(assets, "logo_256.rgba"), "wb").write(full.tobytes())
full.save(os.path.join(assets, "logo.png"))

mac = Image.new("RGBA", (1024, 1024), (0, 0, 0, 0))
mac.paste(square.resize((824, 824), Image.LANCZOS), (100, 100))
mac.save(os.path.join(assets, "icon.png"))

square.resize((256, 256), Image.LANCZOS).save(
    os.path.join(assets, "icon.ico"), sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)]
)
print("ok", body, side)
