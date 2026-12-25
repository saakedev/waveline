"""Bends a packed person the way the scene does, to check the joints by eye, and packs the result again:

  blender --background --factory-startup --python models/bend.py -- public/models/people.bin out.bin "arm.L:0,0,-120 fore.L:0,0,-40 head:0,40,0" 4

Every bone turns about its own place by so many degrees about x (right), then y (up), then z (towards whoever
looks), and takes along everything that hangs on it. Draw the result with look.py. The number after the pose picks
one piece of a file that holds several bodies, such as people.bin.
"""

import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pack import pack, read
from people import BONES, NAMES


# How far from a joint, in metres, a corner is still turned about it, and from where on it is not at all.
NEAR, FAR = 0.07, 0.17


def turn(degrees):
    x, y, z = np.radians(degrees)
    about_x = np.array([[1, 0, 0], [0, np.cos(x), -np.sin(x)], [0, np.sin(x), np.cos(x)]])
    about_y = np.array([[np.cos(y), 0, np.sin(y)], [0, 1, 0], [-np.sin(y), 0, np.cos(y)]])
    about_z = np.array([[np.cos(z), -np.sin(z), 0], [np.sin(z), np.cos(z), 0], [0, 0, 1]])
    return about_z @ about_y @ about_x


def bent(places, normals, more, marks, pose):
    """Where every corner goes. A bone moves a place by turning it and then shifting it."""
    turned, shifted = [], []
    for index, (name, parent) in enumerate(BONES):
        own = turn(pose.get(name, (0, 0, 0)))
        shift = marks[index] - own @ marks[index]
        if parent is not None:
            on = NAMES.index(parent)
            own, shift = turned[on] @ own, turned[on] @ shift + shifted[on]
        turned.append(own)
        shifted.append(shift)
    turned, shifted = np.array(turned), np.array(shifted)
    first, second, share = more[:, 0].astype(int), more[:, 1].astype(int), more[:, 2:3] / 255.0
    # A corner between two bones is not moved by each and then put halfway: that would squeeze every joint that bends
    # far. It is turned by a turn halfway between theirs, about the joint the two bones meet in.
    both = turned[first] * share[:, :, None] + turned[second] * (1 - share[:, :, None])
    x = both[:, :, 0] / np.linalg.norm(both[:, :, 0], axis=1, keepdims=True)
    y = both[:, :, 1] - x * (x * both[:, :, 1]).sum(axis=1, keepdims=True)
    y /= np.linalg.norm(y, axis=1, keepdims=True)
    both = np.stack([x, y, np.cross(x, y)], axis=2)
    hinge = marks[np.maximum(first, second)]
    move = lambda bone: np.einsum("nij,nj->ni", turned[bone], hinge) + shifted[bone]
    round_ = move(first) * share + move(second) * (1 - share) + np.einsum("nij,nj->ni", both, places - hinge)
    # That is right close to the joint. Far from it, it would swing flesh out that only lies near a bone, so there the
    # plain way is kept.
    plain = (np.einsum("nij,nj->ni", turned[first], places) + shifted[first]) * share + (np.einsum("nij,nj->ni", turned[second], places) + shifted[second]) * (1 - share)
    near = np.clip((FAR - np.linalg.norm(places - hinge, axis=1, keepdims=True)) / (FAR - NEAR), 0, 1)
    near = near * near * (3 - 2 * near)
    return plain + (round_ - plain) * near, np.einsum("nij,nj->ni", both, normals)


def main():
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else sys.argv[1:]
    places, normals, more, triangles, pieces, marks = read(args[0])
    pose = {}
    for word in args[2].split():
        name, degrees = word.split(":")
        pose[name] = tuple(float(number) for number in degrees.split(","))
        assert name in NAMES, f"there is no bone called {name}"
    if len(args) > 3:
        # Only one of them in one size, with their bones, and nothing else in the file. There are two bodies: whoever
        # has an even number has the first one's bones.
        first, count, whose, _ = (int(number) for number in pieces[int(args[3])])
        triangles, marks = triangles.reshape(-1)[first:first + count].reshape(-1, 3), marks[whose % 2 * len(BONES):][:len(BONES)]
        used, triangles = np.unique(triangles, return_inverse=True)
        places, normals, more, triangles, pieces = places[used], normals[used], more[used], triangles.reshape(-1, 3), []
    places, normals = bent(places, normals, more, marks, pose)
    print("BENT", pack(args[1], places, normals, more, triangles, pieces, marks))


if __name__ == "__main__":
    main()
