#!/usr/bin/env python3
"""Draws packaging/times-of-lore-remake.png: our own pixel-art icon, a golden
medallion with an hourglass on a dusk-blue rounded tile. Nothing in it comes
from the original game. Needs Pillow."""
from PIL import Image

N = 32
img = Image.new("RGBA", (N, N), (0, 0, 0, 0))
px = img.load()
OUT = (18, 14, 36, 255)


def inside(x, y, r=5):
    cx = min(max(x, r), N - 1 - r)
    cy = min(max(y, r), N - 1 - r)
    return (x - cx) ** 2 + (y - cy) ** 2 <= r * r


SKY = [(18, 22, 64), (30, 44, 104), (52, 72, 140), (84, 104, 170)]
for y in range(N):
    for x in range(N):
        if inside(x, y):
            i = min(y * len(SKY) // N, len(SKY) - 1)
            px[x, y] = SKY[i] + (255,)


def put(x, y, c):
    if 0 <= x < N and 0 <= y < N and inside(x, y):
        px[x, y] = c + (255,)


# Stars.
for x, y in [(4, 5), (27, 4), (6, 26), (26, 25), (24, 8)]:
    put(x, y, (230, 230, 255))

# Medallion: dark outline, gold rim, lighter face.
GOLD = [(120, 80, 16), (214, 160, 40), (250, 214, 96), (255, 240, 170)]
cx, cy, r = 15.5, 15.5, 11.0
for y in range(N):
    for x in range(N):
        d = ((x - cx) ** 2 + (y - cy) ** 2) ** 0.5
        if d <= r + 1:
            if d > r:
                put(x, y, OUT[:3])
            elif d > r - 2:
                put(x, y, GOLD[1] if x + y > 31 else GOLD[2])
            else:
                put(x, y, GOLD[2] if x + y < 30 else GOLD[1])

# Hourglass inside the medallion.
HG = (70, 44, 10)
SAND = (255, 250, 220)
rows = ["#########", ".#.....#.", "..#...#..", "...#.#...", "....#....", "...#.#...", "..#...#..", ".#.....#.", "#########"]
for j, row in enumerate(rows):
    for i, ch in enumerate(row):
        if ch == "#":
            put(11 + i, 11 + j, HG)
# sand: top triangle small, bottom pile
for (x, y) in [(15, 13), (14, 13), (16, 13), (15, 14)]:
    put(x, y, SAND)
for (x, y) in [(15, 18), (14, 18), (16, 18), (13, 18), (17, 18)]:
    put(x, y, SAND)

# The tile's outline.
for y in range(N):
    for x in range(N):
        if inside(x, y) and any(not inside(x + dx, y + dy) for dx, dy in [(-1, 0), (1, 0), (0, -1), (0, 1)]):
            px[x, y] = OUT

img.resize((256, 256), Image.NEAREST).save(__file__.rsplit("/", 1)[0] + "/times-of-lore-remake.png", optimize=True)
