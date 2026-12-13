"""Build the original geometric Eeveelution Boot theme without external assets."""

from itertools import groupby
from pathlib import Path
from struct import pack


def sprite(width, height, colors, shape):
    pixels = (shape(x, y) for y in range(height) for x in range(width))
    runs = bytearray()
    for index, group in groupby(pixels):
        count = sum(1 for _ in group)
        while count:
            chunk = min(count, 255)
            runs.extend((chunk, index))
            count -= chunk
    return width, height, (0, *colors), runs


def drone(x, y, powered):
    dx, dy = x - 20, y - 23
    if powered and abs(dx) >= 10 and abs(dx) + abs(y - 24) <= 22:
        return 2 if y < 24 else 1
    if 36 <= y <= 43 and (11 <= x <= 15 or 25 <= x <= 29):
        return 3 if y < 40 else 1
    if 8 <= y <= 14 and 20 <= x <= 21:
        return 4
    if 5 <= y <= 8 and 18 <= x <= 23:
        return 5
    if abs(dx) <= 14 and abs(dy) <= 13 and abs(dx) + abs(dy) <= 22:
        if abs(dx) <= 10 and 19 <= y <= 27:
            return 5 if x in (15, 24) and 21 <= y <= 25 else 1
        return 3 if y < 24 else 2
    return 0


def crystal(x, y):
    if abs(2*x - 19) + abs(2*y - 19) > 20:
        return 0
    if abs(x - 9) <= 1 and 4 <= y <= 14:
        return 3
    return 2 if x + y < 19 else 1


def main():
    sprites = [
        sprite(41, 44, colors, lambda x, y: drone(x, y, powered))
        for colors, powered in [
            ((0x22283E, 0x775238, 0xD88B53, 0xF6CF80, 0xFFF0C4), False),
            ((0x241839, 0x69452C, 0xEFA937, 0xFFD260, 0xFFF2C0), True),
            ((0x18213D, 0x285887, 0x4CB2DE, 0x82DDFF, 0xE3FFFF), True),
        ]
    ]
    sprites.extend(sprite(20, 20, colors, crystal) for colors in [
        (0xB07119, 0xFACC15, 0xFFF1A4), (0x22668E, 0x38BDF8, 0xDDF7FF)
    ])
    header = bytearray(pack("<4sHHI", b"EEVP", 1, len(sprites), 0))
    payload = bytearray()
    first_offset = len(header) + 16 * len(sprites)
    for width, height, colors, runs in sprites:
        header.extend(pack("<HHHHII", width, height, len(colors), 0,
                           first_offset + len(payload), len(runs)))
        for color in colors:
            payload.extend(pack("<I", color))
        payload.extend(runs)
    output = Path(__file__).resolve().parents[1] / "build" / "ember_pack.bin"
    output.write_bytes(header + payload)


if __name__ == "__main__":
    main()
