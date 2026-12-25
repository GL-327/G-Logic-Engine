"""Before and after, side by side.

    python tools/compare.py <before dir> <after dir> <out dir> [name part]

For every picture both folders have: <name>.png with the two at true size, <name>_x4.png with the middle third
of each (where a close-up's wound is) at four times, every pixel a square of sixteen, and a line saying how many
pixels differ and by how much. Two runs of one build should say 0 everywhere.
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

GAP = 8


def beside(left, right):
    sheet = Image.new("RGB", (left.width + GAP + right.width, left.height), (255, 0, 255))
    sheet.paste(left, (0, 0))
    sheet.paste(right, (left.width + GAP, 0))
    draw = ImageDraw.Draw(sheet)
    for x, word in ((6, "before"), (left.width + GAP + 6, "after")):
        draw.rectangle((x - 2, 4, x + 44, 18), fill=(0, 0, 0))
        draw.text((x, 5), word, fill=(255, 255, 255))
    return sheet


def middle_x4(picture):
    w, h = picture.size
    box = (w // 3, h // 3, w - w // 3, h - h // 3)
    part = picture.crop(box)
    return part.resize((part.width * 4, part.height * 4), Image.NEAREST)


def main():
    if len(sys.argv) < 4:
        sys.exit(__doc__)
    before, after, out = (Path(p) for p in sys.argv[1:4])
    only = sys.argv[4] if len(sys.argv) > 4 else ""
    out.mkdir(parents=True, exist_ok=True)
    names = sorted(p.name for p in before.glob("*.bmp") if only in p.name and (after / p.name).exists())
    same = 0
    for name in names:
        a = Image.open(before / name).convert("RGB")
        b = Image.open(after / name).convert("RGB")
        stem = Path(name).stem
        beside(a, b).save(out / f"{stem}.png")
        beside(middle_x4(a), middle_x4(b)).save(out / f"{stem}_x4.png")
        if a.size != b.size:
            print(f"{stem}: sizes differ, {a.size} and {b.size}")
            continue
        apart = np.abs(np.asarray(a, dtype=np.int16) - np.asarray(b, dtype=np.int16)).max(axis=2)
        differ = int((apart > 0).sum())
        same += differ == 0
        print(f"{stem}: {differ} pixels differ" + (f" ({100 * differ / apart.size:.2f}%), by up to {int(apart.max())} of 255" if differ else ""))
    print(f"{same} of {len(names)} the same")


if __name__ == "__main__":
    main()
