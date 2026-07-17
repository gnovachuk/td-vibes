#!/usr/bin/env python3
"""One-off conversion of AI-generated black-on-white silhouette icons into
tintable alpha masks (matching the `CircleTexture` pattern in
`src/textures.rs`): pure white RGB, with alpha equal to the silhouette's
darkness. `Sprite.color` then multiplies white by an arbitrary palette
color and lands exactly on that hex, with the AA'd silhouette edges intact
and zero baked-in shading. Re-run after regenerating a mask_*_raw.png.
"""

import sys
from pathlib import Path

from PIL import Image

SCRIPTS_DIR = Path(__file__).resolve().parent
RAW_DIR = SCRIPTS_DIR / "decoration_sources"
OUT_DIR = SCRIPTS_DIR.parent / "assets" / "decorations"
OUTPUT_SIZE = 160  # Downscale generated 1024px icons; sprites render at ~10-30px.

SOURCES = {
    "mask_tree_raw.png": "tree.png",
    "mask_rock_raw.png": "rock.png",
    "mask_grass_raw.png": "grass.png",
}


def to_mask(src: Path, dst: Path) -> None:
    img = Image.open(src).convert("L")
    # Darkness becomes alpha; white background -> alpha 0.
    alpha = img.point(lambda p: 255 - p)
    bbox = alpha.getbbox()
    if bbox is None:
        raise SystemExit(f"{src}: no silhouette found (image is blank)")
    alpha = alpha.crop(bbox)
    white = Image.new("L", alpha.size, 255)
    out = Image.merge("LA", (white, alpha)).convert("RGBA")
    out.thumbnail((OUTPUT_SIZE, OUTPUT_SIZE), Image.LANCZOS)
    out.save(dst)
    print(f"{src.name} -> {dst.relative_to(SCRIPTS_DIR.parent)} ({out.size[0]}x{out.size[1]})")


def main() -> None:
    OUT_DIR.mkdir(exist_ok=True)
    missing = [name for name in SOURCES if not (RAW_DIR / name).exists()]
    if missing:
        sys.exit(f"missing source images in {RAW_DIR}: {missing}")
    for src_name, dst_name in SOURCES.items():
        to_mask(RAW_DIR / src_name, OUT_DIR / dst_name)


if __name__ == "__main__":
    main()
