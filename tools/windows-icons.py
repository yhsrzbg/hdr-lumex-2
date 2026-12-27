"""Regenerate the checked-in ICO and viewport PNG. Maintainer tool only."""
from hashlib import sha256
from pathlib import Path

from PIL import Image

assets = Path(__file__).resolve().parents[1] / "assets"
source = assets / "icon.png"
if sha256(source.read_bytes()).hexdigest() != "9dca4b47dce1e654f7e78d5574df65b9ffb0d1cb66b96d09f154897b6db7756d":
    raise ValueError("Unexpected original artwork")

with Image.open(source) as icon:
    sizes = [(n, n) for n in (16, 20, 24, 32, 40, 48, 64, 96, 128, 256)]
    icon.save(assets / "icon.ico", sizes=sizes, bitmap_format="png")
    icon.resize((128, 128), Image.Resampling.LANCZOS).save(assets / "icon-128.png")
