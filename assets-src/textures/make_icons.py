#!/usr/bin/env python3
"""Writes every icon of the interface from `icon_art.py`.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). Uses only the Python standard
library. Item icons go to `assets/ui/icons/items/<name>.png`, status, warning, button and equipment
icons to `assets/ui/icons/<name>.png`, those of keys and buttons to
`assets/ui/icons/controls/<name>.png`, the larger pictures of the screens to `assets/ui/pictures/<name>.png`,
each at twice the size it has on screen (game-mechanics/INTERFACE.md, Interface: icons: 32 and 16
units), so that it stays sharp when the interface is drawn larger. Run it from anywhere:

    python3 assets-src/textures/make_icons.py
"""

from pathlib import Path

from icon_art import CONTROLS, EQUIPMENT, ITEMS, PICTURES_OF_SCREENS, ROW_BUTTONS, STATUS, Icon, Pixels
from make_block_textures import png_file

ICONS = Path(__file__).resolve().parents[2] / "assets/ui/icons"


def channels(colour: str) -> list[float]:
    return [int(colour.lstrip("#").ljust(8, "F")[i : i + 2], 16) / 255 for i in (0, 2, 4, 6)]


def painted(icon: Icon, box: int, size: int, height: int | None = None) -> bytes:
    """The RGBA pixels of `icon`, drawn in a box `box` units wide, `size` pixels wide and `height`
    pixels high, by default as high as wide. An edge that runs through a pixel covers it in part."""
    unit = box / size
    data = bytearray()
    for row in range(size if height is None else height):
        for column in range(size):
            x, y = (column + 0.5) * unit, (row + 0.5) * unit
            red = green = blue = alpha = 0.0
            for part in icon:
                cover = min(max(0.5 - part.distance(x, y) / unit, 0), 1)
                if cover == 0:
                    continue
                fill = part.colour(x, y) if isinstance(part, Pixels) else part.fill
                r, g, b, a = channels(fill)
                over = a * cover
                left = alpha * (1 - over)
                alpha = over + left
                if alpha:
                    red = (r * over + red * left) / alpha
                    green = (g * over + green * left) / alpha
                    blue = (b * over + blue * left) / alpha
            data += bytes(round(c * 255) for c in (red, green, blue, alpha))
    return bytes(data)


def main() -> None:
    groups = [
        ("items/", ITEMS, 32, 64),
        ("", STATUS, 16, 32),
        ("", ROW_BUTTONS, 16, 32),
        ("", EQUIPMENT, 32, 64),
        ("controls", CONTROLS, 18, 36),
    ]
    count = 0
    for folder, icons, box, size in groups:
        (ICONS / folder).mkdir(parents=True, exist_ok=True)
        for name, icon in icons.items():
            file = png_file(painted(icon, box, size), size)
            (ICONS / folder / f"{name}.png").write_bytes(file)
            count += 1
    pictures = ICONS.parent / "pictures"
    pictures.mkdir(parents=True, exist_ok=True)
    for name, (icon, width, height) in PICTURES_OF_SCREENS.items():
        pixels = painted(icon, width, 2 * width, 2 * height)
        (pictures / f"{name}.png").write_bytes(png_file(pixels, 2 * width, 2 * height))
        count += 1
    print(f"wrote {count} icons and pictures to {ICONS.parent}")


if __name__ == "__main__":
    main()
