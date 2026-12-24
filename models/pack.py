"""Writes a model the way Waveline reads it (stage/src/model.rs). Every model script ends by calling pack().

A model is triangles. Every corner has a place, the way its surface faces, and four numbers from 0 to 255 that its
scene uses as it likes; by habit they are: how open the place is (0 deep in a hole, 255 out in the open), which part
it belongs to, which piece it breaks into, and one more. Pieces have a middle and a size, so that a scene can turn
each about itself. Marks are places a scene needs to know, such as a hinge.

x goes right, y up, and z towards whoever looks. A face looks along +z.

The file, all little-endian:
  "WLM1", then four whole numbers of 32 bits: corners, numbers in the list of triangles, pieces, marks
  the lowest and the highest place, three decimals of 32 bits each
  for every corner: its place as three numbers from 0 to 65535 between the lowest and the highest,
    its facing as two numbers from -127 to 127 (folded onto a square), and its four numbers
  the triangles, as numbers of 16 bits if there are at most 65536 corners, else of 32
  for every piece: its middle and its size, four decimals
  for every mark: its place, three decimals
"""

import struct
import numpy as np


def fold(normals):
    """A direction as two numbers: the eight sides of a diamond laid flat."""
    n = normals / np.maximum(np.abs(normals).sum(axis=1, keepdims=True), 1e-9)
    flat = n[:, :2].copy()
    under = n[:, 2] < 0
    sign = np.where(flat >= 0, 1.0, -1.0)
    flat[under] = ((1 - np.abs(flat[:, ::-1])) * sign)[under]
    return np.clip(np.round(flat * 127), -127, 127).astype(np.int8)


def pack(path, places, normals, more, triangles, pieces=(), marks=()):
    places = np.asarray(places, dtype=np.float64).reshape(-1, 3)
    normals = np.asarray(normals, dtype=np.float64).reshape(-1, 3)
    more = np.asarray(more, dtype=np.uint8).reshape(-1, 4)
    triangles = np.asarray(triangles, dtype=np.int64).reshape(-1)
    pieces = np.asarray(pieces, dtype="<f4").reshape(-1, 4)
    marks = np.asarray(marks, dtype="<f4").reshape(-1, 3)
    assert len(places) == len(normals) == len(more), "every corner needs a place, a facing and four numbers"
    assert triangles.max() < len(places)
    low, high = places.min(axis=0), places.max(axis=0)
    corners = np.zeros(len(places), dtype=[("place", "<u2", 3), ("facing", "i1", 2), ("more", "u1", 4)])
    corners["place"] = np.round((places - low) / np.maximum(high - low, 1e-9) * 65535)
    corners["facing"] = fold(normals)
    corners["more"] = more
    with open(path, "wb") as file:
        file.write(b"WLM1")
        file.write(struct.pack("<4I", len(places), len(triangles), len(pieces), len(marks)))
        file.write(low.astype("<f4").tobytes() + high.astype("<f4").tobytes())
        file.write(corners.tobytes())
        file.write(triangles.astype("<u2" if len(places) <= 65536 else "<u4").tobytes())
        file.write(pieces.tobytes())
        file.write(marks.tobytes())
    return len(places), len(triangles) // 3


def read(path):
    """The same file back, as pack() took it. Places come back as exact as the file keeps them."""
    data = open(path, "rb").read()
    assert data[:4] == b"WLM1", "not a model"
    count, listed, pieces, marks = struct.unpack_from("<4I", data, 4)
    low, high = np.frombuffer(data, "<f4", 3, 20), np.frombuffer(data, "<f4", 3, 32)
    at = 44
    corners = np.frombuffer(data, [("place", "<u2", 3), ("facing", "i1", 2), ("more", "u1", 4)], count, at)
    at += count * 12
    kind = "<u2" if count <= 65536 else "<u4"
    triangles = np.frombuffer(data, kind, listed, at).astype(np.int64).reshape(-1, 3)
    at += listed * np.dtype(kind).itemsize
    piece = np.frombuffer(data, "<f4", pieces * 4, at).reshape(-1, 4)
    at += pieces * 16
    mark = np.frombuffer(data, "<f4", marks * 3, at).reshape(-1, 3)
    places = corners["place"] / 65535.0 * (high - low) + low
    flat = corners["facing"] / 127.0
    z = 1 - np.abs(flat).sum(axis=1)
    under = z < 0
    sign = np.where(flat >= 0, 1.0, -1.0)
    flat = np.where(under[:, None], (1 - np.abs(flat[:, ::-1])) * sign, flat)
    normals = np.concatenate([flat, z[:, None]], axis=1)
    normals /= np.maximum(np.linalg.norm(normals, axis=1, keepdims=True), 1e-9)
    return places, normals, corners["more"], triangles, piece, mark
