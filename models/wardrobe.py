"""Clothes for the people of Crowd. Nothing here needs Blender, only numpy.

Every garment in WARDROBE is a function. It takes a body as people.py has it (its places, its faces, the region of every
face) and whose it is, "male" or "female", and gives

  places     the corners of the garment, on the body as it stands
  triangles  three corners each, counter-clockwise seen from outside
  like       for every corner the corner of the body it moves with: it hangs on the same bones
  hides      for every face of the body whether the garment covers it, so that it must not be drawn
  kind       "top", "bottom", "whole" or "shoes"

Clothes are cut out along the faces of the body, wider than the body is, and then fall on it for a second until they lie
still. That takes some ten seconds for each. What belongs on the hips keeps within about 12 millimetres of them, and tops
stay at least 20 away: so every top goes over every bottom.
"""

import heapq

import numpy as np

# The regions of the bodies, as people.py has them. Left comes first.
CHEST, HEAD, PELVIS, BELLY = 1, 17, 18, 19
ARM, FORE, THIGH, SHIN, FOOT = (21, 20), (12, 11), (24, 23), (15, 16), (14, 13)


# The body, as a tailor sees it.


def walls(faces):
    """From every side of every face, as its two corners in the order the face lists them, to the face."""
    out = {}
    for number, face in enumerate(faces):
        for k, corner in enumerate(face):
            out[corner, face[(k + 1) % len(face)]] = number
    return out


def ring(sides, region, one, other):
    """The corners round the seam where two regions meet, in order, with the first region on their left."""
    after = {}
    for (a, b), face in sides.items():
        across = sides.get((b, a))
        if across is not None and region[face] in one and region[across] in other:
            after[a] = b
    out = [min(after)]
    while after[out[-1]] != out[0]:
        out.append(after[out[-1]])
    return out


def onward(faces, sides, ring_, count):
    """The rings that follow one ring on its left, over so many rows of faces. Corners keep their places in the ring."""
    rows = [list(ring_)]
    for _ in range(count):
        here, there = rows[-1], []
        for k, a in enumerate(here):
            face = faces[sides[a, here[(k + 1) % len(here)]]]
            assert len(face) == 4, "the rows of a tube are made of faces with four corners"
            there.append(face[(face.index(a) + 3) % 4])
        rows.append(there)
    return rows


def tube(faces, sides, region, one, other, left, right):
    """A limb or a trunk as a table of corners, row by row along it and column by column round it: so many rows into
    the first region from the seam between the two, and so many into the other. The first region's end comes first."""
    into = onward(faces, sides, ring(sides, region, one, other), left)
    back = onward(faces, sides, ring(sides, region, other, one), right)
    where = [back[0].index(corner) for corner in into[0]]
    return np.array(into[::-1] + [[row[k] for k in where] for row in back[1:]])


def facing(places, faces):
    """Which way the surface looks at every corner."""
    out = np.zeros_like(places)
    for size in (3, 4):
        some = np.array([face for face in faces if len(face) == size], dtype=int).reshape(-1, size)
        flat = np.cross(places[some[:, 1]] - places[some[:, 0]], places[some[:, 2]] - places[some[:, 0]])
        if size == 4:
            flat += np.cross(places[some[:, 2]] - places[some[:, 0]], places[some[:, 3]] - places[some[:, 0]])
        for k in range(size):
            np.add.at(out, some[:, k], flat)
    return out / np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-12)


class Skin:
    """The surface of a body, to ask how far away something is. Small shapes of it are smoothed over."""

    SMOOTH, BESIDE = 0.022, 18

    def __init__(self, places, faces, region, parts):
        looks = facing(places, faces)
        mine = [face for face, of in zip(faces, region) if of in parts]
        corners = np.array(sorted({corner for face in mine for corner in face}))
        middles = np.array([places[face].mean(axis=0) for face in mine])
        across = np.array([looks[face].mean(axis=0) for face in mine])
        self.points = np.concatenate([places[corners], middles])
        self.looks = np.concatenate([looks[corners], across])
        self.looks /= np.linalg.norm(self.looks, axis=1, keepdims=True)
        self.beside = self.nearest(self.points, self.BESIDE)
        self.around, self.ways = self.points[self.beside], self.looks[self.beside]

    def nearest(self, places, count):
        """The points of the skin nearest to every place."""
        out = []
        for some in np.array_split(places, max(1, len(places) // 1500)):
            far = (some ** 2).sum(axis=1)[:, None] + (self.points ** 2).sum(axis=1) - 2 * some @ self.points.T
            out.append(np.argpartition(far, count, axis=1)[:, :count])
        return np.concatenate(out)

    def away(self, places, at=None):
        """How far every place is from the skin, which way is out there, and which point of the skin is nearest. Say
        which one was nearest before, and only its surroundings are searched."""
        if at is None:
            at = self.nearest(places, 1)[:, 0]
        apart = places[:, None] - self.around.take(at, axis=0)
        looks = self.ways.take(at, axis=0)
        far = np.einsum("ijk,ijk->ij", apart, apart)
        close = far.argmin(axis=1)
        rows = np.arange(len(places))
        share = np.exp((far[rows, close][:, None] - far) / self.SMOOTH ** 2)
        share /= share.sum(axis=1, keepdims=True)
        out = np.einsum("ijk,ij->ik", looks, share)
        deep = np.einsum("ijk,ijk,ij->i", apart, looks, share)
        return deep, out / np.linalg.norm(out, axis=1, keepdims=True), self.beside[at, close]


# Cloth.


def finer(faces, corners):
    """Every face as a small one at each of its corners. Gives the faces and, for the new corners, the old ones each lies
    in the middle of: first come the old corners, then the middles of the sides, then the middles of the faces."""
    middle, between, out = {}, [], []
    for face in faces:
        for k, a in enumerate(face):
            b = face[(k + 1) % len(face)]
            if (min(a, b), max(a, b)) not in middle:
                middle[min(a, b), max(a, b)] = corners + len(between)
                between.append([a, b])
    for face in faces:
        centre = corners + len(between)
        between.append(list(face))
        for k, a in enumerate(face):
            b, z = face[(k + 1) % len(face)], face[k - 1]
            out.append([a, middle[min(a, b), max(a, b)], centre, middle[min(a, z), max(a, z)]])
    return out, between


def spread(values, between):
    """What the new corners of finer() get from the old ones."""
    return np.concatenate([values, np.array([values[some].mean(axis=0) for some in between])])


def threads(faces, corners):
    """What holds cloth together: the sides of its faces, the lines across them, and stiffer lines two corners long
    that keep it from folding sharply."""
    sides, across, round_ = set(), set(), [[] for _ in range(corners)]
    for face in faces:
        for k, a in enumerate(face):
            b = face[(k + 1) % len(face)]
            sides.add((min(a, b), max(a, b)))
            round_[a].append((b, face[k - 1]))
        if len(face) == 4:
            across |= {(min(face[0], face[2]), max(face[0], face[2])), (min(face[1], face[3]), max(face[1], face[3]))}
    long_ = set()
    for a, pairs in enumerate(round_):
        after = dict(pairs)
        if len(after) != 4 or len(set(after) | set(after.values())) != 4:
            # On an edge of the cloth the two sides that run along it still follow each other.
            ends = sorted(set(after) ^ set(after.values()))
            if len(ends) == 2:
                long_.add(tuple(ends))
            continue
        b = next(iter(after))
        c = after[b]
        for one, other in ((b, after[c]), (c, after[after[c]])):
            long_.add((min(one, other), max(one, other)))
    return np.array(sorted(sides)), np.array(sorted(across)), np.array(sorted(long_ - sides - across))


def lots(lines, corners):
    """Sorts lines into lots in which no corner comes twice, so that a whole lot can be pulled at the same time."""
    taken, lot = [0] * corners, np.zeros(len(lines), dtype=int)
    for number, (a, b) in enumerate(lines.tolist()):
        used = taken[a] | taken[b]
        free = ~used & (used + 1)
        lot[number] = free.bit_length() - 1
        taken[a] |= free
        taken[b] |= free
    return [np.flatnonzero(lot == k) for k in range(lot.max() + 1)]


def drape(start, faces, shape, skin, gap, wind, press, grip, held, edges, weight, stiff, sides=None):
    """Lets cloth fall over a body for a second, until it lies still. It begins at one place and wants the lengths it has
    in its own shape; every corner keeps at least its gap from the skin and slides over it the less, the more it grips.
    In the first part of the time wind blows, and the cloth is pressed against the body: then cloth that is too wide lies
    in folds, instead of standing off like a barrel. Cloth with a side, 1 or -1, never crosses the middle of the body:
    that keeps the two legs of trousers apart."""
    kinds = threads(faces, len(start))
    lines = np.concatenate(kinds)
    pull = np.concatenate([np.full(len(kind), how) for kind, how in zip(kinds, (1.0, 0.45, stiff))])
    # A hem is sewn double: for a few faces up from every edge the cloth bends less, and the edge itself is heavier.
    heavy, sewn = np.ones(len(start)), np.zeros(len(start))
    for line in edges:
        heavy[line], sewn[line] = 2.0, 1.0
    near = beside(faces, len(start))
    for much in (1.0, 0.8, 0.5, 0.25):
        for corner in np.flatnonzero(sewn >= much):
            for other in near[corner]:
                sewn[other] = max(sewn[other], much)
    long_ = np.arange(len(lines)) >= len(kinds[0]) + len(kinds[1])
    pull[long_] += (max(0.45, stiff) - stiff) * np.minimum(sewn[lines[long_, 0]], sewn[lines[long_, 1]])
    length = np.linalg.norm(shape[lines[:, 0]] - shape[lines[:, 1]], axis=1)
    free = np.ones(len(start))
    free[list(held)] = 0.0
    groups = []
    for some in lots(lines, len(start)):
        a, b = lines[some].T
        both = np.maximum(free[a] + free[b], 1e-9)
        groups.append((a, b, length[some], pull[some] * free[a] / both, pull[some] * free[b] / both))
    step = 1 / 400
    # One row for each direction: numpy is much faster that way round.
    places, speed = start.T.copy(), np.zeros(start.T.shape)
    x, y, z = places
    deep, out, at = skin.away(start)
    out = out.T
    floor = (places * out).sum(axis=0) - deep + gap
    turns = 400
    left, right = (np.flatnonzero(sides == way) for way in (1, -1)) if sides is not None else ((), ())
    for turn in range(turns):
        speed[2] -= weight * step * heavy
        if turn < turns * 0.4:
            speed[:2] -= press * step * out[:2]
            speed += wind.T * step
        speed *= 1 - 2.5 * step
        before = places.copy()
        places += speed * step * free
        for a, b, rest, one, other in groups:
            ax, ay, az, bx, by, bz = x.take(a), y.take(a), z.take(a), x.take(b), y.take(b), z.take(b)
            dx, dy, dz = ax - bx, ay - by, az - bz
            much = 1 - rest / np.sqrt(dx * dx + dy * dy + dz * dz + 1e-12)
            here, there = much * one, much * other
            x[a], y[a], z[a] = ax - dx * here, ay - dy * here, az - dz * here
            x[b], y[b], z[b] = bx + dx * there, by + dy * there, bz + dz * there
        if turn % 6 == 0:
            deep, out, at = skin.away(places.T, at)
            out = out.T
            floor = (places * out).sum(axis=0) - deep + gap
        inside = np.flatnonzero(((places * out).sum(axis=0) < floor) & (free > 0))
        look = out[:, inside]
        there = places[:, inside]
        there = there + look * (floor[inside] - (there * look).sum(axis=0))
        slide = there - before[:, inside]
        places[:, inside] = there - grip[inside] * (slide - look * (slide * look).sum(axis=0))
        if sides is not None:
            x[left], x[right] = np.maximum(x[left], 0.003), np.minimum(x[right], -0.003)
        speed = (places - before) / step
    return places.T.copy()


def fewer(places, triangles, count, worth, most=0.055):
    """Takes corners out of cloth, always the one that will be missed least, until only so many triangles are left. All
    the others stay where they are, so folds keep their corners and flat cloth loses them. Every corner is worth
    something: it stays the longer the more that is. No side may grow longer than most."""
    points, corners_ = places.tolist(), [tuple(t) for t in np.asarray(triangles).tolist()]
    round_ = [set() for _ in points]
    for number, face in enumerate(corners_):
        for corner in face:
            round_[corner].add(number)
    # For every corner the planes of its faces, added up so that they give the squared distance of any place from them.
    a, b, c = (places[np.asarray(triangles)[:, k]] for k in range(3))
    flat = np.cross(b - a, c - a)
    size = np.linalg.norm(flat, axis=1, keepdims=True)
    planes = [np.column_stack([flat / np.maximum(size, 1e-12), np.zeros(len(flat))])]
    planes[0][:, 3] = -(planes[0][:, :3] * a).sum(axis=1)
    much, whose = [size[:, 0] / 2], [np.asarray(triangles)]
    # An open edge stays where it is: it gets planes that stand on it.
    of = {(face[k], face[(k + 1) % 3]): number for number, face in enumerate(corners_) for k in range(3)}
    open_ = [(one, two, number) for (one, two), number in of.items() if (two, one) not in of]
    edge = {corner for one, two, _ in open_ for corner in (one, two)}
    if open_:
        one, two, number = np.array(open_).T
        along = places[two] - places[one]
        stand = np.cross(along, planes[0][number, :3])
        stand /= np.maximum(np.linalg.norm(stand, axis=1, keepdims=True), 1e-12)
        planes.append(np.column_stack([stand, -(stand * places[one]).sum(axis=1)]))
        much.append((along ** 2).sum(axis=1) * 3)
        whose.append(np.column_stack([one, two, two]))
    sums = np.zeros((len(points), 4, 4))
    for plane, heavy, mine in zip(planes, much, whose):
        square = plane[:, :, None] * plane[:, None, :] * heavy[:, None, None]
        for k in range(3):
            np.add.at(sums, mine[:, k], square / (2 if mine is whose[-1] and len(whose) > 1 and k else 1))
    x, y = np.triu_indices(4)
    sums = [tuple(row) for row in (sums[:, x, y] * np.where(x == y, 1.0, 2.0)).tolist()]
    worth = np.asarray(worth, dtype=float).tolist()

    def price(one, two):
        """What it costs to move the first corner onto the second."""
        x, y, z = points[two]
        p, q = sums[one], sums[two]
        xx, xy, xz, x_, yy, yz, y_, zz, z_, w = [m + n for m, n in zip(p, q)]
        u, v, w_ = points[one]
        far = (x - u) ** 2 + (y - v) ** 2 + (z - w_) ** 2
        off = xx * x * x + xy * x * y + xz * x * z + x_ * x + yy * y * y + yz * y * z + y_ * y + zz * z * z + z_ * z + w
        return (max(off, 0.0) + 1e-9 * far) * worth[one]

    def across(p, q, r):
        """Which way a triangle looks, as long as twice its size, and its three sides squared and added up."""
        ux, uy, uz, vx, vy, vz = q[0] - p[0], q[1] - p[1], q[2] - p[2], r[0] - p[0], r[1] - p[1], r[2] - p[2]
        wx, wy, wz = r[0] - q[0], r[1] - q[1], r[2] - q[2]
        sides = ux * ux + uy * uy + uz * uz + vx * vx + vy * vy + vz * vz + wx * wx + wy * wy + wz * wz
        return uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx, sides

    def may(one, two):
        """Whether that leaves the cloth whole: no hole, no fold turned over, no thin splinter, no long side."""
        shared = round_[one] & round_[two]
        if len(shared) not in (1, 2) or (one in edge and len(shared) != 1):
            return False
        beside_one = {corner for number in round_[one] for corner in corners_[number]}
        beside_two = {corner for number in round_[two] for corner in corners_[number]}
        if len(beside_one & beside_two) != 2 + len(shared):
            return False
        here, there = points[one], points[two]
        for number in round_[one] - shared:
            old = [points[corner] for corner in corners_[number]]
            new = [there if corner == one else points[corner] for corner in corners_[number]]
            ax, ay, az, _ = across(*old)
            bx, by, bz, round_about = across(*new)
            big, small = (bx * bx + by * by + bz * bz) ** 0.5, (ax * ax + ay * ay + az * az) ** 0.5
            if ax * bx + ay * by + az * bz < 0.3 * big * small or big * 3.46 < 0.15 * round_about:
                return False
        for corner in beside_one - {one, two}:
            p = points[corner]
            if (p[0] - there[0]) ** 2 + (p[1] - there[1]) ** 2 + (p[2] - there[2]) ** 2 > most * most:
                return False
        return True

    left, stamp = len(corners_), [0] * len(points)
    while left > count:
        todo = [(price(one, two), one, two, stamp[one], stamp[two])
                for face in corners_ if face for one in face for two in face if one != two]
        heapq.heapify(todo)
        before = left
        while todo and left > count:
            _, one, two, when, then = heapq.heappop(todo)
            if stamp[one] != when or stamp[two] != then or not round_[one] or not may(one, two):
                continue
            for number in round_[one] & round_[two]:
                for corner in corners_[number]:
                    if corner != one:
                        round_[corner].discard(number)
                corners_[number] = ()
                left -= 1
            for number in round_[one]:
                if corners_[number]:
                    corners_[number] = tuple(two if corner == one else corner for corner in corners_[number])
                    round_[two].add(number)
            round_[one] = set()
            sums[two] = tuple(m + n for m, n in zip(sums[one], sums[two]))
            stamp[one] += 1
            stamp[two] += 1
            for corner in {corner for number in round_[two] for corner in corners_[number]} - {two}:
                heapq.heappush(todo, (price(two, corner), two, corner, stamp[two], stamp[corner]))
                heapq.heappush(todo, (price(corner, two), corner, two, stamp[corner], stamp[two]))
        most *= 1.25
        if left == before and most > 0.5:
            break
    keep = np.array(sorted({corner for face in corners_ for corner in face}))
    new = {corner: k for k, corner in enumerate(keep.tolist())}
    return keep, np.array([[new[corner] for corner in face] for face in corners_ if face])


# Cutting and sewing.


class Body:
    """A body and everything a tailor measures on it."""

    def __init__(self, places, faces, region, who):
        self.places, self.faces, self.region, self.who = np.asarray(places, dtype=float), faces, np.asarray(region), who
        self.sides = walls(faces)
        self.looks = facing(self.places, faces)
        rows = lambda one, other, left, right: tube(faces, self.sides, region, one, other, left, right)
        # Tables of corners: the trunk from the hips up to the chest, the neck from the throat out over the shoulders,
        # the arms from the wrist up to the armpit, the legs from the ankle up to the crotch.
        self.trunk = rows((BELLY,), (CHEST,), 9, 4)
        self.neck = rows((HEAD,), (CHEST,), 7, 3)
        self.arms = [rows((FORE[side],), (ARM[side],), 13, 11) for side in (0, 1)]
        self.legs = [rows((SHIN[side],), THIGH, 17, 11) for side in (0, 1)]
        self.skin = Skin(self.places, faces, region, (CHEST, BELLY, PELVIS, *ARM, *FORE, *THIGH, *SHIN, *FOOT))

    def strip(self, rows):
        """The faces that lie between rings that follow each other."""
        out = set()
        for one, other in zip(rows, rows[1:]):
            for k, a in enumerate(one):
                b = one[(k + 1) % len(one)]
                both = self.sides.get((a, b)), self.sides.get((b, a))
                out |= {face for face in both if face is not None and other[k] in self.faces[face]}
        return out

    def patch(self, regions, without, start):
        """All faces of some regions that hang together with one corner, without some others."""
        may = set(np.flatnonzero(np.isin(self.region, regions)).tolist()) - without
        todo = [face for face in may if start in self.faces[face]]
        out = set(todo)
        while todo:
            face = self.faces[todo.pop()]
            for k, a in enumerate(face):
                across = self.sides.get((face[(k + 1) % len(face)], a))
                if across in may and across not in out:
                    out.add(across)
                    todo.append(across)
        return out

    def near(self, chosen, rows):
        """Some faces and so many rows of faces round them."""
        out = set(chosen)
        for _ in range(rows):
            out |= {face for number in out for a, b in self.around(number) if (face := self.sides.get((b, a))) is not None}
        return out

    def around(self, number):
        """The sides of a face."""
        face = self.faces[number]
        return [(a, face[(k + 1) % len(face)]) for k, a in enumerate(face)]

    def corners(self, *regions):
        """All corners of some regions."""
        return np.array(sorted({corner for face, of in zip(self.faces, self.region) if of in regions for corner in face}))


_bodies = {}


def measured(places, faces, region, who):
    """The same body is measured once, however many clothes are made for it."""
    mark = (who, len(faces), float(np.asarray(places).sum()))
    if mark not in _bodies:
        _bodies.clear()
        _bodies[mark] = Body(places, faces, region, who)
    return _bodies[mark]


class Cloth:
    """A piece of cloth cut out along the faces of the body. Every corner remembers the corner of the body it came from.
    It may also be cut along a line drawn over the body, given as a value for every corner that is above 0 inside: then
    the corners along the cut are moved over the skin until they lie on that line."""

    def __init__(self, body, chosen, inside=None):
        if inside is not None:
            chosen = largest(body, {number for number in chosen if inside[body.faces[number]].mean() > 0})
        chosen = sorted(chosen)
        self.like = np.array(sorted({corner for number in chosen for corner in body.faces[number]}))
        self.at = {corner: k for k, corner in enumerate(self.like.tolist())}
        self.faces = [[self.at[corner] for corner in body.faces[number]] for number in chosen]
        self.chosen = chosen
        self.borders = borders(self.faces)
        self.skin = body.places[self.like].copy()
        if inside is not None:
            near = beside(body.faces, len(body.places))
            edge = sorted({corner for line in self.borders for corner in line})
            for corner in edge:
                here = int(self.like[corner])
                # Which way the value grows, along the skin.
                steps = body.places[near[here]] - body.places[here]
                steps = np.vstack([steps, body.looks[here] * 0.02])
                grows = np.linalg.lstsq(steps, np.append(inside[near[here]] - inside[here], 0.0), rcond=None)[0]
                move = -inside[here] * grows / max(grows @ grows, 1e-9)
                far = np.linalg.norm(move)
                if far < 0.05:
                    self.skin[corner] += move * min(1.0, 0.022 / max(far, 1e-9))
            # The rows behind the cut make room, and what was moved takes the bones of the skin it lies on now.
            soft = Soften(self.faces, len(self.like), self.borders)
            loose = np.zeros(len(self.like))
            loose[edge] = 1.0
            for _ in range(3):
                loose = np.maximum(loose, 0.6 * loose[soft.table].max(axis=1))
            loose[loose < 0.2] = 0.0
            for _ in range(6):
                self.skin += (soft(self.skin, 1) - self.skin) * loose[:, None]
            moved = np.flatnonzero(loose)
            may = np.array(sorted({corner for number in body.near(chosen, 2) for corner in body.faces[number]}))
            self.like[moved] = nearest(self.skin[moved], body, may)

    def row(self, corners):
        """Some corners of the body, as corners of the cloth."""
        return np.array([self.at[int(corner)] for corner in corners])

    def edge_at(self, corners):
        """The open edge that lies along some corners of the body."""
        there = set(corners.tolist())
        return np.array(next(line for line in self.borders if set(self.like[line].tolist()) == there))

    def row_near(self, places):
        """The corners of the cloth that were cut nearest to some places."""
        return np.array([((self.skin - place) ** 2).sum(axis=1).argmin() for place in places])

    def longer(self, line, rows, likes):
        """Sews more rows of cloth to an open edge: where they lie, and with which corners of the body they move."""
        for places, like in zip(rows, likes):
            new = np.arange(len(line)) + len(self.like)
            self.skin, self.like = np.concatenate([self.skin, places]), np.concatenate([self.like, like])
            for k in range(len(line)):
                n = (k + 1) % len(line)
                self.faces.append([int(line[n]), int(line[k]), int(new[k]), int(new[n])])
            line = new
        self.borders = borders(self.faces)
        return line


def largest(body, chosen):
    """The largest piece of some faces that hangs together."""
    rest, best = set(chosen), set()
    while rest:
        todo = [rest.pop()]
        piece = set(todo)
        while todo:
            face = body.faces[todo.pop()]
            for k, a in enumerate(face):
                across = body.sides.get((face[(k + 1) % len(face)], a))
                if across in rest:
                    rest.discard(across)
                    piece.add(across)
                    todo.append(across)
        best = max(best, piece, key=len)
    return best


def borders(faces):
    """The open edges of a piece of cloth, each as the corners along it in order, with the cloth on their left."""
    there = {(a, face[(k + 1) % len(face)]) for face in faces for k, a in enumerate(face)}
    after = {a: b for a, b in there if (b, a) not in there}
    out = []
    while after:
        line = [min(after)]
        while after[line[-1]] != line[0]:
            line.append(after.pop(line[-1]))
        after.pop(line[-1])
        out.append(line)
    return out


def beside(faces, corners):
    """The corners next to every corner, along the sides of the faces."""
    out = [set() for _ in range(corners)]
    for face in faces:
        for k, a in enumerate(face):
            b = face[(k + 1) % len(face)]
            out[a].add(b)
            out[b].add(a)
    return [sorted(some) for some in out]


class Soften:
    """Evens values out over a piece of cloth. An edge is evened out along itself, so that it does not shrink."""

    def __init__(self, faces, corners, edges):
        near = beside(faces, corners)
        for line in edges:
            for k, corner in enumerate(line):
                near[corner] = [line[k - 1], line[(k + 1) % len(line)]]
        most = max(len(some) for some in near)
        self.table = np.array([some + [some[0]] * (most - len(some)) for some in near])
        share = np.array([[1.0] * len(some) + [0.0] * (most - len(some)) for some in near])
        self.share = share / share.sum(axis=1, keepdims=True)

    def __call__(self, values, turns, much=0.5):
        for _ in range(turns):
            values = values + much * (np.einsum("ij,ij...->i...", self.share, values[self.table]) - values)
        return values


def level(places, faces, height):
    """The points where the sides of some faces cross a height."""
    lines = np.array(sorted({(min(a, b), max(a, b)) for face in faces for a, b in zip(face, face[1:] + face[:1])}))
    low, high = places[lines[:, 0]], places[lines[:, 1]]
    over = (low[:, 2] - height) * (high[:, 2] - height) < 0
    low, high = low[over], high[over]
    return low + (high - low) * ((height - low[:, 2]) / (high[:, 2] - low[:, 2]))[:, None]


TURNS = np.linspace(0, 2 * np.pi, 180, endpoint=False)
WAYS = np.stack([np.cos(TURNS), np.sin(TURNS)], axis=1)


def outline(points):
    """How far the outline round some points reaches from the middle, in each of the WAYS. Hollows are bridged."""
    far = (points @ WAYS.T).max(axis=0)
    slant = WAYS @ WAYS.T
    return np.where(slant > 0.15, far[None, :] / np.maximum(slant, 0.15), 9.0).min(axis=1)


def girth(reach):
    """How long an outline is all the way round."""
    line = WAYS * reach[..., None]
    return np.linalg.norm(np.roll(line, -1, axis=-2) - line, axis=-1).sum(axis=-1)


def smooth(low, high, value):
    """0 below, 1 above, and gently from one to the other."""
    t = np.clip((value - low) / (high - low), 0, 1)
    return t * t * (3 - 2 * t)


class Hang:
    """How cloth hangs round the trunk: it goes round hollows instead of into them, and from every height it falls
    nearly straight down instead of following the body back in."""

    def __init__(self, body, low, high, loose, slope):
        """Between which heights, how far from the skin (a number, or one for every height), and how fast it may follow
        the body back in."""
        may = (CHEST, BELLY, PELVIS, *THIGH, *SHIN)
        trunk = [face for face, of in zip(body.faces, body.region) if of in may and body.places[face][:, 2].max() < high + 0.1]
        self.low, self.step = low, 0.01
        self.middle = np.array([0.0, -0.02])
        heights = np.arange(low, high, self.step)
        loose = loose(heights) if callable(loose) else np.full(len(heights), loose)
        self.reach = np.stack([outline(level(body.places, trunk, height)[:, :2] - self.middle) for height in heights])
        self.reach += loose[:, None]
        for k in range(len(heights) - 2, -1, -1):
            self.reach[k] = np.maximum(self.reach[k], self.reach[k + 1] - slope * self.step)
        self.round = girth(self.reach)

    def __call__(self, places, round_=None):
        """Places pushed out to where the cloth hangs, or as far out as makes it so long all the way round."""
        flat = places[:, :2] - self.middle
        turn = np.arctan2(flat[:, 1], flat[:, 0]) % (2 * np.pi) / (2 * np.pi) * len(WAYS)
        row = np.clip((places[:, 2] - self.low) / self.step, 0, len(self.reach) - 1.001)
        reach = self.reach if round_ is None else self.reach + np.maximum((round_ - self.round) / (2 * np.pi), 0)[:, None]
        r, c = row.astype(int), turn.astype(int) % len(WAYS)
        f, g, d = row - r, turn - np.floor(turn), (c + 1) % len(WAYS)
        far = (reach[r, c] * (1 - g) + reach[r, d] * g) * (1 - f) + (reach[r + 1, c] * (1 - g) + reach[r + 1, d] * g) * f
        way = flat / np.maximum(np.linalg.norm(flat, axis=1, keepdims=True), 1e-9)
        return np.column_stack([self.middle + way * far[:, None], places[:, 2]])


def turned_in(places, faces, like, lines, thick=0.005, deep=0.022, shut=None):
    """Gives the open edges some thickness: there the cloth turns inwards and goes back up a little, always the same
    small way behind itself. Where cloth lies close to the body its edge may be shut instead, so that nobody sees what
    is behind it: say with which corners it is, and where on the skin those end and what they move with there."""
    looks = facing(places, faces)
    near = beside(faces, len(places))
    all_places, all_like, faces = [places], [like], list(faces)
    count = len(places)
    for line in lines:
        there = places[line]
        along = np.roll(there, -1, axis=0) - np.roll(there, 1, axis=0)
        along /= np.maximum(np.linalg.norm(along, axis=1, keepdims=True), 1e-9)
        out = looks[line] - along * (looks[line] * along).sum(axis=1, keepdims=True)
        out /= np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-9)
        edge, behind = set(line), []
        for corner, way in zip(line, along):
            # The next corner into the cloth: the one that leaves the edge most squarely.
            inner = [k for k in near[corner] if k not in edge] or [corner]
            steps = [places[k] - places[corner] for k in inner]
            slant = [abs(step @ way) / max(np.linalg.norm(step), 1e-9) for step in steps]
            behind.append(inner[int(np.argmin(slant))])
        # It ends right behind that corner and moves with it, so it can never come through the cloth in front of it.
        # Only where that corner is far away it ends sooner, and moves with the edge.
        up = places[behind] - there
        long_ = np.linalg.norm(up, axis=1)
        far = long_ > 0.035
        up *= np.where(far, deep / np.maximum(long_, 1e-9), 1.0)[:, None]
        end, moves = there + up - looks[behind] * thick, np.where(far, like[line], like[behind])
        if shut is not None:
            on = shut[0][line]
            end, moves = np.where(on[:, None], shut[1][line], end), np.where(on, shut[2][line], moves)
        all_places += [there - out * thick, end]
        all_like += [like[line], moves]
        size = len(line)
        one, two = count, count + size
        for k in range(size):
            n = (k + 1) % size
            faces += [[line[n], line[k], one + k, one + n], [one + n, one + k, two + k, two + n]]
        count += 2 * size
    return np.concatenate(all_places), faces, np.concatenate(all_like)


def close_to(places, spots, near, far):
    """1 for places near one of some spots, 0 for those far from all of them."""
    out = np.zeros(len(places))
    for some in np.array_split(np.arange(len(places)), max(1, len(places) // 1000)):
        out[some] = 1 - smooth(near, far, np.sqrt(((places[some][:, None] - spots[None]) ** 2).sum(axis=2).min(axis=1)))
    return out


def nearest(places, body, may):
    """The corner of the body nearest to every place, out of some."""
    return may[((places[:, None] - body.places[may][None]) ** 2).sum(axis=2).argmin(axis=1)]


def finished(body, cloth, places, small, middles, moves, kind, count, margins, joints=None, thick=0.005, seen_too=(), shut=None):
    """From cloth that lies still to a garment: with fewer triangles, and with its edges turned in. It takes the faces
    settle() gives, with which corners of the body the cloth moves, how many triangles may stay, how wide a margin of
    skin is seen inside each edge, where the body bends most, how thick the edges are, which faces of the body are seen
    as well, and which places on the skin have an edge that is shut."""
    # The corners in between take the bones of the lower one of those they lie between: always the same way, so that
    # rows of them stay even when they bend.
    low = cloth.skin[:, 2] + np.arange(len(cloth.skin)) * 1e-7
    moves = np.concatenate([moves, moves[[min(some, key=low.__getitem__) for some in middles]]])
    # Where the body bends most, only corners with bones of their own will do.
    bends = close_to(spread(cloth.skin, middles), joints, 0.07, 0.15) if joints is not None else np.zeros(len(places))
    between = np.arange(len(places)) >= len(cloth.like)
    keep, triangles = fewer(places, three(small), count, np.where(between, 1 - 0.97 * bends, 1 + 3 * bends))
    triangles = triangles.tolist()
    places, moves, own = places[keep], moves[keep], spread(cloth.skin, middles)[keep]
    if shut is not None:
        # Which edges are shut is decided on the skin the cloth was cut from.
        on = shut(own)
        deep, out, _ = body.skin.away(places)
        may = np.unique(np.concatenate([body.faces[number] for number in body.near(cloth.chosen, 1)]))
        end = places - out * (deep - 0.001)[:, None]
        shut = on, end, nearest(end, body, may)
    places, faces, moves = turned_in(places, triangles, moves, borders(triangles), thick, shut=shut)
    hides = covered(body, cloth, margins, seen_too)
    return {"places": places, "triangles": three(faces), "like": moves, "hides": hides, "kind": kind}


def past_the_armpits(body, like, looks, even, ribs=0.10, arm=0.03):
    """Which corners of the body cloth moves with near the armpits. The skin there hangs half on the chest and half on
    the arm: cloth that did the same would shrink into the shoulder when the arm goes up. So the cloth of a sleeve
    moves with skin a little further down the arm, and the cloth of the trunk with skin further down the ribs. Right in
    the armpit cloth belongs to the side it covers, which shows in the way it looks, not to the one it was cut from."""
    like = like.copy()
    part = np.full(len(body.places), -1)
    for face, of in zip(body.faces, body.region):
        if of in (CHEST, BELLY, *ARM, *FORE):
            part[face] = np.maximum(part[face], 1 if of in (*ARM, *FORE) else 0)
    for side in (0, 1):
        seam = np.array(ring(body.sides, body.region, (CHEST,), (ARM[side],)))
        low = body.places[seam]
        crease = low[low[:, 2] < low[:, 2].min() + 0.035]
        line = body.places[body.arms[side]].mean(axis=1)
        down_arm = (line[13] - line[24]) / np.linalg.norm(line[13] - line[24])
        here = body.places[like]
        far = np.linalg.norm(here[:, None] - crease[None], axis=2).min(axis=1)
        # Decided for whole stretches of cloth, never for a corner on its own: that one would be torn out of the rest.
        close = 1 - smooth(0.02, 0.075, far)
        sleeve = even((part[like] * 2.0 - 1) * (1 - close) - 2.5 * looks[:, 0] * (1 - 2 * side) * close, 4) > 0
        for which, way, shift in ((1, down_arm, arm), (0, np.array([0, 0, -1.0]), ribs)):
            reach = 2.2 * shift
            some = np.flatnonzero((far < reach) & (sleeve == which) & (here[:, 0] * (1 - 2 * side) > 0))
            # Only cloth that looks sideways: the front and the back may blend into the shoulder as the skin does.
            much = shift * (1 - smooth(0, reach, far[some])) * smooth(0.25, 0.75, np.abs(looks[some, 0]))
            to = here[some] + way * much[:, None]
            may = np.flatnonzero((part == which) & (body.places[:, 0] * (1 - 2 * side) > 0))
            like[some] = nearest(to, body, may)
    return like


def three(faces):
    """Faces as triangles, the ones with four corners as two each."""
    return np.array([[face[0], face[k], face[k + 1]] for face in faces for k in range(1, len(face) - 1)])


def reaching(body, chosen, corners, margins):
    """Which corners of some faces lie within a margin of some of them, along the skin. Every one may have its own
    margin; below 0 there is none."""
    near = beside([body.faces[number] for number in chosen], len(body.places))
    left = np.full(len(body.places), -1.0)
    todo = [(-float(margin), int(corner)) for corner, margin in zip(corners, np.broadcast_to(margins, len(corners)))]
    heapq.heapify(todo)
    while todo:
        more, corner = heapq.heappop(todo)
        if left[corner] >= -more:
            continue
        left[corner] = -more
        for other in near[corner]:
            there = -more - float(np.linalg.norm(body.places[corner] - body.places[other]))
            if there >= 0 and there > left[other]:
                heapq.heappush(todo, (-there, other))
    return left >= 0


def covered(body, cloth, margins, seen_too=()):
    """The faces of the body that cloth covers, all but a margin inside each of its edges, and some more."""
    seen = np.zeros(len(body.places), dtype=bool)
    for line, margin in zip(cloth.borders, margins):
        seen |= reaching(body, cloth.chosen, cloth.like[line], margin)
    out = np.zeros(len(body.faces), dtype=bool)
    for number in cloth.chosen:
        out[number] = not seen[body.faces[number]].any()
    out[list(seen_too)] = False
    return out


def settle(body, cloth, own, start, gap, seed, wind, press, grip, held, weight, stiff, creases=None, sides=None, worn=None,
           after=0.0):
    """Lets a piece of cloth fall over the body, on faces four times as fine as those it was cut along. Creases that it
    was worn with are part of its own shape, and some of them are put back after it has fallen. Gives where it lies, its
    faces, and for the new corners the old ones they lie between."""
    gap = gap.copy()
    # Edges turn inwards: they need room for it.
    gap[[corner for line in cloth.borders for corner in line]] += 0.005
    small, middles = finer(cloth.faces, len(own))
    begin = spread(start, middles)
    still = np.zeros(len(own), dtype=bool)
    still[list(held)] = True
    still = np.concatenate([still, [bool(still[some].all()) for some in middles]])
    begin[~still] += np.random.default_rng(seed).normal(0, 0.003, begin.shape)[~still]
    if sides is not None:
        # A corner between two sides has none.
        sides = np.concatenate([sides, [sides[some[0]] if len({sides[k] for k in some}) == 1 else 0 for some in middles]])
    shape = spread(own, middles)
    if worn is not None:
        shape += worn(shape, facing(shape, small))
        begin += worn(begin, facing(begin, small))
    gap, wind, press, grip = (spread(some, middles) for some in (gap, wind, press, grip))
    done = drape(begin, small, shape, body.skin, gap, wind, press, grip, np.flatnonzero(still), borders(small), weight, stiff,
                 sides)
    soft = Soften(small, len(done), borders(small))
    done = soft(done, 2)
    if creases is not None:
        # In the armpits cloth crumples more finely than its faces can show.
        done += (soft(done, 30) - done) * close_to(done, creases, 0.02, 0.09)[:, None]
    if worn is not None:
        done += after * worn(done, facing(done, small))
    deep, out, _ = body.skin.away(done)
    done += out * np.maximum(gap * 0.8 - deep, 0)[:, None]
    return done, small, middles


# Clothes for the upper body.


def puffed(body, cloth, places, side, loose, sag):
    """Moves the rows of a sleeve off the arm: so much all round, and so much down, because a sleeve lies on the arm and
    hangs below it."""
    arm = body.arms[side]
    line = body.places[arm].mean(axis=1)
    for row in range(len(arm)):
        if arm[row][0] not in cloth.at:
            continue
        axis = line[max(row - 2, 0)] - line[min(row + 2, 24)]
        axis /= np.linalg.norm(axis)
        down = np.array([0, 0, -1.0]) + axis * axis[2]
        down /= np.linalg.norm(down)
        k = cloth.row(arm[row])
        skin = body.places[arm[row]]
        out = skin - line[row]
        out -= axis * (out @ axis)[:, None]
        out /= np.linalg.norm(out, axis=1, keepdims=True)
        places[k] = skin + out * loose[row] + down * loose[row] * sag


class Top:
    """What the clothes for the upper body have in common: a trunk that hangs from the chest, and sleeves."""

    def __init__(self, body, chosen, inside=None, wide=1.12, slope=0.10, chest=0.012, near=0.007, far=0.024, fit=0.0,
                 over=(1.26, 1.16), wider=(1.26, 1.16)):
        """How much wider than the body it is cut (a number, or one for every height), how fast it may follow the body
        back in, how much room there is on the chest, how close it comes to the skin above and below the waist, how much
        it follows the waist, and between which heights it begins to go straight over the hollows of the chest, and to
        be wider."""
        self.body, self.cloth = body, Cloth(body, chosen, inside)
        self.gap = lambda height: near + (far - near) * smooth(1.08, 0.98, height)
        snug, low = near + 0.003, 0.74
        cloth = self.cloth
        self.even = Soften(cloth.faces, len(cloth.like), cloth.borders)
        skin = self.skin = cloth.skin
        # The hem has to go over the hips with room to spare: a tighter one is pushed up and rolls.
        self.hang = Hang(body, low, 1.28, lambda height: self.gap(height) + 0.005, slope)
        heights = low + self.hang.step * np.arange(len(self.hang.round))
        wide = wide(heights) if callable(wide) else wide
        round_ = self.hang.round
        round_ = round_ + ((round_.max() * (1 - fit) + round_ * fit) * wide - round_) * smooth(*wider, heights)
        looks = body.looks[cloth.like]
        trunk = (np.isin(cloth.like, body.corners(CHEST, BELLY, PELVIS)) * smooth(*over, skin[:, 2]))[:, None]
        loose = snug * 0.8 + chest * smooth(1.36, 1.24, skin[:, 2])
        # What the cloth is cut to be, and where it begins to fall: the same, but close to the body.
        self.own = skin + looks * loose[:, None]
        self.own += (self.hang(skin, round_) - self.own) * trunk
        self.start = skin + looks * snug
        self.start += (self.hang(skin) - self.start) * trunk

    def sleeves(self, loose, sag=0.8):
        """Gives the sleeves room: so much at every row of the arm."""
        for side in (0, 1):
            for places in (self.own, self.start):
                puffed(self.body, self.cloth, places, side, loose, sag)

    def raise_sleeves(self, angle):
        """Turns the sleeves up by an angle in the shape the cloth is cut to. A shirt is cut for arms that point
        outwards: when they hang down there is too much of it under the arm, and that is where its folds come from."""
        body, places = self.body, self.own
        for side, arm in enumerate(body.arms):
            much = self.even(np.isin(self.cloth.like, body.corners(ARM[side], FORE[side])).astype(float), 6)
            line = body.places[arm].mean(axis=1)
            axis = line[13] - line[24]
            joint = line[24] - axis / np.linalg.norm(axis) * 0.06
            turn = np.radians(angle) * much * (1 - 2 * side)
            x, z = places[:, 0] - joint[0], places[:, 2] - joint[2]
            places[:, 0] = joint[0] + x * np.cos(turn) - z * np.sin(turn)
            places[:, 2] = joint[2] + x * np.sin(turn) + z * np.cos(turn)

    def tighten(self, much):
        """Cuts the neck so much tighter, so that it lies on the skin."""
        throat = self.cloth.row(self.body.neck[7])
        self.own[throat] += (self.own[throat].mean(axis=0) - self.own[throat]) * much

    def fall(self, seed, twist=4.0, press=6.0, long_=1.03, stiff=0.05, held=(), grip=0.6, more=0.0, weight=3.0):
        """Lets it all fall over the body."""
        body, height = self.body, self.skin[:, 2]
        self.own[:, 2] = height.max() - (height.max() - self.own[:, 2]) * long_
        seams = [body.places[ring(body.sides, body.region, (CHEST,), (ARM[side],))] for side in (0, 1)]
        self.seams = np.concatenate(seams)
        creases = np.concatenate([seam[seam[:, 2] < seam[:, 2].min() + 0.035] for seam in seams])
        # A little turn, as if whoever wears it had just moved.
        lower = twist / 0.18 * smooth(1.25, 0.90, height)
        wind = np.column_stack([-self.start[:, 1] * lower, self.start[:, 0] * lower, np.zeros(len(height))])
        done, self.small, self.middles = settle(
            body, self.cloth, self.own, self.start, self.gap(height) + more, seed, wind, press * smooth(0.82, 0.96, height),
            0.02 + grip * smooth(1.15, 1.30, height), held, weight, stiff, creases)
        if self.gap(0.8) > 0.02:
            # Below the waist it stays clear of what is worn under it, which goes straight over the hollows of the body.
            clear = Hang(body, 0.72, 1.10, self.gap(0.8) - 0.004, 0.10)(done)
            now, then = (np.linalg.norm(some[:, :2] - self.hang.middle, axis=1) for some in (done, clear))
            done += (clear - done) * ((then > now) * smooth(1.00, 0.90, done[:, 2]) * (done[:, 2] > 0.70))[:, None]
        rough = self.even(done[:len(height)], 2)
        self.moves = past_the_armpits(body, self.cloth.like, self.even(facing(rough, self.cloth.faces), 4), self.even)
        return done

    def margins(self, sleeves):
        """How much skin is seen inside the edges: the hem has 32 corners, the neck 54, and the sleeves have fewer."""
        return [{32: 0.05, 54: 0.018}.get(len(line), sleeves) for line in self.cloth.borders]

    def finished(self, done, count, margins, kind="top", thick=0.005, seen_too=(), shut=None):
        """A garment from what has fallen."""
        return finished(self.body, self.cloth, done, self.small, self.middles, self.moves, kind, count, margins, self.seams,
                        thick, seen_too, shut)


def upper(body, sleeve, hem=1):
    """The faces of a top: from the throat down to a row of the trunk, and down the arms to a row."""
    without = set()
    for arm in body.arms:
        without |= body.strip(arm[13:sleeve + 1])
    faces = body.patch((CHEST, BELLY, *ARM), without, int(body.trunk[9, 0])) | body.strip(body.trunk[hem:6])
    for arm in body.arms:
        faces |= body.strip(arm[sleeve:14])
    return faces


def throat(skin):
    """Which places belong to the neck of a top."""
    return skin[:, 2] > 1.33


def tshirt(places, faces, region, who):
    """A loose T-shirt. Its sleeves are cut for raised arms and end halfway to the elbow."""
    body, male = measured(places, faces, region, who), who == "male"
    wide, fit, slope = (1.12, 0.0, 0.10) if male else (1.04, 0.5, 0.20)
    top = Top(body, upper(body, 18), wide=wide, fit=fit, slope=slope)
    top.sleeves([0.010 + 0.014 * (24 - row) / 6 for row in range(25)])
    top.own, top.start = top.even(top.own, 6), top.even(top.start, 4)
    top.raise_sleeves(45)
    top.tighten(0.06)
    return top.finished(top.fall(seed=4), 2850, top.margins(0.03), shut=throat)


def straps(body, strap, half, front, back, low):
    """Cuts a top so that it hangs from two straps over the shoulders: how far from the middle they are, half their
    width, how deep the neck is in front and behind, and how far down the holes for the arms go. Gives a value for every
    corner of the body that is above 0 inside the cloth, once for the neck and once for the arms, and a function that
    says how far places are from the holes for the arms, and which way is further from them."""
    skin, male = body.places, body.who == "male"
    line = skin[body.neck[7]]
    side, up = np.abs(skin[:, 0]), skin[:, 2]
    deep = np.where(skin[:, 1] < line[:, 1].mean(), front, back)
    neck = (np.hypot(side / (strap - half), np.maximum(line[:, 2].max() + 0.01 - up, 0) / deep) - 1) * (strap - half)
    # The armholes go straight down from the straps and then out to the sides, below the armpits.
    wide, high = (0.185, 1.33) if male else (0.152, 1.31)
    apart, tall = wide - strap - half, high - low

    def hole(places):
        out, down = np.maximum(wide - np.abs(places[:, 0]), 0) / apart, np.maximum(high - places[:, 2], 0) / tall
        way = np.stack([-np.sign(places[:, 0]) * np.maximum(out, 1e-6) / apart, np.zeros(len(places)), -down / tall], axis=1)
        return (np.hypot(out, down) - 1) * apart, way / np.linalg.norm(way, axis=1, keepdims=True)
    return (neck, hole(skin)[0]), hole


def hold_back(body, top, hole, much=0.035):
    """Chooses again with which skin the cloth round the armholes moves. Behind the arms it is skin further inside:
    there straps stay in place when the arms go up. In front the skin itself comes forward, and the cloth has to come
    along. Along an edge it is always skin as far from the hole as the cloth: only so the edge stays even."""
    here = body.places[top.moves]
    far, way = hole(here)
    much = much * (1 - smooth(0, 0.07, far)) * smooth(1.10, 1.16, here[:, 2]) * smooth(-0.05, 0.03, here[:, 1])
    may = np.unique(top.cloth.like)
    some = np.flatnonzero((much > 0.002) | ((far < 0.03) & (here[:, 2] > 1.10)))
    to = here[some] + (way * much[:, None])[some]
    apart = ((to[:, None] - body.places[may][None]) ** 2).sum(axis=2)
    across = np.maximum(far, 0)[some] + much[some]
    top.moves[some] = may[(apart + 8 * (across[:, None] - hole(body.places[may])[0][None]) ** 2).argmin(axis=1)]


def bare(body, top, inside):
    """What of the skin is drawn under a top without sleeves: a margin inside the hem, a narrow band along the other
    edges, and the ribs below the armpits. There the skin goes up with the arm and the cloth does not."""
    margins, low = [], []
    for line in top.cloth.borders:
        height = top.skin[line, 2]
        margins.append(0.05 if height.max() < 1.0 else -1)
        if height.max() > 1.0 and np.abs(top.skin[line, 0].mean()) > 0.03:
            low += top.cloth.like[np.array(line)[height < 1.24]].tolist()
    near = reaching(body, top.cloth.chosen, low, 0.105)
    sideways = np.abs(body.looks[:, 0])
    neck, arms = inside
    # Behind the arms cloth and skin part when the arms go up: there the band is wider.
    arms = arms - 0.012 - 0.043 * smooth(-0.01, 0.02, body.places[:, 1])
    seen_too = []
    for number in top.cloth.chosen:
        face = body.faces[number]
        if neck[face].mean() < 0.030 or arms[face].mean() < 0 or (near[face].any() and sideways[face].mean() > 0.45):
            seen_too.append(number)

    def shut(skin):
        """The neck, and the armholes in front."""
        far = np.column_stack([values[top.cloth.like[top.cloth.row_near(skin)]] for values in inside])
        return (skin[:, 2] > 1.0) & ((far[:, 0] < far[:, 1]) | ((skin[:, 1] < 0.0) & (skin[:, 2] > 1.215)))
    return {"margins": margins, "seen_too": seen_too, "shut": shut}


def tank(places, faces, region, who):
    """A vest: no sleeves, deep armholes and a round neck."""
    body, male = measured(places, faces, region, who), who == "male"
    inside, hole = straps(body, 0.104, 0.026, 0.155, 0.085, 1.13) if male else straps(body, 0.092, 0.021, 0.165, 0.085, 1.14)
    chosen = upper(body, 19, 1 if male else 2) | body.strip(body.neck[4:8])
    wide, fit, slope = (1.06, 0.0, 0.12) if male else (1.05, 0.7, 0.30)
    top = Top(body, chosen, np.minimum(*inside), wide=wide, fit=fit, slope=slope, chest=0.006, over=(1.32, 1.24),
              wider=(1.20, 1.05))
    top.own, top.start = top.even(top.own, 5), top.even(top.start, 3)
    for line in top.cloth.borders:
        # The neck needs room, or it is drawn up in the middle.
        if top.skin[line, 2].min() > 1.2 and np.abs(top.skin[line, 0].mean()) < 0.02:
            top.own[line] += (top.own[line] - top.own[line].mean(axis=0)) * 0.10
    front = 0.005 * smooth(0.0, -0.05, top.skin[:, 1]) * smooth(1.16, 1.22, top.skin[:, 2])
    done = top.fall(seed=2, twist=-3.0, grip=0.8, more=front)
    hold_back(body, top, hole)
    return top.finished(done, 2300, **bare(body, top, inside))


def sweatshirt(places, faces, region, who):
    """Thick cloth with long sleeves. The bands round the wrists and the hips sit tight, and there is more cloth between
    them than it takes, so it bulges over them."""
    body, male = measured(places, faces, region, who), who == "male"
    wide, fit, long_ = (1.12, 0.0, 1.07) if male else (1.02, 0.6, 1.05)
    top = Top(body, upper(body, 1, 2), wide=wide, fit=fit, chest=0.016, near=0.010)
    cloth = top.cloth
    top.sleeves([0.006 if row < 4 else 0.020 + 0.008 * smooth(14, 24, row) for row in range(25)])
    top.own, top.start = top.even(top.own, 5), top.even(top.start, 3)
    held = []
    for arm in body.arms:
        # The sleeves are longer than the arms.
        line = body.places[arm].mean(axis=1)
        axis = (line[1] - line[20]) / np.linalg.norm(line[1] - line[20])
        far = np.maximum((top.skin - line[20]) @ axis, 0) * (np.isin(cloth.like, arm[:21]))
        top.own += axis * (far * 0.09)[:, None]
        for row in (1, 2, 3):
            k = cloth.row(arm[row])
            top.start[k] = top.skin[k] + body.looks[cloth.like[k]] * (0.010 + 0.003 * (row == 3))
            held += k.tolist()
    top.raise_sleeves(40)
    band = Hang(body, 0.74, 1.28, 0.028, 0.6)
    for row in (2, 3):
        k = cloth.row(body.trunk[row])
        top.start[k] = band(top.skin[k])
        held += k.tolist()
    top.tighten(0.10)
    done = top.fall(seed=3, twist=3.0, press=4.0, long_=long_, stiff=0.10, held=held)
    return top.finished(done, 3000, top.margins(0.025), thick=0.007, shut=throat)


# Clothes for the legs.


def waisted(body, cloth, done, small, middles, count):
    """Finishes something that sits on the hips. Its waistband lies close to the skin and is shut."""
    waist = lambda skin: skin[:, 2] > 0.9
    margins = [-1 if waist(cloth.skin[line]).all() else 0.04 for line in cloth.borders]
    return finished(body, cloth, done, small, middles, cloth.like, "bottom", count, margins, shut=waist)


def round_leg(line, round_):
    """A ring round a leg, made simpler and as long as it should be all the way round."""
    middle = line.mean(axis=0)
    flat = line - middle
    # Only its broad shape stays: no muscles, no kneecap.
    waves = np.fft.fft(flat[:, 0] + 1j * flat[:, 1])
    waves[4:-3] = 0
    simple = np.fft.ifft(waves)
    simple *= round_ / np.abs(np.roll(simple, -1) - simple).sum()
    return np.column_stack([simple.real + middle[0], simple.imag + middle[1], line[:, 2]])


def wrapped(body, even, places, free, gap):
    """Draws the free corners of some cloth tight between the others, round the body and not through it."""
    places = places.copy()
    for _ in range(12):
        for _ in range(4):
            places[free] = even(places, 1, 1.0)[free]
        deep, out, _ = body.skin.away(places[free])
        places[free] += out * np.maximum(gap - deep, 0)[:, None]
    return places


def ankle(body, side, back, front):
    """A tilted cut through the ankle, from one height behind to another in front: its middle, how far the skin reaches
    from there in each of the WAYS, how high the cut is at some places, and the corners of the shin and the foot."""
    low = [face for face, of in zip(body.faces, body.region) if of in (SHIN[side], FOOT[side])]
    slope = (front - back) / 0.14
    height = lambda flat: back - slope * (flat[:, 1] - 0.13)
    tilted = body.places.copy()
    tilted[:, 2] += slope * (tilted[:, 1] - 0.13)
    points = level(tilted, low, back)[:, :2]
    middle = (points.min(axis=0) + points.max(axis=0)) / 2
    return middle, outline(points - middle), height, body.corners(SHIN[side], FOOT[side])


def cuff(body, side, row, round_, back=0.038, front=0.108):
    """Where the hem of a trouser leg lies: round the heel behind, and over the foot in front. One place for each column
    of the leg, and the corners of the body the last two rows move with, which hang on the shin and on the foot."""
    middle, reach, height, may = ankle(body, side, back, front)
    reach = reach + (round_ - girth(reach)) / (2 * np.pi)
    column = body.places[body.legs[side][row]]
    flat = column[:, :2] - column[:, :2].mean(axis=0)
    turn = np.arctan2(flat[:, 1], flat[:, 0]) % (2 * np.pi)
    flat = middle + np.column_stack([np.cos(turn), np.sin(turn)]) * np.interp(turn, TURNS, reach, period=2 * np.pi)[:, None]
    likes = []
    for high in (0.110, 0.085):
        likes.append(nearest(np.column_stack([middle + (flat - middle) * 0.6, np.full(len(flat), high)]), body, may))
    return np.column_stack([flat, height(flat)]), likes


# The creases that wearing leaves in trousers, drawn as lines on one leg: in front (0) or behind (1), from where to where
# (how far outwards from the middle of the leg, and how high), how much the line sags, how high the crease stands, and
# how wide it is.
HIPS = [
    # In front they fan out from the crotch, behind they hang under the seat.
    (0, -0.080, 0.800, 0.060, 0.842, 0.006, 0.0050, 0.012),
    (0, -0.078, 0.770, 0.075, 0.786, 0.010, 0.0065, 0.013),
    (0, -0.066, 0.742, 0.070, 0.702, 0.004, 0.0060, 0.014),
    (1, -0.085, 0.768, 0.080, 0.716, 0.014, 0.0075, 0.014),
    (1, -0.074, 0.730, 0.070, 0.652, 0.010, 0.0075, 0.015),
]
KNEES = [
    # In front one runs down the thigh and some lie crosswise under the knee. Behind they cross in the hollow of the knee.
    (0, -0.050, 0.680, 0.050, 0.560, 0.000, 0.0050, 0.017),
    (0, 0.062, 0.490, -0.030, 0.440, 0.006, 0.0055, 0.013),
    (0, -0.055, 0.446, 0.050, 0.392, 0.006, 0.0065, 0.014),
    (0, 0.050, 0.340, -0.040, 0.250, 0.000, 0.0050, 0.016),
    (0, -0.045, 0.232, 0.042, 0.176, 0.004, 0.0055, 0.014),
    (1, 0.075, 0.660, -0.040, 0.580, 0.004, 0.0050, 0.016),
    (1, 0.064, 0.548, -0.048, 0.490, 0.008, 0.0080, 0.013),
    (1, -0.058, 0.496, 0.058, 0.446, 0.008, 0.0090, 0.013),
    (1, 0.058, 0.440, -0.050, 0.392, 0.008, 0.0080, 0.013),
    (1, -0.054, 0.380, 0.046, 0.310, 0.004, 0.0060, 0.015),
    (1, 0.048, 0.290, -0.046, 0.208, 0.004, 0.0055, 0.015),
    (1, -0.042, 0.214, 0.042, 0.166, 0.004, 0.0060, 0.013),
]
DROPS = [
    # The long folds in which the legs of shorts fall, right through the hem.
    (0, 0.052, 0.720, 0.066, 0.440, 0.000, 0.0090, 0.019),
    (0, -0.012, 0.660, -0.022, 0.440, 0.000, 0.0080, 0.017),
    (1, 0.030, 0.690, 0.046, 0.440, 0.000, 0.0100, 0.020),
    (1, -0.040, 0.670, -0.040, 0.440, 0.000, 0.0080, 0.017),
]


def creased(body, lines, much=1.0):
    """Gives a function that says how far some creases move places on trousers. No two legs have quite the same ones."""
    nudges = np.random.default_rng(1).uniform(-1, 1, (2, len(lines), 5)) * [0.010, 0.012, 0.010, 0.012, 0.35]

    def move(places, looks):
        out = np.zeros(len(places))
        for side, leg in enumerate(body.legs):
            line = body.places[leg].mean(axis=1)
            across = (places[:, 0] - np.interp(places[:, 2], line[:, 2], line[:, 0])) * (1 - 2 * side)
            here = places[:, 0] * (1 - 2 * side) > 0
            for (behind, a, b, c, d, sag, high, wide), nudge in zip(lines, nudges[side]):
                a, b, c, d, high = np.array([a, b, c, d, 0]) + nudge * [1, 1, 1, 1, high] + [0, 0, 0, 0, high]
                along = np.array([c - a, d - b])
                t = np.clip(((across - a) * along[0] + (places[:, 2] - b) * along[1]) / (along @ along), 0, 1)
                x, z = across - (a + along[0] * t), places[:, 2] - (b + along[1] * t - sag * 4 * t * (1 - t))
                # A ridge with a valley under it, lower towards both ends.
                ridge = np.exp(-(x ** 2 + z ** 2) / wide ** 2) - 0.7 * np.exp(-(x ** 2 + (z + 1.5 * wide) ** 2) / wide ** 2)
                seen = smooth(-0.6, 0.4, looks[:, 1] * (1 if behind else -1))
                out += high * ridge * np.sqrt(np.sin(np.pi * np.clip(t, 0.03, 0.97))) * seen * here
        flat = looks * [1, 1, 0]
        return flat / np.maximum(np.linalg.norm(flat, axis=1, keepdims=True), 0.3) * (out * much)[:, None]
    return move


def trousers(body, row, wide, long_, stiff, grip, weight, worn, after):
    """Trousers down to a row of the legs, or down over the shoes if that is the first one. How wide the legs are
    depends on the height."""
    near = 0.006
    below = set().union(*(body.strip(leg[row - 1:row + 1]) for leg in body.legs))
    cloth = Cloth(body, body.patch((PELVIS, *THIGH, *SHIN), below, int(body.trunk[3, 0])))
    skin = cloth.skin
    even = Soften(cloth.faces, len(skin), cloth.borders)
    # Round the hips and round each leg it is a tube. Between them it is drawn from one to the others.
    start = skin + body.looks[cloth.like] * (near + 0.003)
    own = Hang(body, 0.70, 1.10, near + 0.005, 0.5)(skin)
    free = np.ones(len(skin), dtype=bool)
    free[cloth.row(body.trunk[1:6].ravel())] = False
    for leg in body.legs:
        for k in range(row, 26):
            some = cloth.row(leg[k])
            own[some] = round_leg(skin[some], wide(skin[some][:, 2].mean()))
            free[some] = False
    start = even(start, 2)
    start = wrapped(body, even, start, free, near + 0.003)
    own[free] = start[free]
    own = wrapped(body, even, own, free, near + 0.006)
    held = []
    if row == 1:
        # Three more rows, down over the shoes.
        for side, leg in enumerate(body.legs):
            line = cloth.edge_at(leg[row])
            column = {int(corner): k for k, corner in enumerate(leg[row])}
            order = [column[int(corner)] for corner in cloth.like[line]]
            places, likes = cuff(body, side, row, wide(0.05))
            shares = (1 / 3, 2 / 3, 1.0)
            begin = [start[line] + (places[order] - start[line]) * share for share in shares]
            cut = [own[line] + (places[order] - own[line]) * share for share in shares]
            start, own = np.concatenate([start, *begin]), np.concatenate([own, *cut])
            held += cloth.longer(line, begin, [leg[row + 3][order], likes[0][order], likes[1][order]]).tolist()
    skin, height = cloth.skin, cloth.skin[:, 2]
    own[:, 2] = height.max() - (height.max() - own[:, 2]) * long_
    # The waistband sits where it is.
    band = cloth.row(body.trunk[4:6].ravel())
    start[band] = Hang(body, 0.74, 1.10, near + 0.003, 0.8)(skin[band])
    held += band.tolist()
    gap = near + 0.003 * smooth(0.80, 0.60, height) + (0.006 * smooth(0.14, 0.09, height) if row == 1 else 0)
    side = np.where(height < 0.80, np.sign(skin[:, 0]), 0) * (np.abs(skin[:, 0]) > 0.004)
    wind = np.column_stack([np.zeros(len(skin)), np.sin(height * 23.0 + skin[:, 0] * 9) * 1.5, np.zeros(len(skin))])
    done, small, middles = settle(body, cloth, own, start, gap, 1, wind, 3.0 * smooth(0.15, 0.30, height), np.full(len(skin), grip),
                                  held, weight, stiff, sides=side, worn=worn, after=after)
    return cloth, done, small, middles


def jeans(places, faces, region, who):
    """Straight trousers that break over the shoes."""
    body = measured(places, faces, region, who)
    round_ = [0.42, 0.44, 0.46, 0.57, 0.64, 0.68] if who == "male" else [0.38, 0.40, 0.41, 0.50, 0.59, 0.64]
    wide = lambda height: np.interp(height, [0.10, 0.33, 0.44, 0.60, 0.70, 0.80], round_)
    worn = creased(body, HIPS + KNEES)
    return waisted(body, *trousers(body, 1, wide, long_=1.02, stiff=0.06, grip=0.35, weight=0.8, worn=worn, after=0.7), 2740)


def shorts(places, faces, region, who):
    """Wide shorts that end above the knees."""
    body = measured(places, faces, region, who)
    wide = lambda height: np.interp(height, [0.50, 0.70, 0.80], [0.76, 0.66, 0.68] if who == "male" else [0.72, 0.62, 0.65])
    worn = creased(body, HIPS + DROPS, 1.3)
    return waisted(body, *trousers(body, 20, wide, long_=1.03, stiff=0.05, grip=0.2, weight=1.0, worn=worn, after=0.4), 2200)


def swinging(body, cloth, line, start, own, high, hem, near, seed):
    """Sews the rows of a skirt under an open edge that lies round the hips, down to the height of its hem. They hang
    straight down to begin with, but from some height on they are cut wider and wider, so they have to fall in folds.
    Gives the new start and own shape of all the cloth."""
    hang = Hang(body, hem - 0.03, 1.05, near, 0.03)
    there = start[line]
    turn = np.arctan2(there[:, 0], -(there[:, 1] - hang.middle[1]))
    # Nine folds of uneven width.
    phase = np.cumsum(np.random.default_rng(seed).uniform(0.7, 1.3, len(line)))
    ripple = np.zeros(len(line))
    ripple[np.argsort(turn)] = np.cos(phase / phase[-1] * 2 * np.pi * 9)
    may = body.corners(PELVIS, *THIGH)
    begin, cut, likes = [], [], []
    for share in np.arange(1, 11) / 10:
        height = there[:, 2] + (hem - there[:, 2]) * share
        row = np.column_stack([there[:, :2], height])
        places = hang(row)
        out = places - [*hang.middle, 0]
        out[:, 2] = 0
        out /= np.linalg.norm(out, axis=1, keepdims=True)
        begin.append(places + out * ((0.5 + 0.5 * ripple) * 0.03 * smooth(high, hem, height))[:, None])
        cut.append(hang(row, hang.round.max() * (1 + 1.3 * max(high - height.mean(), 0))))
        # In front a skirt goes with the thighs, behind it hangs from the hips.
        much = np.interp(np.abs(turn), [0.9, 1.6, 2.4], [1.0, 0.5, 0.12])
        aim = hang(np.column_stack([there[:, :2], np.maximum(there[:, 2] + (height - there[:, 2]) * much, 0.57)]))
        # Nothing moves with the skin between the legs.
        aim[:, 0] = np.where(np.abs(aim[:, 0]) < 0.03, np.where(aim[:, 0] < 0, -0.03, 0.03), aim[:, 0])
        likes.append(nearest(aim, body, may))
    cloth.longer(line, begin, likes)
    return np.concatenate([start, *begin]), np.concatenate([own, *cut])


def skirt(places, faces, region, who):
    """A skirt to the knees that swings out from the hips."""
    body = measured(places, faces, region, who)
    near = 0.005
    cloth = Cloth(body, body.strip(body.trunk[2:6]))
    hang = Hang(body, 0.74, 1.10, near + 0.003, 0.5)
    start, own = hang(cloth.skin), hang(cloth.skin, hang.round * 1.02)
    band = cloth.row(body.trunk[4:6].ravel())
    start, own = swinging(body, cloth, cloth.edge_at(body.trunk[2]), start, own, 0.80, 0.50, near + 0.004, 1)
    count, height = len(start), start[:, 2]
    gap = near + 0.004 * smooth(0.86, 0.70, height)
    wind = np.column_stack([-start[:, 1], start[:, 0], np.zeros(count)]) * 6.0 * smooth(0.9, 0.6, height)[:, None]
    fallen = settle(body, cloth, own, start, gap, 1, wind, np.zeros(count), np.full(count, 0.2), band, weight=2.0, stiff=0.05)
    return waisted(body, cloth, *fallen, 2400)


# Both at once.


def dress(places, faces, region, who):
    """A summer dress: narrow straps, close to the body down to the waist, and wide from there to the knees."""
    body, male = measured(places, faces, region, who), who == "male"
    inside, hole = straps(body, 0.104, 0.021, 0.150, 0.130, 1.14) if male else straps(body, 0.092, 0.018, 0.150, 0.110, 1.155)
    top = Top(body, upper(body, 19, 2) | body.strip(body.neck[4:8]), np.minimum(*inside), fit=1.0, slope=0.6,
              wide=lambda height: 1.03 + 1.3 * np.maximum(1.02 - height, 0), chest=0.004, near=0.006, far=0.010,
              over=(1.32, 1.24), wider=(1.10, 1.02))
    top.own, top.start = top.even(top.own, 4), top.even(top.start, 3)
    cloth = top.cloth
    top.start, top.own = swinging(body, cloth, cloth.edge_at(body.trunk[2]), top.start, top.own, 1.02, 0.53, 0.012, 2)
    top.skin, top.even = cloth.skin, Soften(cloth.faces, len(cloth.skin), cloth.borders)
    # In front it keeps a little more room: for the neck, and for the thighs when the knees bend.
    height, front = top.skin[:, 2], smooth(0.0, -0.05, top.skin[:, 1])
    more = front * (0.008 * smooth(1.16, 1.22, height) + 0.006 * smooth(0.84, 0.76, height))
    done = top.fall(seed=2, twist=1.5, press=0.0, grip=0.8, long_=1.0, weight=2.0, more=more)
    hold_back(body, top, hole, 0.02)
    return top.finished(done, 3050, kind="whole", **bare(body, top, inside))


# Shoes.


def trainers(places, faces, region, who):
    """Shoes: a thick sole, a round toe and a padded edge round the ankle. The feet inside them are not drawn at all."""
    body = measured(places, faces, region, who)
    skin, columns = body.places, 18
    out = {"places": [], "triangles": [], "like": []}
    hides = np.zeros(len(faces), dtype=bool)
    count = 0
    for side in (0, 1):
        # Everything below the ankle on this side, the toes as well.
        this = lambda face: skin[face][:, 2].max() < 0.12 and skin[face][:, 0].mean() * (1 - 2 * side) > 0
        foot = [number for number, face in enumerate(faces) if this(face)]
        corners = np.unique(np.concatenate([faces[number] for number in foot]))
        low = skin[corners][skin[corners][:, 2] < 0.05][:, :2]
        middle = (low.min(axis=0) + low.max(axis=0)) / 2

        def round_about(middle, reach):
            """So many places on an outline, all as far apart, from the back on."""
            line = middle + WAYS * reach[:, None]
            start = int(line[:, 1].argmax())
            line = np.roll(line, -start, axis=0)
            far = np.concatenate([[0], np.cumsum(np.linalg.norm(np.roll(line, -1, axis=0) - line, axis=1))])
            line = np.vstack([line, line[:1]])
            at = np.arange(columns) / columns * far[-1]
            return np.column_stack([np.interp(at, far, line[:, 0]), np.interp(at, far, line[:, 1])])

        reach = outline(low - middle)
        flat = lambda more, height: np.column_stack([round_about(middle, reach + more), np.full(columns, height)])
        ankle_, skin_, height, may = ankle(body, side, 0.080, 0.105)
        edge = round_about(ankle_, skin_ + 0.007)
        edge = np.column_stack([edge, height(edge)])
        begin = flat(0.004, 0.032)
        # From the sole up to the edge: over the toes in a bow, straight up at the heel.
        front = smooth(0.02, -0.08, begin[:, 1])[:, None]
        rings = [flat(-0.004, 0.0), flat(0.007, 0.004), flat(0.009, 0.027), begin]
        feet = Skin(skin, faces, np.isin(np.arange(len(faces)), foot).astype(int), (1,))
        for share in (0.18, 0.42, 0.70, 0.90):
            ring_ = begin + (edge - begin) * share
            ring_[:, 2] += (0.022 * front[:, 0] + 0.004) * np.sin(np.pi * share ** 0.75)
            deep, way, _ = feet.away(ring_)
            rings.append(ring_ + way * np.maximum(0.007 - deep, 0)[:, None])
        # The edge round the ankle is thick, and turns down into the shoe.
        inwards = ankle_ - edge[:, :2]
        rings += [edge] + [edge + np.column_stack([inwards * share, np.full(columns, up)])
                           for share, up in ((0.10, 0.002), (0.16, -0.018))]
        # The shoe is stiff: all of it moves with one corner in the middle of the foot. Only its edge goes with the ankle.
        sole = corners[np.isin(corners, np.concatenate([faces[number] for number in foot if region[number] == FOOT[side]]))]
        stiff = sole[((skin[sole] - [middle[0], middle[1] - 0.03, 0.03]) ** 2).sum(axis=1).argmin()]
        for k, ring_ in enumerate(rings):
            out["places"].append(ring_)
            close = np.column_stack([ankle_ + (ring_[:, :2] - ankle_) * 0.8, ring_[:, 2]])
            out["like"].append(np.full(columns, stiff) if k < len(rings) - 3 else nearest(close, body, may))
        triangles = [[count + k, count + k - 1, count] for k in range(2, columns)]
        for k in range(len(rings) - 1):
            one, two = count + k * columns, count + (k + 1) * columns
            for a in range(columns):
                b = (a + 1) % columns
                triangles += [[one + a, one + b, two + b], [one + a, two + b, two + a]]
        out["triangles"].append(np.array(triangles))
        count += len(rings) * columns
        hides[[number for number in foot if (skin[faces[number]][:, 2] < height(skin[faces[number]]) - 0.012).all()]] = True
    return {**{name: np.concatenate(some) for name, some in out.items()}, "hides": hides, "kind": "shoes"}


WARDROBE = {"tshirt": tshirt, "tank": tank, "sweatshirt": sweatshirt, "jeans": jeans, "shorts": shorts, "skirt": skirt,
            "dress": dress, "trainers": trainers}
