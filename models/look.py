"""Draws a packed model without a graphics card, to check it by eye:

  blender --background --factory-startup --python models/look.py -- public/models/skull.bin out.png [views] [jaw]

views is a list such as front,three,side,below,teeth,back,top,pieces (all on one sheet, left to right). A view
can also be six numbers with a stroke between them: where the eye is (right, up, towards it), how close, and where
it looks (across and up, in parts of the model's size), such as 0.3/0.1/1/5/0/0.44 for a face on top of a body.
jaw opens the part numbered 1 about the first mark by so many degrees. A last word "person" says that the model is
one of people.py: then a view that ends in /bones is coloured by the bone every corner hangs on most.
Any Python with numpy runs it as well.
"""

import os
import struct
import sys
import zlib
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pack import read

SIDE = 640
VIEWS = {
    # Where the eye is (right, up, towards it), how close, and where it looks, in parts of the model's height.
    "front": ((0, 0.02, 1), 1.0, (0, 0)),
    "three": ((0.62, 0.12, 0.78), 1.0, (0, 0)),
    "side": ((1, 0, 0.02), 1.0, (0, 0)),
    "below": ((0.25, -0.55, 0.8), 1.0, (0, 0)),
    "back": ((-0.5, 0.2, -0.85), 1.0, (0, 0)),
    "top": ((0, 1, 0.3), 1.0, (0, 0)),
    "teeth": ((0.15, -0.1, 1), 2.6, (0, -0.24)),
    "bite": ((0.9, -0.05, 0.45), 2.6, (0, -0.24)),
    "pieces": ((0.62, 0.12, 0.78), 1.0, (0, 0)),
}


def own(view):
    """A view of one's own, as six numbers: where the eye is, how close, and where it looks. 0.3/0.1/1/5/0/0.44"""
    x, y, z, close, across, up = (float(number) for number in view.split("/"))
    return (x, y, z), close, (across, up)


def png(path, dots):
    high, wide, _ = dots.shape
    raw = b"".join(b"\0" + row.tobytes() for row in dots)
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    with open(path, "wb") as file:
        file.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">2I5B", wide, high, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw, 6)) + chunk(b"IEND", b""))


def draw(places, normals, more, triangles, view, pieces, person=False):
    eye, close, look = VIEWS[view] if view in VIEWS else own(view.removesuffix("/bones"))
    back = np.array(eye, dtype=float)
    back /= np.linalg.norm(back)
    right = np.cross((0, 1, 0), back)
    right /= np.linalg.norm(right)
    up = np.cross(back, right)
    low, high = places.min(axis=0), places.max(axis=0)
    middle, size = (low + high) / 2, (high - low).max()
    turned = (places - middle) @ np.stack([right, up, back]).T / size
    facing = normals @ np.stack([right, up, back]).T
    scale = SIDE * 0.86 * close
    a, b, c = (turned[triangles[:, k]] for k in range(3))
    area = np.abs(np.cross((b - a)[:, :2], (c - a)[:, :2])) * 0.5 * scale * scale
    each = np.minimum(np.ceil(area * 2.5).astype(int) + 3, 4000)
    which = np.repeat(np.arange(len(triangles)), each)
    rng = np.random.default_rng(7)
    u, v = rng.random(len(which)), rng.random(len(which))
    over = u + v > 1
    u[over], v[over] = 1 - u[over], 1 - v[over]
    w = 1 - u - v
    tri = triangles[which]
    def blend(values):
        return values[tri[:, 0]] * w[:, None] + values[tri[:, 1]] * u[:, None] + values[tri[:, 2]] * v[:, None]
    at, n, extra = blend(turned), blend(facing), blend(more.astype(float))
    n /= np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-9)
    x = np.round(SIDE / 2 + (at[:, 0] - look[0]) * scale).astype(int)
    y = np.round(SIDE / 2 - (at[:, 1] - look[1]) * scale).astype(int)
    keep = (x >= 0) & (x < SIDE) & (y >= 0) & (y < SIDE)
    key = np.array([-0.45, 0.5, 0.74])
    key /= np.linalg.norm(key)
    rim = np.array([0.8, -0.2, -0.56])
    rim /= np.linalg.norm(rim)
    # A person keeps its bones in the first numbers and its part in the last.
    open_ = np.ones(len(extra)) if person else extra[:, 0] / 255.0
    light = np.clip(n @ key, 0, 1) * 0.85 + np.clip(n @ rim, 0, 1) * 0.35 + 0.1
    if view == "pieces" or (person and view.endswith("/bones")):
        piece = more[tri[:, 0], 0 if person else 2].astype(int)
        tint = np.stack([(piece * 67 % 256), (piece * 151 % 256), (piece * 29 % 256)], axis=1) / 255.0 * 0.7 + 0.3
    else:
        part = more[tri[:, 0], 3 if person else 1].astype(int)
        tint = np.array([[0.86, 0.8, 0.7], [0.8, 0.82, 0.74], [1.0, 1.0, 0.96], [1.0, 0.98, 1.0]])[np.minimum(part, 3)]
        if person:
            # Cloth, skin and hair.
            tint = np.array([[0.3, 0.34, 0.5], [0.86, 0.66, 0.55], [0.25, 0.16, 0.1]])[np.minimum(part // 16, 2)]
    # Faces seen from behind are drawn dark, so that a hole in a shell shows.
    seen = np.where(n[:, 2] > 0, 1.0, 0.25)
    tone = np.clip(tint * (light * (0.25 + 0.75 * open_) * seen)[:, None], 0, 1)
    order = np.argsort(at[keep, 2], kind="stable")
    dots = np.full((SIDE, SIDE, 3), 10, dtype=np.uint8)
    dots[y[keep][order], x[keep][order]] = np.round(tone[keep][order] ** (1 / 2.2) * 255).astype(np.uint8)
    return dots


def main():
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else sys.argv[1:]
    views = (args[2] if len(args) > 2 else "front,three,side,teeth").split(",")
    jaw = float(args[3]) if len(args) > 3 else 0.0
    places, normals, more, triangles, pieces, marks = read(args[0])
    if jaw and len(marks):
        a = np.radians(jaw)
        turn = np.array([[1, 0, 0], [0, np.cos(a), -np.sin(a)], [0, np.sin(a), np.cos(a)]])
        swings = more[:, 1] % 2 == 1
        places = places.copy()
        normals = normals.copy()
        places[swings] = (places[swings] - marks[0]) @ turn.T + marks[0]
        normals[swings] = normals[swings] @ turn.T
    print("LOOK", args[0], len(places), "corners", len(triangles), "triangles", len(pieces), "pieces", len(marks), "marks", os.path.getsize(args[0]), "bytes")
    person = len(args) > 4 and args[4] == "person"
    png(args[1], np.concatenate([draw(places, normals, more, triangles, view, pieces, person) for view in views], axis=1))


main()
