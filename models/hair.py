"""Hair for the people of Crowd. people.py asks for it:

    made = STYLES["bob"](places, faces, region, who)

places are the corners of a body as it stands, x to its left, y behind it and z up, in metres, faces its faces, region
the number of the region of every face, and who "male" or "female". What comes back is made of
    places      the corners of the hair
    triangles   three corners each, counter-clockwise from outside
    like        for every corner the corner of the body it moves with: it takes that one's bones
    hides       for every face of the body whether hair covers it for good, so that it need not be drawn
Everything is made from the shape of the body alone, with nothing but numpy, and comes out the same every time. LADDER
goes with the bones of the bodies: people.py finds it again for every body with ladder().
"""

import numpy as np

# The regions of the bodies that matter here, as people.py lists them.
CHEST, HEAD, NOSE, LIPS, JAW = 1, 17, 7, 8, 22
EYES, EARS, ARMS = (2, 3), (4, 5), (21, 20)

# Corners down the back of the neck, the same on both bodies, by what they move with: the first with the head alone,
# the middle one with the neck alone, the last with the chest alone, in even steps between them. Hair that hangs free
# takes its bones from these, because the skin itself changes from one bone to the next far too quickly for hair that
# hangs a hand away from it. They go with the bones that people.py gives the bodies, which finds them again for every
# body with ladder() and puts them here.
LADDER = [
    8039, 8040, 2729, 8041, 9499, 7282, 9388, 8044, 7417, 9488, 9490, 10554, 10554, 8053, 8053, 9355, 9355, 9362, 9342,
    9363, 9364, 4064, 2359, 2344, 9465, 2326, 7467, 7466, 9409, 9409, 2336, 2336, 7470, 7491, 10556, 8056, 2322, 10575,
    8058, 8058, 8058]


def ladder(places, first, second, share, head, neck, chest):
    """The numbers for LADDER from the bones of a body, should they ever change: the two bones of every corner, how
    much of it belongs to the first (0 to 1), and which numbers head, neck and chest have."""
    of = lambda bone: np.where(first == bone, share, np.where(second == bone, 1 - share, 0.0))
    on_head, on_neck, on_chest = of(head), of(neck), of(chest)
    goes = np.where(on_head >= on_chest, on_neck / np.maximum(on_head + on_neck, 1e-9),
        1 + on_chest / np.maximum(on_neck + on_chest, 1e-9))
    behind = places[:, 1] > np.interp(places[:, 2].max() - places[:, 2], [0, 0.10, 0.30], [0.0, -0.012, 0.0])
    fits = ((np.maximum(on_head, on_chest) + on_neck > 0.97) & behind
        & (places[:, 2] > places[:, 2].max() - 0.36) & (np.abs(places[:, 0]) < 0.07))
    use = np.nonzero(fits)[0]
    return [int(use[np.argmin(np.abs(goes[use] - rung / 20))]) for rung in range(41)]


def unit(ways):
    return ways / np.maximum(np.linalg.norm(ways, axis=-1, keepdims=True), 1e-12)


def dot(one, other):
    return (one * other).sum(axis=-1, keepdims=True)


def smooth(low, high, at):
    """0 below low, 1 above high, and a soft way between them."""
    t = np.clip((at - low) / (high - low), 0, 1)
    return t * t * (3 - 2 * t)


class Skin:
    """The skin of one body as hair meets it: how far away it is from any place (below zero is under it), which way
    leads off it, and where on it hair grows."""

    STEP = 0.010

    def __init__(self, places, faces, region):
        self.places, self.region = np.asarray(places, dtype=float), np.asarray(region)
        self.faces = [list(face) for face in faces]
        self.out = self.facing(self.places, self.faces)
        head, ears, eyes = (self.places[self.corners(*sets)] for sets in ((HEAD,), EARS, EYES))
        self.top, self.eye = head[:, 2].max(), eyes[:, 2].mean()
        self.ear = (ears.min(axis=0), ears.max(axis=0))
        skull = head[head[:, 2] > self.eye + 0.01]
        # The middle of the skull: hair is told where to go by the way it lies from here.
        self.middle = np.array([0.0, (skull[:, 1].min() + skull[:, 1].max()) / 2, self.top - 0.085])
        self.low = np.array([-0.26, -0.24, self.top - 0.60])
        self.size = np.ceil((np.array([0.26, 0.24, self.top + 0.12]) - self.low) / self.STEP).astype(int) + 1
        self.bare = self.field(HEAD, CHEST, NOSE, LIPS, JAW, *EYES, *ARMS)
        # The ears are only laid over it afterwards: a hairline has to pass behind them. They are open towards the head,
        # so whatever they call deep inside themselves is really somewhere else in the head.
        ears = self.field(*EARS)
        self.full = np.minimum(self.bare, np.where(ears < -0.012, 0.08, ears))
        self.line = self.hairline()

    def corners(self, *sets):
        """The corners of some regions."""
        return np.array(sorted({corner for face, r in zip(self.faces, self.region) if r in sets for corner in face}))

    @staticmethod
    def facing(places, faces):
        """Which way the skin looks at every corner."""
        out = np.zeros_like(places)
        for sides in {len(face) for face in faces}:
            some = np.array([face for face in faces if len(face) == sides])
            for k in range(1, sides - 1):
                a, b, c = places[some[:, 0]], places[some[:, k]], places[some[:, k + 1]]
                flat = np.cross(b - a, c - a)
                for corner in range(sides):
                    np.add.at(out, some[:, corner], flat)
        return unit(out)

    def field(self, *sets):
        """How far every knot of a grid is from the skin of some regions, as far as hair can ever be from it."""
        there, ways = [], []
        for face, r in zip(self.faces, self.region):
            if r not in sets or self.places[face, 2].max() < self.low[2]:
                continue
            four = list(face) + [face[-1]] * (4 - len(face))
            place, way = self.places[four], self.out[four]
            # Big faces are asked in more than one spot.
            many = max(1, int(np.ceil(np.linalg.norm(place - np.roll(place, 1, axis=0), axis=1).max() / 0.009)))
            spots = (np.arange(many) + 0.5) / many
            u, v = (part.reshape(-1, 1) for part in np.meshgrid(spots, spots))
            share = np.concatenate([(1 - u) * (1 - v), u * (1 - v), u * v, (1 - u) * v], axis=1)
            there.append(share @ place)
            ways.append(share @ way)
        there, ways = np.concatenate(there), unit(np.concatenate(ways))
        knots = np.stack(np.meshgrid(*[np.arange(count) for count in self.size], indexing="ij"), axis=-1)
        knots = knots * self.STEP + self.low
        # Every spot tells the knots around it that it is there. The nearest one comes last, so it is the one they keep.
        around = np.stack(np.meshgrid(*[np.arange(-2, 3)] * 3, indexing="ij"), axis=-1).reshape(-1, 3)
        told = (np.round((there - self.low) / self.STEP).astype(int)[:, None] + around).reshape(-1, 3)
        spot = np.repeat(np.arange(len(there)), len(around))
        fits = ((told >= 0) & (told < self.size)).all(axis=1)
        told, spot = told[fits], spot[fits]
        order = np.argsort(-((told * self.STEP + self.low - there[spot]) ** 2).sum(axis=1))
        near = np.full(tuple(self.size), -1)
        near[tuple(told[order].T)] = spot[order]
        # Further off, a knot asks the knots beside it which spot is nearest to them.
        gap = lambda which: np.where(which < 0, np.inf, np.linalg.norm(knots - there[which], axis=-1))
        far = gap(near)
        for _ in range(5):
            for axis in range(3):
                for step in (-1, 1):
                    other = np.roll(near, step, axis=axis)
                    its = gap(other)
                    near, far = np.where(its < far, other, near), np.minimum(its, far)
        along = ((knots - there[near]) * ways[near]).sum(axis=-1)
        # Straight above a spot the spot's own plane is the better measure; past an edge the way to it is.
        above = np.abs(along) > 0.8 * far
        return np.where(near < 0, 0.08, np.where(above, along, np.where(along < 0, -far, far)))

    def ask(self, field, at):
        """What a field says at some places, evenly between its knots."""
        at = np.asarray(at, dtype=float)
        q = np.clip((at - self.low) / self.STEP, 0, self.size - 1.001)
        i = q.astype(int)
        share_of, out = (1 - (q - i), q - i), 0.0
        for x in (0, 1):
            for y in (0, 1):
                for z in (0, 1):
                    share = share_of[x][..., 0] * share_of[y][..., 1] * share_of[z][..., 2]
                    out = out + share * field[i[..., 0] + x, i[..., 1] + y, i[..., 2] + z]
        return out

    def far(self, at, ears=True):
        return self.ask(self.full if ears else self.bare, at)

    def off(self, at, ears=True):
        """The way straight off the skin."""
        steps = np.eye(3) * 0.006
        return unit(np.stack([self.far(at + step, ears) - self.far(at - step, ears) for step in steps], axis=-1))

    def onto(self, at, height=0.0, ears=False):
        """The same places moved to a height above the skin."""
        at = np.array(at, dtype=float)
        for _ in range(4):
            at += self.off(at, ears) * (np.asarray(height) - self.far(at, ears))[..., None]
        return at

    def met(self, way):
        """The skin met on the way out from the middle of the skull."""
        far = np.full(len(way), 0.09)
        for _ in range(16):
            far = far - self.far(self.middle + way * far[:, None], ears=False)
        return self.middle + way * far[:, None]

    def seen(self, round_, high):
        """The skin of the head met from outside, so many degrees round from the front (to its left) and so high up."""
        round_, high = np.broadcast_arrays(np.radians(round_), high)
        way = np.stack([np.sin(round_), -np.cos(round_), np.zeros_like(round_)], axis=-1)
        at = np.stack([np.zeros_like(high), np.full_like(high, self.middle[1]), high], axis=-1) + way * 0.16
        for _ in range(40):
            at = at - way * np.clip(self.far(at, ears=False), -0.02, 0.03)[..., None] * 0.9
        return at

    def hairline(self):
        """Where hair begins: all round the head from the forehead over its left ear, as places on the skin. The
        heights are in centimetres above the middle of the eyes."""
        marks = np.array([
            (0, 6.5), (14, 6.65), (27, 6.9), (37, 6.6), (46, 5.5), (54, 4.0), (60, 2.4), (65, 0.9), (69, -0.7), (72, -1.6),
            (75.5, -1.7), (78, -0.3), (82, 1.3), (92, 1.75), (101, 1.2), (109, -0.4), (117, -2.3), (126, -4.0), (136, -5.2),
            (150, -6.0), (165, -6.5), (180, -6.4)])
        round_ = np.arange(-180, 180, 2.0)
        high = np.interp(np.abs(round_), marks[:, 0], marks[:, 1])
        for _ in range(2):
            high = high * 0.5 + (np.roll(high, 1) + np.roll(high, -1)) * 0.25
        self.round_, self.high = round_, self.eye + high / 100
        return self.seen(round_, self.high)

    def round_of(self, at):
        """How many degrees round the head a place lies: 0 in front, 90 at its left ear, -90 at its right one."""
        return np.degrees(np.arctan2(at[..., 0], -(at[..., 1] - self.middle[1])))

    def inside(self, at):
        """How far inside the hairline a place on the head lies; below zero is bare skin."""
        at = np.asarray(at, dtype=float)
        gap = np.linalg.norm(at[..., None, :] - self.line, axis=-1).min(axis=-1)
        line = np.interp(self.round_of(at), np.append(self.round_, 180), np.append(self.high, self.high[0]))
        return np.where(at[..., 2] > line, gap, -gap)

    def round_off(self, at):
        """The way outward from the middle line of head and neck, which is what hair that hangs free goes by."""
        axis = np.stack([np.zeros(at.shape[:-1]), np.full(at.shape[:-1], self.middle[1] + 0.012),
            np.minimum(at[..., 2], self.middle[2])], axis=-1)
        return unit(at - axis)

    def like(self, at, swing=None):
        """The corner of the body that every place moves with. Hair that lies on the head goes with the skin under it.
        What hangs free goes by the ladder: 0 is the head alone, 1 the neck, 2 the chest, as swing says, or else as
        the neck does at that height. What lies on the back goes with the back."""
        high = at[:, 2] - self.eye
        if swing is None:
            goes = np.interp(high,
                [-0.18, -0.161, -0.145, -0.117, -0.10, -0.071, -0.056, -0.042, -0.028, -0.011, 0.007, 0.03],
                [1.95, 1.85, 1.7, 1.1, 1.0, 0.8, 0.65, 0.45, 0.25, 0.15, 0.08, 0.0])
        else:
            goes = swing(at)
        held = np.array(LADDER)[np.round(np.clip(goes, 0, 2) * 20).astype(int)]
        def nearest(to, which):
            for start in range(0, len(which), 1000):
                gap = np.linalg.norm(at[which[start:start + 1000], None] - self.places[to], axis=-1)
                yield which[start:start + 1000], to[np.argmin(gap, axis=1)], gap.min(axis=1)
        # The face is left out, since the jaw moves by itself, and so are the ears.
        skull = self.corners(HEAD, CHEST)
        _, y, z = self.places[skull].T
        skull = skull[(z > self.eye - 0.12) & ((z > self.eye + 0.03) | (y > self.middle[1] - 0.012))]
        lying = (self.far(at, ears=False) < 0.010) & (high > -0.10) & ((high > 0.028) | (at[:, 1] > self.middle[1] - 0.012))
        for which, corner, _ in nearest(skull, np.nonzero(lying)[0]):
            held[which] = corner
        # The shoulders lift with the arms, and hair that lies behind on them has to lift too. Not on the arms themselves.
        trunk = self.corners(CHEST)
        x, _, z = self.places[trunk].T
        trunk = trunk[(np.abs(x) < 0.085) & (z > self.eye - 0.45) & (z < self.eye - 0.10)]
        for which, corner, gap in nearest(trunk, np.nonzero((high < -0.10) & (at[:, 1] > self.middle[1] + 0.01))[0]):
            on = gap < np.where(high[which] < -0.2, 1.0, 0.028)
            held[which[on]] = corner[on]
        return held


# The bodies whose skin is known already.
KNOWN = {}


def skin_of(places, faces, region):
    """The skin of a body, worked out once: that takes some seconds, and every hairstyle asks for it."""
    key = np.asarray(places).tobytes()
    if key not in KNOWN:
        KNOWN[key] = Skin(places, faces, region)
    return KNOWN[key]


def grow(skin, roots, start, pull, length, height, bend=0.6, steps=36, ears=True, rest=0.35):
    """Lets hairs grow. Each goes on the way it went, as far as it is stiff (bend), and otherwise the way pull tells it
    to; it is held off the skin by height. Both are told where the hairs are and how far from their roots. On the
    skull a hair also rests: it sinks back to its height as fast as rest says.
    Comes back as places along every hair, the same way apart on one hair."""
    at, way = np.array(roots, dtype=float), unit(np.array(start, dtype=float))
    length = np.broadcast_to(np.asarray(length, dtype=float), len(at))
    step = (length / steps)[:, None]
    path = [at.copy()]
    for k in range(steps):
        gone = length * (k + 1) / steps
        way = unit(way * bend + unit(pull(at, gone)) * (1 - bend))
        at = at + way * step
        far, off, wanted = skin.far(at, ears), skin.off(at, ears), height(at, gone)
        # Never nearer to the skin than its layer: whatever part of the way led into it is lost.
        deep = np.clip(wanted - far, 0, 0.004 + step[:, 0])[:, None]
        lying = rest * smooth(skin.eye + 0.015, skin.eye + 0.05, at[:, 2])
        at = at + off * (deep - (np.clip(far - wanted, 0, 0.02) * lying)[:, None])
        way = unit(np.where(deep > 0, way - off * np.minimum(dot(way, off), 0), way))
        path.append(at.copy())
    return np.stack(path, axis=1)


def reached(path):
    """How far from its root every place of a hair is, along the hair."""
    step = np.linalg.norm(np.diff(path, axis=1), axis=-1)
    return np.concatenate([np.zeros((len(path), 1)), np.cumsum(step, axis=1)], axis=1)


def along_with(path, values, where):
    """Something that is known at every place of the hairs, at other places of them: where says by how much of its
    length lies behind them (0 the root, 1 the tip)."""
    where = np.broadcast_to(where, (len(path), np.shape(where)[-1]))
    gone, out = reached(path), np.empty(where.shape + (3,))
    for k in range(len(path)):
        for axis in range(3):
            out[k, :, axis] = np.interp(where[k] * gone[k, -1], gone[k], values[k, :, axis])
    return out


def along(path, where):
    """Places along every hair, told the same way."""
    return along_with(path, path, where)


def cut(path, low):
    """Every hair cut off where it first comes lower than low, a height for each."""
    out = []
    for hair, level in zip(path, np.broadcast_to(low, len(path))):
        under = np.nonzero(hair[:, 2] < level)[0]
        if len(under) and under[0] > 1:
            k = under[0]
            share = (hair[k - 1, 2] - level) / max(hair[k - 1, 2] - hair[k, 2], 1e-9)
            hair = np.concatenate([hair[:k], [hair[k - 1] + (hair[k] - hair[k - 1]) * share]])
        out.append(along(hair[None], np.linspace(0, 1, path.shape[1]))[0])
    return np.array(out)


def rings(path, many, root=0.010, tip=0.02, over=()):
    """How far along every hair the rings of its lock lie: closer together where it bends. The first lies so many
    metres from the root and the last so many before the tip; over says how far from the root the next ones come,
    where hair goes over the head. Neighbours take turns with the others, or their corners would all come at one
    height and make a corner in the outline."""
    step = np.diff(path, axis=1)
    size = np.linalg.norm(step, axis=-1)
    way = step / np.maximum(size[..., None], 1e-12)
    bent = np.arccos(np.clip((way[:, 1:] * way[:, :-1]).sum(axis=-1), -1, 1))
    bent = np.concatenate([bent[:, :1], bent], axis=1)
    gone = reached(path)
    much = size / gone[:, -1:] + 1.8 * bent / np.maximum(bent.sum(axis=1, keepdims=True), 1.5)
    share = np.concatenate([np.zeros((len(path), 1)), np.cumsum(much, axis=1)], axis=1)
    out, rest = np.zeros((len(path), many)), many - 2 - len(over)
    spots, turns = np.linspace(0, 1, rest), np.zeros(rest)
    turns[1:-1] = 0.25 / (rest - 1) if rest > 1 else 0
    root, tip, over = np.broadcast_to(root, len(path)), np.broadcast_to(tip, len(path)), np.array(over, dtype=float)
    for k in range(len(path)):
        all_, here, turn = gone[k, -1], gone[k] / gone[k, -1], (-1) ** k
        first, last = min(root[k] / all_, 0.3), max(1 - tip[k] / all_, 0.6)
        early = np.minimum(over * (1 + 0.12 * turn) / all_, last * 0.8)
        if len(over):
            out[k, 1] = first
            first = early[-1]
            out[k, 2:1 + len(over)] = early[:-1]
        ends = np.interp([first, last], here, share[k])
        out[k, 1 + len(over):-1] = np.interp(ends[0] + (ends[1] - ends[0]) * (spots + turns * turn), share[k], here)
    out[:, -1] = 1
    return out


def frame(skin, p):
    """For places along hairs: the way the hair runs, the way outward, and the way across."""
    flow = np.empty_like(p)
    flow[:, 1:-1], flow[:, 0], flow[:, -1] = p[:, 2:] - p[:, :-2], p[:, 1] - p[:, 0], p[:, -1] - p[:, -2]
    flow = unit(flow)
    # Outward is off the skin where the hair lies on it, and away from the neck where it hangs free.
    free = smooth(0.02, 0.05, skin.far(p))[..., None]
    out = skin.off(p) * (1 - free) + skin.round_off(p) * free
    out[:, 1:-1] = out[:, 1:-1] * 0.5 + (out[:, 2:] + out[:, :-2]) * 0.25
    out = unit(out - flow * dot(out, flow))
    return flow, out, np.cross(out, flow)


def sway(skin, path, rng, much, stray=0.0, waves=1.3, least=0.003):
    """Takes the ruler out of the hairs: each drifts a little to one side and the other, more towards its tip, and
    ends somewhat beside where it was going (stray). They stay off the skin."""
    _, out, across = frame(skin, path)
    count, u = len(path), np.linspace(0, 1, path.shape[1])[None]
    wave = lambda: np.sin(2 * np.pi * (u * waves * rng.uniform(0.7, 1.3, (count, 1)) + rng.random((count, 1))))
    grown = smooth(0.05, 0.6, u)
    path = path + across * (wave() * much * grown + rng.uniform(-1, 1, (count, 1)) * stray * u ** 4)[..., None]
    path = path + out * (wave() * much * 0.35 * grown)[..., None]
    return clear(skin, path, least)


def clear(skin, path, least):
    """Pushes whatever came too near to the skin off it again. Only the roots stay where they are."""
    free = smooth(0, 0.08, np.linspace(0, 1, path.shape[1]))[None, :, None]
    for _ in range(2):
        path = path + skin.off(path) * np.clip(least - skin.far(path), 0, 0.03)[..., None] * free
    return path


def locks(skin, path, where, wide, thick, lean=0.0, tuck=0.0, twist=0.0, outward=None):
    """Makes a lock along every hair: closed all round, with a flat side to the head and a ridge outside, and running
    out into a point at both ends. where says how far along the rings lie, wide and thick are half its width and how
    high its ridge is at every ring; lean moves the ridge sideways (-1 to 1), tuck bends its edges to the head, and
    twist (in degrees) turns it about itself. Which way is outside is found out here, or told by outward."""
    p = along(path, where)
    count, many = p.shape[:2]
    # It begins flat, as if it came out from under the others.
    thick = np.broadcast_to(np.asarray(thick, dtype=float), (count, many)) * np.where(np.arange(many) == 1, 0.55, 1.0)
    wide, thick, lean, tuck, twist = (np.broadcast_to(np.asarray(value, dtype=float), (count, many))[..., None]
        for value in (wide, thick, lean, tuck, np.radians(twist)))
    flow, _, _ = frame(skin, p)
    if outward is None:
        # Evened out along the whole hair, so that a lock turns about itself slowly.
        _, outward, _ = frame(skin, path)
        for _ in range(12):
            outward[:, 1:-1] = unit(outward[:, 1:-1] * 0.5 + (outward[:, 2:] + outward[:, :-2]) * 0.25)
        outward = along_with(path, outward, where)
    out = unit(outward - flow * dot(outward, flow))
    side = np.cross(out, flow)
    out, side = out * np.cos(twist) + side * np.sin(twist), side * np.cos(twist) - out * np.sin(twist)
    one, ridge, other = p + side * wide - out * tuck, p + side * wide * lean + out * thick, p - side * wide - out * tuck
    # The outside and the flat side share no corners, so that the light breaks at the edges of the lock.
    top = sheet(np.stack([one, ridge, other], axis=2), flow)
    flat = sheet(np.stack([other, one], axis=2), flow)
    places, triangles, flow, _ = joined([top, flat])
    each = 3 * (many - 2) + 2, 2 * (many - 2) + 2
    middle = np.concatenate([for_corners(p, across).reshape(-1, 3) for across in (3, 2)])
    assert len(middle) == count * sum(each)
    return places, triangles, flow, middle


def for_corners(values, wide):
    """What is known for every ring of a sheet, for every corner of it. The rings at both ends have one corner only."""
    return np.concatenate([values[:, :1], np.repeat(values[:, 1:-1], wide, axis=1), values[:, -1:]], axis=1)


def sheet(across, flow):
    """Corners in rings, some across and many along, as triangles. The first and the last ring are one corner each.
    Comes back as every part of a hairstyle does: places, triangles, which way the hair runs, and by which place each
    corner is told what it moves with; a ring moves as one."""
    count, rings_, wide = across.shape[:3]
    each = wide * (rings_ - 2) + 2
    ends = lambda r: across[:, r].mean(axis=1, keepdims=True)
    places = np.concatenate([ends(0), across[:, 1:-1].reshape(count, -1, 3), ends(-1)], axis=1)
    middle, flows = for_corners(across.mean(axis=2), wide), for_corners(flow, wide)
    corner = lambda r, j: 1 + (r - 1) * wide + j
    tips = np.array([[0, corner(1, j + 1), corner(1, j)] for j in range(wide - 1)]
        + [[corner(rings_ - 2, j), corner(rings_ - 2, j + 1), each - 1] for j in range(wide - 1)])
    four = np.array([[corner(r, j), corner(r, j + 1), corner(r + 1, j + 1), corner(r + 1, j)]
        for r in range(1, rings_ - 2) for j in range(wide - 1)], dtype=int).reshape(-1, 4)
    # Of the two ways to split four corners the one that bulges outward is taken. With the other one the flat side of
    # a lock that turns about itself comes out through its ridge.
    a, b, c, d = (places[:, four[:, k]] for k in range(4))
    bulges = (dot(a + c - b - d, np.cross(c - a, d - b)) >= 0)[..., 0]
    split = np.where(bulges[..., None, None], four[:, [[0, 1, 2], [0, 2, 3]]], four[:, [[0, 1, 3], [1, 2, 3]]])
    triangles = np.concatenate([np.broadcast_to(tips, (count,) + tips.shape), split.reshape(count, -1, 3)], axis=1)
    triangles = triangles + np.arange(count)[:, None, None] * each
    return places.reshape(-1, 3), triangles.reshape(-1, 3), flows.reshape(-1, 3), middle.reshape(-1, 3)


def joined(parts):
    """Several parts as one."""
    count, triangles = 0, []
    for places, some, _, _ in parts:
        triangles.append(some + count)
        count += len(places)
    return tuple(np.concatenate(triangles if k == 1 else [part[k] for part in parts]) for k in range(4))


def scalp(skin, pole):
    """The scalp as seen from a place on it (pole, a way from the middle of the skull). Comes back as something to ask
    for places on the way from there to the hairline: turn is how far round, 0 to 1, and share how far down, 0 to 1."""
    pole = unit(np.array(pole))
    one = unit(np.cross([1.0, 0, 0], pole))
    other = np.cross(pole, one)
    # In front of the ears the hairline turns back on itself, and there the further edge counts.
    way = unit(np.concatenate([skin.line + (np.roll(skin.line, -1, axis=0) - skin.line) * t
        for t in (0, 0.25, 0.5, 0.75)]) - skin.middle)
    turn_, down = np.arctan2(way @ other, way @ one) / (2 * np.pi) % 1, np.arccos(np.clip(way @ pole, -1, 1))
    slots = np.array([down[np.abs((turn_ - k / 180 + 0.5) % 1 - 0.5) < 0.0045].max(initial=0) for k in range(180)])
    known = np.nonzero(slots)[0]
    slots = np.interp(np.arange(180), known, slots[known], period=180)
    for _ in range(5):
        slots = slots * 0.5 + (np.roll(slots, 1) + np.roll(slots, -1)) * 0.25
    def places(turn, share):
        there = np.interp(turn % 1 * 180, np.arange(180), slots, period=180) * share
        level = one * np.cos(turn * 2 * np.pi)[:, None] + other * np.sin(turn * 2 * np.pi)[:, None]
        return skin.met(pole * np.cos(there)[:, None] + level * np.sin(there)[:, None])
    return places


def cap(skin, high, comb, apart=0.021):
    """The hair underneath, all over the scalp, so that no skin shows between the locks: a net of triangles about so
    far apart, that comes out of the skin at the hairline. high is how far off the skin it lies, one number or told by
    the places, and comb tells which way its hair runs."""
    height = high if callable(high) else lambda at: np.full(len(at), high)
    pole = unit(np.array([0.0, 0.55, 0.83]))
    places = scalp(skin, pole)
    dense = np.linspace(0, 1, 120, endpoint=False)
    rows = max(3, int(round(0.145 / apart)))
    top = skin.met(pole[None])
    rings_, turns, lifts = [top], [np.zeros(1)], [height(top)]
    for r in range(1, rows + 1):
        # The last ring is the hairline itself, a little under the skin, and the one before it lies just inside.
        share = 0.955 * r / (rows - 1) if r < rows else 1.0
        way = places(dense, share)
        count = max(6, int(round(np.linalg.norm(way - np.roll(way, 1, axis=0), axis=1).sum() / apart)))
        turn = (np.arange(count) + 0.5 * (r % 2)) / count
        at = places(turn, share)
        rings_.append(at)
        turns.append(turn)
        lifts.append(np.full(count, -0.0008) if r == rows else height(at) * (1.0 if r < rows - 1 else 0.6))
    first = np.concatenate([[0], np.cumsum([len(ring_) for ring_ in rings_])])
    triangles = []
    for r in range(rows):
        a, b, na, nb = first[r], first[r + 1], len(rings_[r]), len(rings_[r + 1])
        if na == 1:
            triangles += [[a, b + k, b + (k + 1) % nb] for k in range(nb)]
            continue
        # From one ring to the next, whichever has its next corner sooner goes on.
        i = j = 0
        begin = int(np.argmin(np.abs((turns[r + 1] - turns[r][0] + 0.5) % 1 - 0.5)))
        ahead = (turns[r + 1][begin] - turns[r][0] + 0.5) % 1 - 0.5
        after = lambda which, k, n: which[k % n] + k // n
        while i < na or j < nb:
            mine = after(turns[r], i + 1, na) - turns[r][0]
            its = after(turns[r + 1], begin + j + 1, nb) - turns[r + 1][begin] + ahead
            if j >= nb or (i < na and mine <= its):
                triangles.append([a + i % na, b + (begin + j) % nb, a + (i + 1) % na])
                i += 1
            else:
                triangles.append([a + i % na, b + (begin + j) % nb, b + (begin + j + 1) % nb])
                j += 1
    at, lift = np.concatenate(rings_), np.concatenate(lifts)
    out = skin.off(at, ears=False)
    at = at + out * lift[:, None]
    triangles = np.array(triangles)
    a, b, c = (at[triangles[:, k]] for k in range(3))
    if (np.cross(b - a, c - a) * out[triangles[:, 0]]).sum() < 0:
        triangles = triangles[:, ::-1]
    way = comb(at)
    return at, triangles, unit(way - out * dot(way, out)), at


def wear(skin, parts, swing=None, hides=0.014):
    """Puts the parts of a hairstyle together: what moves with what, and which skin is not to be seen any more."""
    places, triangles, _, held = joined(parts)
    middle = np.array([skin.places[face].mean(axis=0) for face in skin.faces])
    on_head = middle[:, 2] > skin.eye - 0.09
    covered = np.zeros(len(skin.faces), bool)
    covered[on_head] = skin.inside(middle[on_head]) > hides
    covered &= ~np.isin(skin.region, EARS)
    return {"places": places, "triangles": triangles, "like": skin.like(held, swing), "hides": covered}


def row(path, least, most, over=0.62, closed=False):
    """Half the width of the locks of a row: as wide as the way straight across to their neighbours, and a little
    over it. closed says that the last one lies beside the first."""
    flow = unit(np.gradient(path, axis=1))
    gap = lambda other: np.linalg.norm(other - path - flow * dot(other - path, flow), axis=-1)
    before, after = gap(np.roll(path, 1, axis=0)), gap(np.roll(path, -1, axis=0))
    if not closed:
        before[0], after[-1] = after[0], before[-1]
    return np.clip((before + after) / 2 * over, least, most)


def ridge(wide, least, most):
    """How high the ridges of falling locks are: less on top of the head, or the outline would look like a saw."""
    return np.clip(wide * 0.45, least, most) * np.interp(np.arange(wide.shape[1]), [1, 3, 5], [0.8, 0.45, 1.0])


DOWN = np.array([0.0, 0.0, -1.0])
# How far from its parting hair is bent round the head, in metres.
OVER = (0.027, 0.050, 0.076)


def falling(skin, goal, start, sideways=2.0, inward=0.0, lower=None):
    """Where hair wants to go that falls from a parting: away from it, round the head to its own place (goal, in
    degrees round from the front) and down. Under the ears it is drawn in to the neck as far as inward says, or it
    makes for a place beside, behind or in front of the shoulders (lower, one place for each)."""
    def pull(at, gone):
        round_ = np.radians(skin.round_of(at))
        way = np.stack([np.cos(round_), np.sin(round_), np.zeros_like(round_)], axis=-1)
        apart = (np.radians(goal) - round_ + np.pi) % (2 * np.pi) - np.pi
        apart = apart * np.linalg.norm((at - skin.middle)[:, :2], axis=-1)
        low = smooth(skin.ear[1][2], skin.ear[0][2] - 0.02, at[:, 2])[:, None]
        away = start * 1.6 * np.exp(-gone / 0.022)[:, None]
        drawn = skin.round_off(at) * [1, 1, 0] * np.reshape(inward, (-1, 1)) * low
        wish = away + DOWN + way * np.clip(apart / 0.035, -1, 1)[:, None] * sideways - drawn
        if lower is not None:
            there = lower - at
            there[:, 2] = np.minimum(there[:, 2], -0.05)
            low = smooth(skin.eye + 0.02, skin.eye - 0.04, at[:, 2])[:, None]
            wish = unit(wish) * (1 - low) + unit(there) * low
        return wish
    return pull


def behind(skin, x, off):
    """Places behind the shoulders at their height, so far to the left, and so far off the back."""
    z = np.full_like(x, skin.eye - 0.14)
    at = np.stack([x, np.full_like(x, 0.20), z], axis=-1)
    for _ in range(30):
        at[:, 1] -= np.clip(skin.far(at), 0, 0.03) * 0.9 * (at[:, 1] > 0.035)
    at[:, 1] = np.maximum(at[:, 1], 0.035) + off
    return at


def parted(skin, x, back, many, crown, high, swirl=25):
    """Roots along a parting from the hairline to the crown, down one side, round its end and up the other side, and
    which way hair leaves it. x is how far to the left it lies. The hair underneath comes with it, since that is
    parted too, and lies so high elsewhere."""
    front = skin.seen(np.degrees(np.arctan2(x, 0.075)), skin.eye + 0.0640)
    end = skin.onto(skin.middle + np.array([x * 0.5, back, 0.08]))
    line = lambda t: skin.onto(front + (end - front) * t[:, None])
    t = np.linspace(0, 1, many)
    turn = np.radians(np.linspace(90, -90, crown + 2)[1:-1])
    ring_ = np.stack([np.sin(turn), np.cos(turn), np.zeros(crown)], axis=1)
    # Round the crown they do not all come out of one spot, and along the parting the two sides take turns.
    apart = np.where(np.arange(crown) % 2 == 1, 0.005, 0.013)[:, None]
    turn = turn + np.radians(swirl)
    left, right = np.array([1.0, 0, 0]), np.array([-1.0, 0, 0])
    other = t + (t > 0) * (t < 1) * 0.5 / (many - 1)
    roots = np.concatenate([line(t) - left * 0.002, end + ring_ * apart, line(other)[::-1] - right * 0.002])
    round_ = np.stack([np.sin(turn), np.cos(turn), np.zeros(crown)], axis=1)
    start = np.concatenate([np.tile(left, (many, 1)), round_, np.tile(right, (many, 1))])

    dense = line(np.linspace(0, 1, 60))
    def beside(at):
        gap = np.linalg.norm(at[:, None] - dense, axis=-1)
        return at - dense[gap.argmin(axis=1)], gap.min(axis=1)
    under = cap(skin, lambda at: 0.0025 + (high - 0.0025) * smooth(0.004, 0.035, beside(at)[1]),
        lambda at: unit(beside(at)[0]) + DOWN * 0.6)
    return skin.onto(roots, 0.001), start, under


def around(skin, turns, inside):
    """Roots all along the hairline, so many degrees round from the front and so far inside it."""
    turns = (np.asarray(turns, dtype=float) + 180) % 360 - 180
    line = skin.seen(turns, np.interp(turns, np.append(skin.round_, 180), np.append(skin.high, skin.high[0])))
    up = skin.onto(skin.middle + np.array([0, 0.01, 0.085])) - line
    off = skin.off(line, ears=False)
    return skin.onto(line + unit(up - off * dot(up, off)) * np.broadcast_to(inside, len(line))[:, None], 0.001)


def later(skin, path, begin, deep=0.008):
    """Lets every hair begin only part of the way along, from under the others."""
    u = np.linspace(0, 1, path.shape[1])[None]
    path = along(path, begin[:, None] + u * (1 - begin[:, None]))
    sunk = (deep * (1 - smooth(0, 0.18, u)) * (begin[:, None] > 0))[..., None]
    return path - skin.off(path) * np.minimum(sunk, np.maximum(skin.far(path) - 0.001, 0)[..., None])


def fine(skin, rng, path, many):
    """Fine hairs along the face, so many on either side, that take the ruler out of the front edge of hair with a
    parting: they go the way of the first lock and of the last one, and come out before them."""
    first = np.repeat(path[[0, -1]], many, axis=0)
    begin = np.tile((np.arange(many) + 0.3) / many, 2) * 0.20 + rng.uniform(0.0, 0.03, many * 2)
    u = np.linspace(0, 1, 13)[None]
    hairs = along(first, begin[:, None] + u * rng.uniform(0.09, 0.16, (many * 2, 1)))
    _, _, across = frame(skin, hairs)
    before = across * np.sign(dot(across, np.array([0, -1.0, -0.4])))
    hairs = hairs + before * (0.004 + rng.uniform(0.005, 0.010, (many * 2, 1)) * smooth(0.0, 0.9, u)
        + rng.uniform(-0.003, 0.003, (many * 2, 1)) * u ** 3)[..., None]
    hairs = hairs - skin.off(hairs) * (np.clip(skin.far(hairs) - 0.0012, 0, 0.02) * smooth(0, 0.7, u) * 0.7)[..., None]
    return locks(skin, clear(skin, hairs, 0.0012), np.array([0, 0.3, 0.68, 1.0]),
        rng.uniform(0.0011, 0.0019, (many * 2, 1)) * [0, 1, 0.8, 0], 0.0011, 0.0, 0.0004)


def full(skin, side, top):
    """How high hair lies that has some body: so much at the sides, so much on the crown, and flat at its parting."""
    def height(at, gone):
        body = side + (top - side) * smooth(skin.top - 0.07, skin.top - 0.005, at[:, 2])
        return 0.0025 + body * smooth(-0.006, 0.05, gone)
    return height


def strays(skin, rng, path, many, cut_at, off=(0.001, 0.006), wide=(0.0016, 0.0032), many_rings=6, much=0.004):
    """Thin loose hairs that keep to nobody's row: they take the way of some of the others, a little further out."""
    pick = rng.choice(len(path), many, replace=many > len(path))
    begin = rng.uniform(0.0, 0.45, many)
    loose = later(skin, path[pick], begin, 0.006)
    _, out, across = frame(skin, loose)
    u = np.linspace(0, 1, loose.shape[1])[None, :, None]
    loose = loose + out * rng.uniform(*off, (many, 1, 1)) * smooth(0.02, 0.4, u)
    loose = loose + across * rng.uniform(-0.009, 0.009, (many, 1, 1)) * smooth(0, 0.7, u)
    loose = sway(skin, cut(loose, cut_at(pick)), rng, much, much * 2)
    where = rings(loose, many_rings, 0.02, 0.03)
    shape = np.concatenate([[0, 0.75], np.ones(many_rings - 4), [0.7, 0]])
    return locks(skin, loose, where, rng.uniform(*wide, (many, 1)) * shape, 0.0016, rng.uniform(-0.5, 0.5, (many, 1)))


def bob(places, faces, region, who):
    """To the jaw, parted at one side, the ends turned in."""
    skin, rng = skin_of(places, faces, region), np.random.default_rng(3)

    def ends(goal):
        """Longer towards the face than at the neck."""
        return skin.eye - 0.106 + 0.014 * smooth(70, 150, np.abs((goal + 180) % 360 - 180))

    # Only the hair at the back is drawn in to the neck. Beside the jaw it would be in its way.
    inward = lambda goal: np.interp(np.abs((goal + 180) % 360 - 180), [75, 135], [0.10, 0.42])
    # Underneath, from just inside the hairline: it closes the gaps and shows at the neck.
    goal = np.linspace(60, 300, 22) + rng.uniform(-3, 3, 22)
    roots = around(skin, goal, 0.022)
    path = grow(skin, roots, skin.off(roots) + DOWN, falling(skin, goal, np.zeros((22, 3)), inward=inward(goal)), 0.24,
        lambda at, gone: 0.002 + 0.004 * smooth(0, 0.03, gone), rest=0)
    path = sway(skin, cut(path, ends(goal) - 0.002 + rng.uniform(-0.007, 0.007, 22)), rng, 0.002, 0.008)
    where = rings(path, 5, 0.012, 0.020)
    wide = row(along(path, where), 0.005, 0.017, 0.7) * [0, 1, 1, 0.75, 0]
    low = locks(skin, path, where, wide, np.clip(wide * 0.35, 0.001, 0.005), rng.uniform(-0.4, 0.4, (22, 1)), 0.001,
        rng.normal(0, 8, (22, 1)))

    # Over it, from the parting. Every other one comes out from under its neighbours.
    roots, start, under = parted(skin, 0.025, 0.045, 13, 15, 0.006)
    many = len(roots)
    goal = np.interp(np.linspace(0, 1, many), [0, 0.30, 0.5, 0.70, 1], [54, 122, 180, 238, 306]) + rng.uniform(-3, 3, many)
    lay = rng.uniform(-0.0015, 0.0045, many)
    body = full(skin, 0.009, 0.010)
    path = grow(skin, roots, start, falling(skin, goal, start, inward=inward(goal)), 0.32,
        lambda at, gone: body(at, gone) + lay * smooth(0.03, 0.10, gone))
    begin = np.where(np.arange(many) % 2 == 1, rng.uniform(0.06, 0.2, many), 0)
    path = later(skin, path, begin * (np.abs(np.arange(many) - many / 2) < many / 2 - 2))
    path = sway(skin, cut(path, ends(goal) + rng.uniform(-0.013, 0.009, many)), rng, 0.0025, 0.009)
    where = rings(path, 8, 0.006, rng.uniform(0.008, 0.027, many), OVER)
    wide = row(along(path, where), 0.004, 0.017, 0.68) * rng.uniform(0.8, 1.15, (many, 1)) * [0, 0.9, 1, 1, 1, 1, 0.78, 0]
    turned = rng.normal(0, 11, (many, 1)) * smooth(0.15, 0.5, where)
    outer = locks(skin, path, where, wide, ridge(wide, 0.0015, 0.007), rng.uniform(-0.5, 0.5, (many, 1)),
        0.0006 + wide ** 2 * 4, turned)

    loose = strays(skin, rng, path, 11, lambda pick: ends(goal[pick]) + rng.uniform(-0.016, 0.016, len(pick)))
    return wear(skin, [under, low, outer, loose, fine(skin, rng, path, 3)],
        lambda at: 0.35 * smooth(-0.03, -0.11, at[:, 2] - skin.eye) * smooth(-0.05, 0.02, at[:, 1]))


def trailing(skin):
    """How long hair moves: at the top with the head, and ever more with the chest down to where it lies on the back.
    What hangs before the shoulders does the same, only sooner, or a nod would push its ends into the chest."""
    def swing(at):
        beside = smooth(0.03, 0.085, np.abs(at[:, 0]))
        back = np.interp((skin.eye - at[:, 2]) / (0.21 - 0.06 * beside), [0, 1], [0, 2])
        front = np.interp(skin.eye - at[:, 2], [0.02, 0.23], [0, 2])
        before = smooth(skin.middle[1] + 0.03, skin.middle[1] - 0.02, at[:, 1])
        return back * (1 - before) + front * before
    return swing


def curtain(skin, rng, goal, x, cut_at, many, crown, side, top, under, length=0.60, front=3, wide=0.092):
    """The hairs of long hair that falls from a parting: most of them behind the shoulders, as wide as the head, and
    the first few of either side before them. Comes back with where each goes, in degrees round the head, which of
    them hang in front, and the hair underneath, so high."""
    roots, start, under = parted(skin, x, 0.045, many, crown, under)
    count = len(roots)
    place = np.linspace(0, 1, count)
    goal = np.interp(place, *goal) + rng.uniform(-2.5, 2.5, count)
    lay = rng.uniform(-0.0015, 0.005, count)
    lower = behind(skin, np.interp(place, [front / count, 0.5, 1 - front / count], [wide, 0, -wide])
        + rng.uniform(-0.004, 0.004, count), 0.012 + lay)
    before = (np.arange(count) < front) | (np.arange(count) >= count - front)
    across = np.where(place < 0.5, 1, -1) * (0.066 + 0.012 * np.minimum(np.arange(count), count - 1 - np.arange(count)))
    hangs = np.stack([across, np.full(count, skin.middle[1] - 0.050), np.full(count, skin.eye - 0.14)], axis=1)
    lower[before] = hangs[before]
    body = full(skin, side, top)
    path = grow(skin, roots, start, falling(skin, goal, start, lower=lower), length,
        lambda at, gone: body(at, gone) + lay * smooth(0.03, 0.10, gone), steps=48)
    begin = np.where(np.arange(count) % 2 == 1, rng.uniform(0.03, 0.10, count), 0)
    path = later(skin, path, begin * (np.abs(np.arange(count) - count / 2) < count / 2 - 2))
    return cut(path, cut_at(goal, before)), goal, before, under


def long(places, faces, region, who):
    """Straight, parted in the middle, down to the shoulder blades."""
    skin, rng = skin_of(places, faces, region), np.random.default_rng(11)

    def ends(goal, before=False):
        """Longest in the middle of the back; the hair beside the face stops at the collarbones."""
        side = np.abs((goal + 180) % 360 - 180)
        return skin.top - 0.415 + 0.03 * smooth(180, 80, side) + 0.09 * before

    goal = np.linspace(82, 278, 18) + rng.uniform(-3, 3, 18)
    roots = around(skin, goal, 0.022)
    lower = behind(skin, np.interp(goal, [82, 180, 278], [0.085, 0, -0.085]), 0.006)
    path = grow(skin, roots, skin.off(roots) * 0.5 + DOWN, falling(skin, goal, np.zeros((18, 3)), lower=lower), 0.42,
        lambda at, gone: 0.002 + 0.004 * smooth(0, 0.03, gone), steps=40, rest=0)
    path = sway(skin, cut(path, ends(goal) + rng.uniform(-0.002, 0.012, 18)), rng, 0.003, 0.008)
    where = rings(path, 7, 0.015, 0.014)
    wide = row(along(path, where), 0.005, 0.016, 0.75) * [0, 1, 1, 1, 1, 0.8, 0]
    low = locks(skin, path, where, wide, np.clip(wide * 0.35, 0.001, 0.005), rng.uniform(-0.4, 0.4, (18, 1)), 0.001,
        rng.normal(0, 8, (18, 1)))

    fan = [0, 0.08, 0.30, 0.5, 0.70, 0.92, 1], [57, 70, 122, 180, 238, 290, 303]
    cut_at = lambda goal, before: ends(goal, before) + rng.uniform(-0.014, 0.012, len(goal)) * (1 + 2.5 * before)
    path, goal, before, under = curtain(skin, rng, fan, 0.004, cut_at, 13, 13, 0.009, 0.009, 0.005)
    many = len(path)
    path = sway(skin, path, rng, 0.0035, 0.008)
    where = rings(path, 10, 0.006, rng.uniform(0.014, 0.035, many) * (1 + before), OVER)
    shape = [0, 0.9, 1, 1, 1, 1, 1, 0.95, 0.7, 0]
    wide = row(along(path, where), 0.004, 0.014, 0.74) * rng.uniform(0.8, 1.2, (many, 1)) * shape
    wide[before] *= np.interp(np.arange(10), [4, 7], [1.0, 1.35])
    outer = locks(skin, path, where, wide, ridge(wide, 0.0015, 0.006), rng.uniform(-0.5, 0.5, (many, 1)),
        0.0006 + wide ** 2 * 4, rng.normal(0, 11, (many, 1)) * smooth(0.12, 0.4, where))
    loose = strays(skin, rng, path, 14, lambda pick: ends(goal[pick], before[pick]) + rng.uniform(-0.02, 0.05, len(pick)),
        many_rings=8)
    return wear(skin, [under, low, outer, loose, fine(skin, rng, path, 6)], trailing(skin))


def waved(skin, path, rng, much, long_, begin=0.10, least=0.003, flat=0.6, apart=0.55):
    """Lays waves into hairs, so many metres from crest to crest and much to either side, from begin metres after the
    root on. Neighbours wave nearly together, as hair does that lies together; apart says how nearly."""
    _, out, across = frame(skin, path)
    many, gone = len(path), reached(path)
    turn = 2 * np.pi * gone / (long_ * rng.uniform(0.92, 1.08, (many, 1)))
    turn = (turn + np.cumsum(rng.normal(0, apart, many))[:, None])[..., None]
    begin = np.broadcast_to(begin, many)[:, None]
    size = np.reshape(much, (-1, 1)) * rng.uniform(0.75, 1.25, (many, 1)) * smooth(begin, begin + 0.09, gone)
    size = size[..., None]
    return clear(skin, path + across * np.sin(turn) * size + out * np.cos(turn) * size * flat, least)


def waves(places, faces, region, who):
    """Long and wavy, with body, parted at the other side."""
    skin, rng = skin_of(places, faces, region), np.random.default_rng(5)

    def ends(goal, before=False):
        side = np.abs((goal + 180) % 360 - 180)
        return skin.top - 0.405 + 0.035 * smooth(180, 80, side) + 0.04 * before

    goal = np.linspace(82, 278, 12) + rng.uniform(-3, 3, 12)
    roots = around(skin, goal, 0.022)
    lower = behind(skin, np.interp(goal, [82, 180, 278], [0.085, 0, -0.085]), 0.007)
    path = grow(skin, roots, skin.off(roots) * 0.5 + DOWN, falling(skin, goal, np.zeros((12, 3)), lower=lower), 0.42,
        lambda at, gone: 0.002 + 0.005 * smooth(0, 0.03, gone), steps=48, rest=0)
    path = waved(skin, cut(path, ends(goal) + rng.uniform(0.02, 0.06, 12)), rng, 0.006, 0.12, 0.03)
    where = rings(path, 7, 0.015, 0.03)
    wide = row(along(path, where), 0.008, 0.022, 0.8) * [0, 1, 1, 1, 1, 0.8, 0]
    low = locks(skin, path, where, wide, np.clip(wide * 0.35, 0.001, 0.006), rng.uniform(-0.4, 0.4, (12, 1)), 0.001,
        rng.normal(0, 8, (12, 1)))

    fan = [0, 0.10, 0.32, 0.5, 0.68, 0.90, 1], [55, 70, 122, 180, 238, 290, 305]
    cut_at = lambda goal, before: ends(goal, before) + rng.uniform(-0.03, 0.03, len(goal))
    path, goal, before, under = curtain(skin, rng, fan, -0.024, cut_at, 9, 10, 0.012, 0.011, 0.007, length=0.62, wide=0.098)
    many = len(path)
    path = waved(skin, path, rng, np.where(before, 0.0105, 0.0145), 0.132, np.where(before, 0.13, 0.06), flat=0.75,
        apart=0.45)
    where = rings(path, 17, 0.006, rng.uniform(0.02, 0.03, many), OVER)
    shape = np.array([0, 0.9] + [1] * 11 + [0.88, 0.60, 0.30, 0]) * np.where(before, 0.8, 1.0)[:, None]
    wide = row(along(path, where), 0.005, 0.021, 0.74) * rng.uniform(0.8, 1.15, (many, 1)) * shape
    outer = locks(skin, path, where, wide, ridge(wide, 0.0012, 0.0085), rng.uniform(-0.5, 0.5, (many, 1)),
        0.0006 + wide ** 2 * 4, rng.normal(0, 12, (many, 1)) * smooth(0.12, 0.4, where))
    loose = strays(skin, rng, path, 6, lambda pick: ends(goal[pick], before[pick]) + rng.uniform(-0.03, 0.06, len(pick)),
        many_rings=9, much=0.008)
    return wear(skin, [under, low, outer, loose, fine(skin, rng, path, 3)], trailing(skin))


def down(skin, rng, turns, way, long_, wide=0.0022, inside=0.0, over=0.002):
    """The short fine hairs along a hairline, that make its edge soft. They begin on top of the hair that is there,
    over off the skin, and end on the skin beyond it."""
    turns = np.asarray(turns) + rng.uniform(-1.5, 1.5, len(turns))
    many = len(turns)
    roots = around(skin, turns, inside + rng.uniform(-0.004, 0.003, many))
    start = way(roots) + rng.normal(0, 0.25, (many, 3))
    path = grow(skin, roots, start, lambda at, gone: way(at), long_ * rng.uniform(0.6, 1.2, many),
        lambda at, gone: np.full(many, 0.001), steps=8)
    path = skin.onto(path, 0.0005 + over * (1 - smooth(0.25, 0.95, np.linspace(0, 1, 9)))[None])
    return locks(skin, path, np.array([0, 0.3, 1.0]), rng.uniform(0.8, 1.4, (many, 1)) * wide * np.array([0, 1, 0]),
        0.0012, 0.0, 0.0004)


def spread(skin, many, least=0.002):
    """About so many roots, evenly over the scalp, as far inside the hairline as least says."""
    def roots(count):
        k = np.arange(int(count)) + 0.5
        high, turn = 1 - 2 * k / len(k), np.pi * (1 + 5 ** 0.5) * k
        way = np.stack([np.sqrt(1 - high ** 2) * np.cos(turn), np.sqrt(1 - high ** 2) * np.sin(turn), high], axis=1)
        at = skin.onto(skin.met(way[high > -0.85]), 0.001)
        return at[skin.inside(at) > least]
    # How much of a whole ball the scalp is shows at the first try.
    return roots(2 * many ** 2 / max(len(roots(2 * many)), 1))


def whorl(skin, swirl=35, side=0.012):
    """How short hair lies: away from a whorl at the back of the crown, turning a little as it leaves it."""
    crown = skin.onto(skin.middle + np.array([side, 0.045, 0.08]))
    def comb(at):
        off = skin.off(at, ears=False)
        way = at - crown
        far = np.linalg.norm(way, axis=-1, keepdims=True)
        way = unit(way - off * dot(way, off) + 1e-9)
        turn = np.radians(swirl) * np.exp(-far / 0.05)
        way = way * np.cos(turn) + np.cross(off, way) * np.sin(turn)
        return unit(way + DOWN * 0.35 * smooth(0.05, 0.12, far))
    return comb


def layered(skin, rng, pole, rows, comb, point=(0.28, 0.42), high=0.5, over=0.70):
    """Short hair cut in layers: rows of locks round the crown, each lying over the one under it. For every row: how
    far down from the crown it begins (0 to 1), how far apart its locks are, how long, how far they come off the head,
    how much they lean their own way, and how many rings they have. point says how much of a lock its end takes,
    high how high its ridge is, for its width, and over how far it reaches over its neighbours."""
    places, parts = scalp(skin, pole), []
    # Neighbours lean the same way, whichever row they are in.
    knots, leans = unit(rng.normal(0, 1, (14, 3))), rng.normal(0, 1, (14, 3))
    for share, apart, long_, lay, much, many_rings in rows:
        dense = places(np.linspace(0, 1, 90, endpoint=False), share)
        many = max(3, int(round(np.linalg.norm(dense - np.roll(dense, 1, axis=0), axis=1).sum() / apart)))
        turn = (np.arange(many) + rng.random() + rng.uniform(-0.28, 0.28, many)) / many
        roots = places(turn, np.clip(share + rng.uniform(-0.05, 0.05, many), 0.01, 0.97))
        near = np.argmax(unit(roots - skin.middle) @ knots.T, axis=1)
        lean = (leans[near] + rng.normal(0, 0.45, (many, 3))) * much
        curl = rng.uniform(-1, 1, (many, 1)) * 0.8
        length, lift = long_ * rng.uniform(0.70, 1.35, many), lay * rng.uniform(0.6, 1.4, many)
        # Long locks come off the head slowly, or the crown would be a pit with peaks round it.
        rise = max(0.022, long_ * 0.38)
        def pull(at, gone):
            way = unit(comb(at) + lean)
            return way + np.cross(skin.off(at), way) * curl * smooth(0.2, 1.0, gone / length)[:, None] + DOWN * 0.25
        path = grow(skin, roots, comb(roots) + lean + skin.off(roots) * min(lay * 60, 0.9), pull, length,
            lambda at, gone: 0.002 + lift * smooth(0, rise, gone), steps=20, rest=0.4)
        # The very ends come off the head a little, or turn in to it.
        u = np.linspace(0, 1, path.shape[1])[None, :, None]
        path = path + skin.off(path) * u ** 3 * rng.uniform(-0.3, 0.8, (many, 1, 1)) * lay
        path = sway(skin, path, rng, 0.0018, 0.005, 0.9)
        # Side by side where they begin, and apart where they end.
        where = rings(path, many_rings, 0.007, length * rng.uniform(*point, many))
        shape = np.array({4: [0, 1.0, 0.72, 0], 5: [0, 1.0, 0.98, 0.70, 0], 6: [0, 1.0, 1.0, 0.88, 0.55, 0]}[many_rings])
        size = row(along(path, where), 0.003, apart * 0.94 * over, over, closed=True)
        size = size * rng.uniform(0.75, 1.2, (many, 1)) * shape
        parts.append(locks(skin, path, where, size, size * high + 0.0004 * (shape > 0), rng.uniform(-0.6, 0.6, (many, 1)),
            0.001, rng.normal(0, 26 * high, (many, 1))))
    return parts


def crop(places, faces, region, who):
    """Very short: close at the sides and the neck, a finger wide on top, combed forward."""
    skin, rng = skin_of(places, faces, region), np.random.default_rng(2)
    comb, crown = whorl(skin), (0.08, 0.46, 0.88)
    under = cap(skin, 0.0032, comb, apart=0.024)
    # Rows of short locks from the neck up, hardly off the head at first and ever more so towards the top.
    tops = layered(skin, rng, crown, [
        (0.85, 0.0146, 0.033, 0.0008, 0.07, 4),
        (0.70, 0.0146, 0.037, 0.0013, 0.10, 4),
        (0.55, 0.0144, 0.038, 0.0025, 0.15, 4),
        (0.39, 0.0140, 0.038, 0.0042, 0.22, 4),
        (0.23, 0.0132, 0.037, 0.0058, 0.28, 4),
        (0.08, 0.0105, 0.034, 0.0062, 0.32, 4)], comb, point=(0.34, 0.50), high=0.30, over=0.62)

    # The edge: short fine hairs all round, longer where they fall over the forehead.
    front = down(skin, rng, np.linspace(-50, 50, 18), lambda at: comb(at) + skin.off(at) * 0.12, 0.026, 0.0030, 0.013,
        0.0045)
    edge = down(skin, rng, np.linspace(58, 302, 24), comb, 0.014, 0.0021, 0.006, 0.0022)
    return wear(skin, [under, *tops, front, edge])


def messy(places, faces, region, who):
    """Short, and slept on: layers that go their own ways, some of it over the forehead."""
    skin, rng = skin_of(places, faces, region), np.random.default_rng(14)
    comb, crown = whorl(skin, 60, -0.014), (-0.10, 0.46, 0.88)
    top = lambda at: smooth(skin.top - 0.115, skin.top - 0.045, at[..., 2])
    under = cap(skin, lambda at: 0.0035 + 0.003 * top(at), comb, apart=0.024)
    tops = layered(skin, rng, crown, [
        (0.88, 0.0148, 0.036, 0.0045, 0.20, 4),
        (0.66, 0.0150, 0.047, 0.0080, 0.26, 4),
        (0.43, 0.0150, 0.055, 0.0110, 0.36, 5),
        (0.21, 0.0125, 0.055, 0.0125, 0.46, 5),
        (0.06, 0.0090, 0.050, 0.0125, 0.50, 5)], comb)

    # Over the forehead, stopping short of the eyes.
    count = 11
    roots = around(skin, np.linspace(-46, 42, count) + rng.uniform(-3, 3, count), rng.uniform(0.010, 0.030, count))
    aim = np.array([0.45, 0, 0]) + rng.normal(0, 0.22, (count, 3))
    path = grow(skin, roots, skin.off(roots) * 0.8 + [0, -1, 0.1], lambda at, gone: np.array([0, -0.35, -1.0]) + aim, 0.11,
        lambda at, gone: 0.003 + 0.011 * smooth(0, 0.02, gone) * smooth(0.09, 0.03, gone), bend=0.72, steps=28, rest=0.2)
    path = sway(skin, cut(path, skin.eye + rng.uniform(0.021, 0.040, count)), rng, 0.003, 0.007, 0.9)
    where = rings(path, 6, 0.007, 0.014)
    fringe = locks(skin, path, where, rng.uniform(0.0048, 0.0085, (count, 1)) * [0, 0.9, 1, 1, 0.62, 0], 0.0035,
        rng.uniform(-0.6, 0.6, (count, 1)), 0.001, rng.normal(0, 10, (count, 1)))
    edge = down(skin, rng, np.concatenate([np.linspace(-78, -62, 4), np.linspace(62, 78, 4), np.linspace(118, 242, 10)]),
        comb, 0.017, 0.002, 0.007, 0.003)
    return wear(skin, [under, *tops, fringe, edge])


def shag(places, faces, region, who):
    """Cut in long layers down to the collar, with a fringe that falls to both sides."""
    skin, rng = skin_of(places, faces, region), np.random.default_rng(36)
    comb, crown = whorl(skin, 25, 0.006), (0.05, 0.46, 0.88)
    under = cap(skin, 0.005, comb, apart=0.024)
    tops = layered(skin, rng, crown, [
        (0.87, 0.0182, 0.070, 0.0045, 0.10, 4),
        (0.66, 0.0192, 0.092, 0.0070, 0.12, 5),
        (0.44, 0.0184, 0.112, 0.0090, 0.14, 5),
        (0.24, 0.0156, 0.128, 0.0100, 0.17, 5),
        (0.09, 0.0115, 0.125, 0.0095, 0.20, 6),
        (0.015, 0.0040, 0.110, 0.0080, 0.25, 6)], comb, point=(0.15, 0.27))

    # The fringe leaves a parting in the middle and falls beside the eyes.
    count = 11
    turns = np.linspace(-46, 47, count) + rng.uniform(-2, 2, count)
    side = np.sign(turns)
    roots = around(skin, turns, rng.uniform(0.012, 0.030, count))
    goal = side * np.interp(np.abs(turns), [0, 46], [56, 80]) + rng.uniform(-4, 4, count)
    path = grow(skin, roots, skin.off(roots) * 0.8 + [0, -0.8, 0.2] + side[:, None] * [0.5, 0, 0],
        falling(skin, goal, np.zeros((count, 3)), sideways=1.7), 0.17,
        lambda at, gone: 0.004 + 0.011 * smooth(0, 0.03, gone), bend=0.72, steps=32, rest=0.2)
    low = skin.eye + 0.020 - 0.060 * smooth(6, 40, np.abs(turns)) + rng.uniform(-0.010, 0.010, count)
    path = sway(skin, cut(path, low), rng, 0.003, 0.006, 0.9)
    fringe = locks(skin, path, rings(path, 6, 0.007, 0.022),
        rng.uniform(0.0048, 0.0082, (count, 1)) * [0, 0.9, 1, 1, 0.62, 0], 0.0035, rng.uniform(-0.6, 0.6, (count, 1)),
        0.001, rng.normal(0, 10, (count, 1)))
    edge = down(skin, rng, np.concatenate([np.linspace(-78, -62, 4), np.linspace(62, 78, 4)]), comb, 0.02, 0.002, 0.007,
        0.003)
    return wear(skin, [under, *tops, fringe, edge])


def ropes(places, faces, region, who):
    """Locs down to the shoulders: ropes as thick as a finger, hanging over each other."""
    skin, rng = skin_of(places, faces, region), np.random.default_rng(17)
    roots = spread(skin, 66, 0.005)
    many = len(roots)
    turns = skin.round_of(roots)
    # Those over the forehead go to its two sides, the others down where they grow.
    aside = np.where(turns >= 0, 1, -1) * np.interp(np.abs(turns), [0, 78], [72, 92])
    goal = np.where(np.abs(turns) < 78, aside, turns) + rng.uniform(-6, 6, many)
    way = np.stack([np.sin(np.radians(goal)), -np.cos(np.radians(goal)), np.zeros(many)], axis=1)
    start = skin.off(roots, ears=False) + way * 0.8
    lay = rng.uniform(-0.003, 0.004, many)
    path = grow(skin, roots, start, falling(skin, goal, np.zeros((many, 3)), sideways=1.6), 0.42,
        lambda at, gone: 0.005 + (np.minimum(gone * 0.16, 0.022) + lay) * smooth(0, 0.03, gone),
        bend=0.7, steps=44, rest=0.3)
    # They are as long as they are, but none reaches the shoulders, or its end would lie on them like a finger.
    low = skin.eye - 0.150 + rng.uniform(-0.022, 0.026, many)
    for k in range(many):
        touches = (path[k, :, 2] < skin.eye - 0.085) & (skin.far(path[k]) < 0.006 + 0.022 + lay[k])
        low[k] = max(low[k], path[k, touches, 2].max(initial=0.0) + rng.uniform(0.002, 0.016))
    path = sway(skin, cut(path, low), rng, 0.005, 0.009, 1.6)
    where = rings(path, 9, 0.006, 0.005)
    wide = rng.uniform(0.0052, 0.0072, (many, 1)) * [0, 0.9, 1, 1.05, 0.95, 1.05, 1, 0.8, 0]
    wide = wide * rng.uniform(0.9, 1.1, (many, 9))
    hanging = locks(skin, path, where, wide, wide * 1.15, rng.uniform(-0.25, 0.25, (many, 1)), wide * 0.55,
        rng.normal(0, 20, (many, 1)))
    under = cap(skin, 0.004, lambda at: skin.round_off(at) + DOWN)
    return wear(skin, [under, hanging])


def curls(skin, rng, foot, out, size, thick, tilt, many, least, most):
    """Curls that come out of a head of hair, go round and go back into it: foot is their middle, out which way is
    outside, size half how wide they are and thick half how thick their hair is. tilt is how steeply they stand: 0 is
    flat on the head, 90 upright. They have so many rings and turn by least to most degrees."""
    count, tilt = len(foot), np.radians(tilt)[:, None]
    one = unit(np.cross(out, rng.normal(0, 1, (count, 3))))
    rise = out * np.sin(tilt) + np.cross(out, one) * np.cos(tilt)
    turn = np.radians(rng.uniform(least, most, (count, 1)) * (np.linspace(0, 1, 33)[None] - 0.5))
    round_ = rise[:, None] * np.cos(turn)[..., None] + one[:, None] * np.sin(turn)[..., None]
    # Not a ring but the turn of a screw, whose ends lie deeper than its middle.
    t = np.linspace(-1, 1, 33)[None, :, None]
    slip = np.cross(rise, one)[:, None] * t * 0.25 - out[:, None] * t ** 4 * 0.5
    path = foot[:, None] + (round_ + slip) * size[:, None, None]
    where = np.broadcast_to(np.linspace(0, 1, many), (count, many))
    shape = np.concatenate([[0, 0.9], np.ones(many - 4), [0.85, 0]])
    outward = unit(round_ * np.sin(tilt)[..., None] + out[:, None] * np.cos(tilt)[..., None])
    return locks(skin, path, where, thick[:, None] * shape, thick[:, None] * 0.9 * shape,
        rng.uniform(-0.3, 0.3, (count, 1)), 0.0, rng.normal(0, 12, (count, 1)), along_with(path, outward, where))


def tufts(skin, rng, foot, out, size, high, floor):
    """Round tufts of curls side by side, with hollows between them: foot is their middle, out which way is outside,
    size half how wide they are and high how far their middle stands over their rim. The hair runs round in them.
    They are open underneath. So that nobody looks in under them from the front, their rims come down near the
    hairline to what lies there, floor off the skin."""
    count = len(foot)
    one = unit(np.cross(out, rng.normal(0, 1, (count, 3))))
    turn = np.arange(6) / 6 * 2 * np.pi + rng.uniform(-0.3, 0.3, (count, 6))
    way = one[:, None] * np.cos(turn)[..., None] + np.cross(out, one)[:, None] * np.sin(turn)[..., None]
    rim = foot[:, None] + way * size[:, None, None] * rng.uniform(0.85, 1.15, (count, 6, 1)) - (out * high[:, None])[:, None]
    under = skin.onto(rim)
    down_ = np.maximum(skin.far(rim, ears=False) - floor(under), 0) * smooth(0.045, 0.020, skin.inside(under))
    rim = rim - skin.off(rim, ears=False) * down_[..., None]
    places = np.concatenate([foot[:, None], rim], axis=1).reshape(-1, 3)
    triangles = np.array([[0, 1 + k, 1 + (k + 1) % 6] for k in range(6)]) + np.arange(count)[:, None, None] * 7
    flow = np.concatenate([one[:, None], np.cross(out[:, None], way) + way * 0.4], axis=1).reshape(-1, 3)
    return places, triangles.reshape(-1, 3), unit(flow), np.repeat(foot, 7, axis=0)


def afro(places, faces, region, who):
    """Tight curls, grown out round."""
    skin, rng = skin_of(places, faces, region), np.random.default_rng(6)
    bumps, sizes = rng.normal(0, 1, (7, 3)), rng.uniform(20, 42, 7)
    out = lambda at: skin.off(at, ears=False)
    def high(at):
        """Fullest on the crown, less at the sides, and close at the neck and the temples. Never quite even."""
        up = unit(at - skin.middle)[..., 2]
        uneven = sum(np.sin((at - skin.middle) @ unit(bump) * size + 9 * bump[0]) for bump, size in zip(bumps, sizes)) / 7
        much = 0.036 + 0.018 * smooth(-0.1, 0.9, up) - 0.015 * smooth(-0.05, -0.65, up) + 0.014 * uneven
        return much * (0.38 + 0.62 * smooth(0, 0.034, skin.inside(at)))

    # Tufts so close that the hair is made of them, and little under them.
    low = lambda at: high(at) - 0.009 * smooth(0, 0.03, skin.inside(at))
    floor = lambda at: low(at) * np.clip(skin.inside(at) / 0.012, 0, 1) - 0.001
    under = cap(skin, low, lambda at: np.cross(out(at), rng.normal(0, 1, at.shape)), apart=0.0200)
    roots = spread(skin, 150, 0.008)
    count = len(roots)
    size = np.minimum(rng.uniform(0.0165, 0.0235, count), skin.inside(roots) + 0.005)
    foot = roots + out(roots) * (high(roots) + rng.uniform(-0.003, 0.004, count))[:, None]
    mass = tufts(skin, rng, foot, unit(out(roots) + rng.normal(0, 0.1, roots.shape)), size,
        size * rng.uniform(0.45, 0.65, count), floor)

    # Curls that stand off here and there.
    roots = spread(skin, 37, 0.010)
    count = len(roots)
    size = rng.uniform(0.0080, 0.0130, count)
    foot = roots + out(roots) * (high(roots) + 0.001)[:, None]
    loose = curls(skin, rng, foot, unit(out(roots) + rng.normal(0, 0.15, roots.shape)), size,
        size * rng.uniform(0.36, 0.50, count), rng.uniform(10, 60, count), 6, 190, 280)

    # Small tufts all along the edge and a few curls at the neck, so that the edge is no line.
    turns = np.concatenate([np.linspace(-70, 70, 27), np.linspace(112, 248, 17)])
    count = len(turns)
    roots = around(skin, turns + rng.uniform(-2, 2, count), rng.uniform(0.003, 0.008, count))
    size = rng.uniform(0.0085, 0.0125, count)
    edge = tufts(skin, rng, roots + out(roots) * rng.uniform(0.003, 0.006, (count, 1)), out(roots), size, size * 0.45, floor)
    roots = around(skin, np.linspace(135, 225, 7) + rng.uniform(-5, 5, 7), rng.uniform(0.000, 0.006, 7))
    size = rng.uniform(0.0065, 0.0095, 7)
    neck = curls(skin, rng, roots + out(roots) * 0.006, out(roots), size, size * 0.45, rng.uniform(10, 50, 7), 5, 170, 240)
    return wear(skin, [under, mass, loose, edge, neck])


STYLES = {
    "crop": crop, "messy": messy, "bob": bob, "long": long, "waves": waves, "afro": afro, "shag": shag,
    "ropes": ropes}
