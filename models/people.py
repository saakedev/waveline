"""Builds the people of Crowd from the bodies in Blender's own bundle of human base meshes (public domain, CC0):

  blender --background --disable-autoexec --factory-startup --python models/people.py -- human_base_meshes_bundle.blend public/models

The bundle is not kept in this folder. It is version 1.4.1 from
https://download.blender.org/demo/asset-bundles/human-base-meshes/human-base-meshes-bundle-v1.4.1.zip

There are two bodies, and a cast of people who each have one of them, hair (models/hair.py) and clothes
(models/wardrobe.py). Nobody has a face: a head is a smooth egg without eyes, nose, ears or mouth, because the scene
shows them as dark shapes against the light of the stage. Every one of the cast is kept in three sizes: for close
by, for the middle of the room, and for far away, where they are a bare body of a few hundred triangles with a
rough shape of their hair on it.

A person has bones. The bones are not kept as lines but as the places they turn about, in the marks of the model,
always in the order of BONES and once for each body. Every corner has four numbers: the first bone it hangs on,
the second, how much of it belongs to the first (255 is all of it), and which part it is times sixteen.

Inside this script the bodies stand as Blender has them: x to their left, y behind them, z up.
"""

import os
import sys
import time

import bpy
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pack import pack

# Every bone and the bone it hangs on. Left is the body's own left.
BONES = [
    ("hips", None), ("belly", "hips"), ("chest", "belly"), ("neck", "chest"), ("head", "neck"),
    ("collar.L", "chest"), ("arm.L", "collar.L"), ("fore.L", "arm.L"), ("hand.L", "fore.L"),
    ("collar.R", "chest"), ("arm.R", "collar.R"), ("fore.R", "arm.R"), ("hand.R", "fore.R"),
    ("thigh.L", "hips"), ("shin.L", "thigh.L"), ("foot.L", "shin.L"),
    ("thigh.R", "hips"), ("shin.R", "thigh.R"), ("foot.R", "shin.R"),
]
NAMES = [name for name, _ in BONES]

# The regions the bodies come divided into, by their number in the bundle. Both bodies share them.
CHEST, HEAD, PELVIS, BELLY = 1, 17, 18, 19
# The face: around the eyes, the ears, nose and upper lip, the inside of the mouth, and the lower lip and chin.
EYES, EARS, NOSE, INSIDE, CHIN = (2, 3), (4, 5), 7, 8, 22
FACE = (HEAD, NOSE, INSIDE, CHIN) + EYES + EARS
ARM, FORE, HAND, THIGH, SHIN, FOOT = (21, 20), (12, 11), (9, 10), (24, 23), (15, 16), (14, 13)

# Parts, as the scene tells them apart.
CLOTH, SKIN, HAIR = range(3)

# A head is an egg: where its middle lies from the place the head nods about, and how wide, deep and high it is.
YOLK, EGG = np.array([0.0, -0.018, 0.03]), np.array([0.079, 0.106, 0.123])


def body(who):
    """One body of the bundle at its coarsest, as places, the corners of its faces, and the region of every face."""
    thing = bpy.data.objects[who]
    for change in thing.modifiers:
        if change.type == "MULTIRES":
            change.levels = 0
    mesh = thing.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
    places = np.array([corner.co[:] for corner in mesh.vertices])
    faces = [list(face.vertices) for face in mesh.polygons]
    region = np.array([value.value for value in mesh.attributes[".sculpt_face_set"].data])
    # The back wall of the mouth comes under the same number as the chest. It belongs to the inside of the mouth.
    inside = places[sorted({corner for face, of in zip(faces, region) if of == INSIDE for corner in face})]
    for index, face in enumerate(faces):
        if region[index] == CHEST and all(np.linalg.norm(inside - places[corner], axis=1).min() < 0.03 for corner in face):
            region[index] = INSIDE
    return places, faces, region


def seam(places, faces, region, one, other):
    """The middle of the ring where two regions meet: that is where a limb bends."""
    in_one = {corner for face, of in zip(faces, region) if of == one for corner in face}
    in_other = {corner for face, of in zip(faces, region) if of == other for corner in face}
    ring = sorted(in_one & in_other)
    assert ring, f"regions {one} and {other} do not touch"
    return places[ring].mean(axis=0)


def joints(places, faces, region):
    """Where every bone turns, found on the body itself."""
    of = lambda *sets: places[sorted({corner for face, r in zip(faces, region) if r in sets for corner in face})]
    at = {}
    hip = [seam(places, faces, region, PELVIS, THIGH[side]) for side in (0, 1)]
    waist, ribs, throat = seam(places, faces, region, PELVIS, BELLY), seam(places, faces, region, BELLY, CHEST), seam(places, faces, region, CHEST, HEAD)
    ears = of(*EARS)
    top = of(HEAD)[:, 2].max()
    # The spine runs behind the middle of the body, not through it.
    back = lambda place, by: np.array([0.0, place[1] + by, place[2]])
    at["hips"] = back((hip[0] + hip[1]) / 2, 0.02) + [0, 0, 0.05]
    at["belly"] = back(waist, 0.03)
    at["chest"] = back(ribs, 0.04)
    at["neck"] = back(throat, 0.025) + [0, 0, 0.01]
    # A head nods about a place between the ears, a little under them.
    at["head"] = np.array([0.0, ears[:, 1].mean() + 0.012, ears[:, 2].min() + 0.012])
    for side, name in enumerate("LR"):
        shoulder = seam(places, faces, region, CHEST, ARM[side])
        elbow = seam(places, faces, region, ARM[side], FORE[side])
        # The seam of the sleeve lies outside the joint and under it.
        at[f"arm.{name}"] = shoulder + (shoulder - elbow) / np.linalg.norm(shoulder - elbow) * 0.035
        at[f"collar.{name}"] = np.array([np.sign(shoulder[0]) * 0.025, throat[1] - 0.035, throat[2] - 0.045])
        at[f"fore.{name}"] = elbow
        at[f"hand.{name}"] = seam(places, faces, region, FORE[side], HAND[side])
        at[f"thigh.{name}"] = hip[side] + [np.sign(hip[side][0]) * 0.015, 0, 0.045]
        at[f"shin.{name}"] = seam(places, faces, region, THIGH[side], SHIN[side])
        at[f"foot.{name}"] = seam(places, faces, region, SHIN[side], FOOT[side])
    ends = {"head": np.array([0.0, at["head"][1], top])}
    for side, name in enumerate("LR"):
        hand, foot = of(HAND[side]), of(FOOT[side])
        ends[f"hand.{name}"] = at[f"hand.{name}"] + (hand.mean(axis=0) - at[f"hand.{name}"]) * 2.4
        ends[f"foot.{name}"] = np.array([foot[:, 0].mean(), foot[:, 1].min(), 0.02])
    return at, ends


def hang(places, faces, at, ends):
    """How much of every corner belongs to every bone. Blender works it out from how near the bones run under the skin."""
    for thing in list(bpy.data.objects):
        bpy.data.objects.remove(thing)
    mesh = bpy.data.meshes.new("body")
    mesh.from_pydata([tuple(place) for place in places], [], faces)
    skin = bpy.data.objects.new("body", mesh)
    bpy.context.scene.collection.objects.link(skin)
    frame = bpy.data.objects.new("bones", bpy.data.armatures.new("bones"))
    bpy.context.scene.collection.objects.link(frame)
    bpy.context.view_layer.objects.active = frame
    bpy.ops.object.mode_set(mode="EDIT")
    made = {}
    for name, parent in BONES:
        bone = frame.data.edit_bones.new(name)
        after = [child for child, on in BONES if on == name and not child.startswith(("collar", "thigh"))]
        bone.head = at[name]
        bone.tail = ends[name] if name in ends else at[after[0]] if after else at[name] + np.array([0, -0.08, -0.05])
        bone.parent = made.get(parent)
        made[name] = bone
    # A pelvis and a ribcage are wide, and one bone down the middle does not tell Blender so: the legs and arms would
    # take hold of them. These stand in for the width, and what they hold goes to the bone they belong to.
    ribs = at["chest"] + (at["neck"] - at["chest"]) * 0.5
    stand_ins = {"seat": ("hips", at["hips"], at["hips"] - [0, 0, 0.11])}
    for side in "LR":
        out = np.sign(at[f"arm.{side}"][0])
        stand_ins[f"hip.{side}"] = ("hips", at["hips"], at[f"thigh.{side}"] + [out * 0.03, 0, 0.02])
        stand_ins[f"rib.{side}"] = ("chest", ribs, ribs + [out * abs(at[f"arm.{side}"][0]) * 0.85, 0, -0.02])
    for name, (owner, head, tail) in stand_ins.items():
        bone = frame.data.edit_bones.new(name)
        bone.head, bone.tail, bone.parent = head, tail, made[owner]
    bpy.ops.object.mode_set(mode="OBJECT")
    for thing in (skin, frame):
        thing.select_set(True)
    bpy.ops.object.parent_set(type="ARMATURE_AUTO")
    weights = np.zeros((len(places), len(BONES)))
    index = {group.index: NAMES.index(stand_ins[group.name][0] if group.name in stand_ins else group.name) for group in skin.vertex_groups}
    for corner in skin.data.vertices:
        for held in corner.groups:
            weights[corner.index, index[held.group]] += held.weight
    assert (weights.sum(axis=1) > 0).all(), "some of the body hangs on no bone"
    return weights


def beside(count, faces):
    """For every corner the corners it shares an edge with."""
    near = [set() for _ in range(count)]
    for face in faces:
        for a, b in zip(face, face[1:] + face[:1]):
            near[a].add(b)
            near[b].add(a)
    return near


def settle(weights, places, faces, region, at):
    """What Blender cannot know about a body. A head is one hard thing down to the jaw; and a bend is soft."""
    weights = weights / weights.sum(axis=1, keepdims=True)
    head = NAMES.index("head")
    face = sorted({corner for one, of in zip(faces, region) if of in FACE for corner in one})
    features = sorted({corner for one, of in zip(faces, region) if of in FACE and of != HEAD for corner in one})
    chin = places[sorted({corner for one, of in zip(faces, region) if of == CHIN for corner in one})]
    ears = places[sorted({corner for one, of in zip(faces, region) if of in EARS for corner in one})]
    # The head ends at a slanted line: under the chin in front, under the skull behind.
    front, back = np.array([chin[:, 1].min() + 0.05, chin[:, 2].min() - 0.004]), np.array([ears[:, 1].max() + 0.07, ears[:, 2].min() - 0.03])
    along = (back - front) / np.linalg.norm(back - front)
    above = (places[face][:, 1:] - front) @ np.array([-along[1], along[0]])
    hard = np.clip((above + 0.012) / 0.03, 0, 1)
    hard = hard * hard * (3 - 2 * hard)
    hard[np.isin(face, features)] = 1.0
    weights[face] *= (1 - hard)[:, None]
    weights[face, head] += hard
    # Twice: every corner takes half of what its neighbours have.
    near = beside(len(places), faces)
    for _ in range(2):
        weights = 0.5 * weights + 0.5 * np.array([weights[sorted(around)].mean(axis=0) for around in near])
    # The face keeps to the head all the same.
    keep = np.isin(np.arange(len(places)), features)
    weights[keep] = 0
    weights[keep, head] = 1
    return weights / weights.sum(axis=1, keepdims=True)


def two(weights):
    """Every corner keeps the two bones that hold it most."""
    order = np.argsort(-weights, axis=1)[:, :2]
    rows = np.arange(len(weights))
    first, second = weights[rows, order[:, 0]], weights[rows, order[:, 1]]
    return order[:, 0], order[:, 1], first / np.maximum(first + second, 1e-9)


def facing(places, triangles):
    """Which way the surface looks at every corner."""
    a, b, c = (places[triangles[:, k]] for k in range(3))
    flat = np.cross(b - a, c - a)
    out = np.zeros_like(places)
    for k in range(3):
        np.add.at(out, triangles[:, k], flat)
    return out / np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-12)


def three(faces):
    """Faces of four corners as two triangles each."""
    out = []
    for face in faces:
        out += [[face[0], face[k], face[k + 1]] for k in range(1, len(face) - 1)]
    return np.array(out)


def ours(places):
    """From Blender's directions to Waveline's: x right, y up, z towards whoever looks. A face looks along +z."""
    return np.stack([places[:, 0], places[:, 2], -places[:, 1]], axis=1)


def coarser(places, triangles, held, keep):
    """The same shape with fewer triangles, for further away. What every corner holds (numbers from 0 to 1) is carried
    along: Blender keeps it as it takes corners away, as a mix of the corners that were there."""
    mesh = bpy.data.meshes.new("coarse")
    mesh.from_pydata([tuple(place) for place in places], [], [tuple(int(corner) for corner in triangle) for triangle in triangles])
    thing = bpy.data.objects.new("coarse", mesh)
    bpy.context.scene.collection.objects.link(thing)
    for column in range(held.shape[1]):
        group = thing.vertex_groups.new(name=str(column))
        for corner in np.nonzero(held[:, column] > 0)[0]:
            group.add([int(corner)], float(held[corner, column]), "REPLACE")
    fewer = thing.modifiers.new("fewer", "DECIMATE")
    fewer.ratio = keep
    left = thing.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
    left.calc_loop_triangles()
    there = np.array([corner.co[:] for corner in left.vertices])
    still = np.zeros((len(there), held.shape[1]))
    for corner in left.vertices:
        for one in corner.groups:
            still[corner.index, one.group] = one.weight
    fewer_triangles = np.array([list(triangle.vertices) for triangle in left.loop_triangles])
    bpy.data.objects.remove(thing)
    # Corners that no triangle uses any more are not kept.
    used, fewer_triangles = np.unique(fewer_triangles, return_inverse=True)
    return there[used], fewer_triangles.reshape(-1, 3), still[used]


def egg(places, bones, at):
    """Every head as a smooth egg: where each corner of the body lies then, how much of it is on the egg, and which
    way the egg faces there. In front all of a head goes onto the egg, so that nose, lips and brow are gone; behind
    only what stuck out of it does, which is the ears."""
    middle = at["head"] + YOLK
    from_middle = (places - middle) / EGG
    far = np.maximum(np.linalg.norm(from_middle, axis=1), 1e-3)
    front = np.clip((0.2 - from_middle[:, 1]) / 0.5, 0, 1)
    front = front * front * (3 - 2 * front)
    much = bones[:, NAMES.index("head")] * np.where(far >= 1, 1.0, front)
    there = places + (middle + (places - middle) / far[:, None] - places) * much[:, None]
    return there, much


def sized(part, keep):
    """One part of a person in one size: places, facings, the four numbers of every corner, and triangles."""
    places, triangles, bones, round_ = part["places"], part["triangles"], part["bones"], part.get("egg")
    if round_ is None:
        round_ = np.zeros(len(places))
    if keep < 1.0:
        places, triangles, held = coarser(places, triangles, np.concatenate([bones, round_[:, None]], axis=1), keep)
        bones, round_ = held[:, :-1], held[:, -1]
    first, second, share = two(bones)
    skin = part.get("out")
    if skin is not None:
        # Hair looks the way it lies round the head, whatever its few triangles say: its own flat faces would catch
        # the light of the stage one by one, like scales.
        normals = skin.round_off(places)
    else:
        normals = facing(places, triangles)
        if "yolk" in part:
            # And an egg looks outwards from its middle.
            out = (places - part["yolk"]) / EGG / EGG
            out /= np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-12)
            normals = normals * (1 - round_[:, None]) + out * round_[:, None]
            normals /= np.maximum(np.linalg.norm(normals, axis=1, keepdims=True), 1e-12)
    numbers = np.stack([first, second, np.round(share * 255), np.full(len(places), part["kind"] * 16)], axis=1)
    return places, normals, numbers, triangles


def bare(who):
    """Everything about one body before it is dressed."""
    places, faces, region = body(f"GEO-body_{who}_realistic")
    at, ends = joints(places, faces, region)
    bones = settle(hang(places, faces, at, ends), places, faces, region, at)
    # Hair that hangs free goes by corners down the back of the neck. They are found from these bones.
    import hair
    rungs = hair.ladder(places, *two(bones), *(NAMES.index(name) for name in ("head", "neck", "chest")))
    print("NOTE ladder for", who, sum(mine != kept for mine, kept in zip(rungs, hair.LADDER)), "of", len(rungs), "rungs are not the ones kept in hair.py", flush=True)
    smooth, round_ = egg(places, bones, at)
    return dict(who=who, places=places, smooth=smooth, egg=round_, faces=faces, region=region, at=at, bones=bones, ladder=rungs)


def only(part, triangles):
    """A part with only these triangles of it, and only the corners they use."""
    used, triangles = np.unique(triangles, return_inverse=True)
    return {name: value[used] if name in ("places", "bones", "egg") else value for name, value in part.items()} | {"triangles": triangles.reshape(-1, 3)}


def put(parts):
    """Parts laid one after the other as one model: places, facings, numbers and triangles."""
    count, triangles = 0, []
    for part in parts:
        triangles.append(part[3] + count)
        count += len(part[0])
    return (*(np.concatenate([part[k] for part in parts]) for k in range(3)), np.concatenate(triangles))


# How much of the skin is kept close by and in the middle of the room, and how many triangles a thing somebody wears
# may have there. They are dark shapes: what counts is their outline, and hands that are still hands.
SKIN_KEPT = (0.39, 0.10)
MOST = {HAIR: (1400, 300), CLOTH: (1300, 240)}
# Far away only the shape of the hair is left: bare round heads next to each other look like dolls in a shop window.
FAR_SKIN, FAR_HAIR = 0.016, 70
# What is on their feet is small and far down: less than half of that will do.
FEET = ("trainers",)


def dressed(one, wear):
    """One of them in what they wear, in three sizes: for close by, for the middle of the room and for far away.
    wear is a list of things, each with its places, its triangles, the corner of the body every corner of it moves
    like, the faces of the body it hides and which part it is."""
    faces, yolk = one["faces"], one["at"]["head"] + YOLK
    # Nobody sees into a mouth that never opens.
    hidden = one["region"] == INSIDE
    whole = dict(places=one["smooth"], triangles=three([face for face, gone in zip(faces, hidden) if not gone]), bones=one["bones"], egg=one["egg"], yolk=yolk, kind=SKIN)
    for thing in wear:
        hidden = hidden | thing["hides"]
    seen = only(dict(whole, triangles=None), three([face for face, gone in zip(faces, hidden) if not gone]))
    # Every part as it is close by and as it is in the middle of the room, with how much of each is kept.
    parts = [(seen, seen, SKIN_KEPT)]
    from hair import skin_of
    skin = skin_of(one["places"], faces, one["region"])
    for thing in wear:
        like = np.asarray(thing["like"])
        assert np.array_equal(like, np.round(like)), "a thing says which corner of the body each of its corners moves like"
        part = dict(places=np.asarray(thing["places"]), triangles=np.asarray(thing["triangles"]), bones=one["bones"][like.astype(int)], kind=thing["kind"])
        middle = part
        if thing["kind"] == HAIR:
            part["out"] = skin
            # In the middle of the room hair has few triangles. None are spent on the side of a lock that faces the
            # head, which nobody sees.
            a, b, c = (part["places"][part["triangles"][:, corner]] for corner in range(3))
            flat = np.cross(b - a, c - a)
            away = (flat * skin.round_off((a + b + c) / 3)).sum(axis=1) / np.maximum(np.linalg.norm(flat, axis=1), 1e-12)
            middle = only(part, part["triangles"][away > -0.2])
        less = 0.4 if thing["name"] in FEET else 1.0
        parts.append((part, middle, tuple(min(1.0, most * less / len(some["triangles"])) for most, some in zip(MOST[thing["kind"]], (part, middle)))))
    sizes = [put([sized((near, middle)[size], keeps[size]) for near, middle, keeps in parts]) for size in range(2)]
    # Far away they are a bare body, whole, of a few hundred triangles, and the shape of their hair.
    hair = [middle for _, middle, _ in parts if middle["kind"] == HAIR]
    return sizes + [put([sized(whole, FAR_SKIN)] + [sized(some, min(1.0, FAR_HAIR / len(some["triangles"]))) for some in hair])]


# Who is in the room: whose body, and what they wear. models/wardrobe.py and models/hair.py make the things. Everybody
# has hair.
CAST = [
    ("male", [("crop", HAIR), ("tshirt", CLOTH), ("jeans", CLOTH), ("trainers", CLOTH)]),
    ("female", [("long", HAIR), ("dress", CLOTH), ("trainers", CLOTH)]),
    ("male", [("messy", HAIR), ("sweatshirt", CLOTH), ("jeans", CLOTH), ("trainers", CLOTH)]),
    ("female", [("bob", HAIR), ("tshirt", CLOTH), ("skirt", CLOTH), ("trainers", CLOTH)]),
    ("male", [("ropes", HAIR), ("tank", CLOTH), ("shorts", CLOTH), ("trainers", CLOTH)]),
    ("female", [("shag", HAIR), ("sweatshirt", CLOTH), ("shorts", CLOTH), ("trainers", CLOTH)]),
    ("male", [("afro", HAIR), ("tshirt", CLOTH), ("shorts", CLOTH), ("trainers", CLOTH)]),
    ("female", [("waves", HAIR), ("tank", CLOTH), ("jeans", CLOTH), ("trainers", CLOTH)]),
]


def made(name, one, known={}):
    """A thing to wear by its name, cut for one body. It is made once, however many of the cast wear it."""
    import hair
    from hair import STYLES
    from wardrobe import WARDROBE
    if (name, one["who"]) not in known:
        began = time.time()
        hair.LADDER = one["ladder"]
        known[name, one["who"]] = (STYLES | WARDROBE)[name](one["places"], one["faces"], one["region"], one["who"])
        print("NOTE", name, "for", one["who"], len(known[name, one["who"]]["triangles"]), "triangles,", round(time.time() - began), "s", flush=True)
    return known[name, one["who"]]


def main():
    bundle, out = sys.argv[sys.argv.index("--") + 1:][:2]
    places, normals, more, triangles, ranges, marks = [], [], [], [], [], []
    corners = listed = 0
    bodies = {}
    for who in ("male", "female"):
        bpy.ops.wm.open_mainfile(filepath=bundle, use_scripts=False)
        bodies[who] = bare(who)
        marks.append(ours(np.array([bodies[who]["at"][name] for name in NAMES])))
    for which, (who, wear) in enumerate(CAST):
        one = bodies[who]
        things = [dict(made(name, one), kind=kind, name=name) for name, kind in wear]
        for size, (some_places, some_normals, some_more, some_triangles) in enumerate(dressed(one, things)):
            places.append(ours(some_places))
            normals.append(ours(some_normals))
            more.append(some_more)
            triangles.append(some_triangles + corners)
            # A piece says which triangles are one of them in one size: where they begin in the list, how many numbers
            # of the list they take, who it is and which size. Whoever has an even number has the first body's bones.
            ranges.append((listed, some_triangles.size, which, size))
            print("BODY", which, who, "size", size, len(some_places), "corners", len(some_triangles), "triangles")
            corners += len(some_places)
            listed += some_triangles.size
    path = os.path.join(out, "people.bin")
    packed = pack(path, np.concatenate(places), np.concatenate(normals), np.concatenate(more), np.concatenate(triangles), ranges, np.concatenate(marks))
    print("PEOPLE", packed, os.path.getsize(path), "bytes")


if __name__ == "__main__":
    main()
