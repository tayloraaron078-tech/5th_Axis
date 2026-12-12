"""
chunkmesh.py - cut a closed triangle mesh by planes and cap the cut faces (for chunk4axis.py).

Pure Python 3. Meshes are lists of triangles ((x, y, z), (x, y, z), (x, y, z)), counter-clockwise
seen from outside (STL convention).

How the cut stays watertight
  - Vertices within EPS of the plane are snapped onto it (s = 0 exactly) and count as the
    NEGATIVE side, so every edge is split at one well-defined point (same for both triangles).
  - A face lying in the plane goes to the side it bounds: facing -n (the underside of something
    above the plane) -> positive side, facing +n -> negative side.
  - Each side's cap is built from that side's own open edges (all of them lie in the plane), so
    the cap matches the side exactly, with or without faces in the plane.
  - Caps: open edges chained into loops, projected to 2D, holes bridged into their outer loop,
    then ear-clipped. Loop vertices are never dropped (a dropped collinear vertex would leave a
    T-junction).
"""

import bisect
import math

EPS = 1e-6           # mm: vertex-on-plane snap
WELD = 1e-6          # mm: vertex welding grid for topology


def key(p):
    return (round(p[0] / WELD), round(p[1] / WELD), round(p[2] / WELD))


def _dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def _sub(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def _cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def tri_normal(t):
    return _cross(_sub(t[1], t[0]), _sub(t[2], t[0]))


def volume(tris):
    v = 0.0
    for a, b, c in tris:
        v += _dot(a, _cross(b, c)) / 6.0
    return v


# ------------------------------------------------------------------------------ split
def split(tris, n, o):
    """Split by the plane through o with unit normal n. Returns (pos, neg), each a closed mesh
    (cut faces capped). pos is the side n points into."""
    snapped = {}

    def snap(p):
        r = snapped.get(p)
        if r is None:
            s = _dot(_sub(p, o), n)
            if abs(s) < EPS:
                q = (p[0] - s * n[0], p[1] - s * n[1], p[2] - s * n[2])
                r = (q, 0.0)
            else:
                r = (p, s)
            snapped[p] = r
        return r

    cuts = {}

    def cut(a, sa, b, sb):
        """Point where edge a-b meets the plane; identical for a-b and b-a."""
        if sa == 0.0:
            return a
        if sb == 0.0:
            return b
        ka, kb = key(a), key(b)
        if kb < ka:
            a, sa, b, sb, ka, kb = b, sb, a, sa, kb, ka
        r = cuts.get((ka, kb))
        if r is None:
            t = sa / (sa - sb)
            r = (a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1]), a[2] + t * (b[2] - a[2]))
            cuts[(ka, kb)] = r
        return r

    pos, neg = [], []
    for tri in tris:
        (v0, s0), (v1, s1), (v2, s2) = (snap(p) for p in tri)
        vs, ss = [v0, v1, v2], [s0, s1, s2]
        ps = [s > 0.0 for s in ss]
        npos = sum(ps)
        if npos == 3:
            pos.append((v0, v1, v2))
        elif npos == 0:
            if s0 == s1 == s2 == 0.0 and _dot(tri_normal((v0, v1, v2)), n) < 0.0:
                pos.append((v0, v1, v2))         # underside of something above the plane
            else:
                neg.append((v0, v1, v2))
        else:
            # rotate so vertex 0 is the odd one out
            odd = ps.index(True) if npos == 1 else ps.index(False)
            a, b, c = vs[odd], vs[(odd + 1) % 3], vs[(odd + 2) % 3]
            sa, sb, sc = ss[odd], ss[(odd + 1) % 3], ss[(odd + 2) % 3]
            iab, iac = cut(a, sa, b, sb), cut(a, sa, c, sc)
            lone, pair = (pos, neg) if npos == 1 else (neg, pos)
            lone.append((a, iab, iac))
            pair.append((iab, b, c))
            pair.append((iab, c, iac))
    pos = [t for t in pos if not _degenerate(t)]
    neg = [t for t in neg if not _degenerate(t)]
    return pos + cap(pos, n, o, cap_normal=tuple(-x for x in n)), neg + cap(neg, n, o, cap_normal=n)


def _degenerate(t):
    ka, kb, kc = key(t[0]), key(t[1]), key(t[2])
    return ka == kb or kb == kc or ka == kc


# ------------------------------------------------------------------------------- caps
def open_edges(tris):
    """Directed edges (a, b) whose twin (b, a) is missing, with multiplicity."""
    count = {}
    pts = {}
    for t in tris:
        for i in range(3):
            a, b = t[i], t[(i + 1) % 3]
            ka, kb = key(a), key(b)
            pts[ka], pts[kb] = a, b
            count[(ka, kb)] = count.get((ka, kb), 0) + 1
    out = []
    for (ka, kb), c in count.items():
        extra = c - count.get((kb, ka), 0)
        for _ in range(max(0, extra)):
            out.append((ka, kb))
    return out, pts


def cap(tris, n, o, cap_normal):
    edges, pts = open_edges(tris)
    if not edges:
        return []
    for ka, kb in edges:
        for k in (ka, kb):
            s = _dot(_sub(pts[k], o), n)
            if abs(s) > 1e-4:
                raise ValueError(f"mesh is not closed: open edge at {pts[k]} is {s:.4f} mm off the cut plane "
                                 "(repair the STL first)")
    # The cap's edges run opposite to the open edges.
    cap_edges = [(kb, ka) for ka, kb in edges]
    u, v = _basis(cap_normal)
    p2 = {k: (_dot(pts[k], u), _dot(pts[k], v)) for k in pts}
    loops = _chain(cap_edges, p2)
    polys = _group(loops, p2)
    out = []
    for outer, holes in polys:
        ring = _bridge(outer, holes, p2)
        for a, b, c in _earclip(ring, p2):
            out.append((pts[a], pts[b], pts[c]))
    return out


def _basis(nrm):
    nrm = _unit(nrm)
    helper = (1.0, 0.0, 0.0) if abs(nrm[0]) < 0.9 else (0.0, 1.0, 0.0)
    u = _unit(_cross(helper, nrm))
    v = _cross(nrm, u)            # u x v = nrm
    return u, v


def _unit(a):
    L = math.sqrt(_dot(a, a))
    return (a[0] / L, a[1] / L, a[2] / L)


def _chain(edges, p2):
    """Directed edges -> closed loops. At a vertex with several ways out, take the sharpest
    left turn (keeps loops that touch at a point apart)."""
    out_of = {}
    for a, b in edges:
        out_of.setdefault(a, []).append(b)
    loops = []
    while out_of:
        start = next(iter(out_of))
        loop = [start]
        prev, cur = None, start
        while True:
            cands = out_of.get(cur)
            if not cands:
                raise ValueError("cut outline does not close (mesh not watertight near the cut plane?)")
            if len(cands) == 1 or prev is None:
                nxt = cands[0]
            else:
                nxt = max(cands, key=lambda c: _turn(p2[prev], p2[cur], p2[c]))
            cands.remove(nxt)
            if not cands:
                del out_of[cur]
            if nxt == start:
                break
            loop.append(nxt)
            prev, cur = cur, nxt
            if len(loop) > 10 * len(edges) + 10:
                raise ValueError("cut outline loops forever")
        if len(loop) >= 3:
            loops.append(loop)
    return loops


def _turn(a, b, c):
    """Signed turn angle at b (left turn positive), in (-pi, pi]."""
    d1 = (b[0] - a[0], b[1] - a[1])
    d2 = (c[0] - b[0], c[1] - b[1])
    return math.atan2(d1[0] * d2[1] - d1[1] * d2[0], d1[0] * d2[0] + d1[1] * d2[1])


def _area(loop, p2):
    s = 0.0
    for i in range(len(loop)):
        x1, y1 = p2[loop[i]]
        x2, y2 = p2[loop[(i + 1) % len(loop)]]
        s += x1 * y2 - x2 * y1
    return s / 2.0


def _inside(pt, loop, p2):
    x, y = pt
    inside = False
    n = len(loop)
    for i in range(n):
        x1, y1 = p2[loop[i]]
        x2, y2 = p2[loop[(i + 1) % n]]
        if (y1 > y) != (y2 > y):
            xi = x1 + (y - y1) * (x2 - x1) / (y2 - y1)
            if xi > x:
                inside = not inside
    return inside


def _group(loops, p2):
    """CCW loops are outlines, CW loops are holes; each hole goes to the smallest outline around it."""
    outers = [lp for lp in loops if _area(lp, p2) > 0]
    holes = [lp for lp in loops if _area(lp, p2) < 0]
    groups = [(o, []) for o in sorted(outers, key=lambda lp: _area(lp, p2))]
    for h in holes:
        # test the midpoint of the hole's first edge, nudged into the hole's solid side (to its right)
        a, b = p2[h[0]], p2[h[1]]
        mx, my = (a[0] + b[0]) / 2, (a[1] + b[1]) / 2
        dx, dy = b[0] - a[0], b[1] - a[1]
        L = math.hypot(dx, dy) or 1.0
        pt = (mx + dy / L * 1e-4, my - dx / L * 1e-4)
        for o, hs in groups:
            if _inside(pt, o, p2):
                hs.append(h)
                break
        else:
            raise ValueError("a hole in the cut face has no outline around it")
    return groups


def _seg_cross(a, b, c, d):
    """True when segments a-b and c-d cross at a point inside both (touching ends do not count)."""
    def orient(p, q, r):
        return (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
    d1, d2 = orient(c, d, a), orient(c, d, b)
    d3, d4 = orient(a, b, c), orient(a, b, d)
    return ((d1 > 1e-12 and d2 < -1e-12) or (d1 < -1e-12 and d2 > 1e-12)) and \
           ((d3 > 1e-12 and d4 < -1e-12) or (d3 < -1e-12 and d4 > 1e-12))


def _bridge(outer, holes, p2):
    """Join holes into the outline with zero-width bridges (rightmost hole first)."""
    ring = list(outer)
    holes = sorted(holes, key=lambda h: -max(p2[k][0] for k in h))
    for i, h in enumerate(holes):
        hi = max(range(len(h)), key=lambda j: p2[h[j]][0])
        hp = p2[h[hi]]
        others = holes[i + 1:]
        best = None
        for j, k in enumerate(ring):
            rp = p2[k]
            d = (rp[0] - hp[0]) ** 2 + (rp[1] - hp[1]) ** 2
            if best is not None and d >= best[0]:
                continue
            if _blocked(hp, rp, ring, p2) or any(_blocked(hp, rp, o, p2) for o in others) \
                    or _blocked(hp, rp, h, p2):
                continue
            best = (d, j)
        if best is None:
            raise ValueError("could not join a hole in the cut face to its outline")
        j = best[1]
        hloop = h[hi:] + h[:hi]
        ring = ring[:j + 1] + hloop + [hloop[0], ring[j]] + ring[j + 1:]
    return ring


def _blocked(a, b, loop, p2):
    n = len(loop)
    for i in range(n):
        c, d = p2[loop[i]], p2[loop[(i + 1) % n]]
        if _seg_cross(a, b, c, d):
            return True
    return False


def _earclip(ring, p2):
    """Ear clipping of a CCW ring that may repeat vertices (bridges). Returns index triples."""
    idx = list(ring)
    tris = []

    def cr(a, b, c):
        pa, pb, pc = p2[a], p2[b], p2[c]
        return (pb[0] - pa[0]) * (pc[1] - pa[1]) - (pb[1] - pa[1]) * (pc[0] - pa[0])

    def in_tri(p, a, b, c):
        pa, pb, pc = p2[a], p2[b], p2[c]
        d1 = (pb[0] - pa[0]) * (p[1] - pa[1]) - (pb[1] - pa[1]) * (p[0] - pa[0])
        d2 = (pc[0] - pb[0]) * (p[1] - pb[1]) - (pc[1] - pb[1]) * (p[0] - pb[0])
        d3 = (pa[0] - pc[0]) * (p[1] - pc[1]) - (pa[1] - pc[1]) * (p[0] - pc[0])
        return d1 >= -1e-12 and d2 >= -1e-12 and d3 >= -1e-12

    guard = 0
    while len(idx) > 3:
        n = len(idx)
        clipped = False
        for i in range(n):
            a, b, c = idx[i - 1], idx[i], idx[(i + 1) % n]
            if cr(a, b, c) <= 1e-12:
                continue
            ok = True
            for k in idx:
                if k in (a, b, c):
                    continue
                pk = p2[k]
                if pk in (p2[a], p2[b], p2[c]):
                    continue
                if in_tri(pk, a, b, c):
                    ok = False
                    break
            if ok:
                tris.append((a, b, c))
                del idx[i]
                clipped = True
                break
        if not clipped:
            # only flat (collinear) or blocked corners are left: drop a flat one as a zero-area
            # triangle so no outline vertex is lost
            for i in range(n):
                a, b, c = idx[i - 1], idx[i], idx[(i + 1) % n]
                if abs(cr(a, b, c)) <= 1e-9:
                    tris.append((a, b, c))
                    del idx[i]
                    clipped = True
                    break
        if not clipped:
            raise ValueError("cut face triangulation failed (self-touching outline?)")
        guard += 1
        if guard > 1_000_000:
            raise ValueError("cut face triangulation did not finish")
    if len(idx) == 3:
        tris.append(tuple(idx))
    return [t for t in tris if len({t[0], t[1], t[2]}) == 3]


# ----------------------------------------------------------------------------- checks
def check_closed(tris):
    """Number of directed edges without an opposite twin (0 = watertight)."""
    edges, _ = open_edges(tris)
    return len(edges)


def components(tris):
    """Groups of triangle indices connected through shared edges."""
    parent = list(range(len(tris)))

    def find(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i

    owner = {}
    for i, t in enumerate(tris):
        for j in range(3):
            ka, kb = key(t[j]), key(t[(j + 1) % 3])
            e = (ka, kb) if ka < kb else (kb, ka)
            if e in owner:
                ra, rb = find(i), find(owner[e])
                if ra != rb:
                    parent[ra] = rb
            else:
                owner[e] = i
    groups = {}
    for i in range(len(tris)):
        groups.setdefault(find(i), []).append(i)
    return list(groups.values())


# ------------------------------------------------------------------------ solid query
class ColumnSolid:
    """Inside test for a closed mesh: vertical columns on a `step` grid, each holding the sorted z
    where its centre line crosses the surface. A point is inside when an odd number of crossings
    lie below it in its column. Exact in z, `step`/2 in x/y. Column centres are nudged off the
    grid so a centre line never runs exactly through a mesh edge."""

    JX, JY = 1.234567e-4, 3.0517578e-4      # different, so diagonal edges are missed too

    def __init__(self, tris, step=0.5):
        self.step = step
        xs = [p[0] for t in tris for p in t]
        ys = [p[1] for t in tris for p in t]
        zs = [p[2] for t in tris for p in t]
        self.bbox = (min(xs), max(xs), min(ys), max(ys), min(zs), max(zs))
        self.x0 = self.bbox[0] - step
        self.y0 = self.bbox[2] - step
        buckets = {}
        for t in tris:
            (ax, ay, _), (bx, by, _), (cx, cy, _) = t
            if abs((bx - ax) * (cy - ay) - (by - ay) * (cx - ax)) < 1e-12:
                continue                                     # vertical face: no column crosses it
            i0 = math.ceil((min(ax, bx, cx) - self.x0 - self.JX) / step - 0.5)
            i1 = math.floor((max(ax, bx, cx) - self.x0 - self.JX) / step - 0.5)
            j0 = math.ceil((min(ay, by, cy) - self.y0 - self.JY) / step - 0.5)
            j1 = math.floor((max(ay, by, cy) - self.y0 - self.JY) / step - 0.5)
            for i in range(i0, i1 + 1):
                for j in range(j0, j1 + 1):
                    buckets.setdefault((i, j), []).append(t)
        self.cols = {}
        self.odd = 0
        for (i, j), ts in buckets.items():
            px = self.x0 + (i + 0.5) * step + self.JX
            py = self.y0 + (j + 0.5) * step + self.JY
            hits = []
            for t in ts:
                z = _ray_z(t, px, py)
                if z is not None:
                    hits.append(z)
            if len(hits) % 2:
                self.odd += 1                                # grazing hit: drop the top one
                hits.sort()
                hits.pop()
            if hits:
                hits.sort()
                self.cols[(i, j)] = hits

    def inside(self, p):
        b = self.bbox
        if not (b[0] <= p[0] <= b[1] and b[2] <= p[1] <= b[3] and b[4] <= p[2] <= b[5]):
            return False
        zs = self.cols.get((math.floor((p[0] - self.x0) / self.step), math.floor((p[1] - self.y0) / self.step)))
        if not zs:
            return False
        return bisect.bisect_right(zs, p[2]) % 2 == 1


def _ray_z(t, px, py):
    """z where the vertical line through (px, py) crosses triangle t, or None."""
    (ax, ay, az), (bx, by, bz), (cx, cy, cz) = t
    d = (by - cy) * (ax - cx) + (cx - bx) * (ay - cy)
    if abs(d) < 1e-15:
        return None
    l1 = ((by - cy) * (px - cx) + (cx - bx) * (py - cy)) / d
    l2 = ((cy - ay) * (px - cx) + (ax - cx) * (py - cy)) / d
    l3 = 1.0 - l1 - l2
    if l1 < 0 or l2 < 0 or l3 < 0:
        return None
    return l1 * az + l2 * bz + l3 * cz


# ------------------------------------------------------------------------- test shapes
def tube_z(r_out, r_in, z0, z1, n=24, x=0.0, y=0.0):
    """Closed mesh: a round tube along Z (n-sided), for cap-with-hole tests."""
    def ring(r, z):
        return [(x + r * math.cos(2 * math.pi * i / n), y + r * math.sin(2 * math.pi * i / n), z) for i in range(n)]
    ob, ot, ib, it = ring(r_out, z0), ring(r_out, z1), ring(r_in, z0), ring(r_in, z1)
    tris = []
    for i in range(n):
        j = (i + 1) % n
        tris += [(ob[i], ob[j], ot[j]), (ob[i], ot[j], ot[i])]       # outer wall, facing out
        tris += [(ib[i], it[j], ib[j]), (ib[i], it[i], it[j])]       # inner wall, facing the bore
        tris += [(ot[i], ot[j], it[j]), (ot[i], it[j], it[i])]       # top annulus
        tris += [(ob[i], ib[j], ob[j]), (ob[i], ib[i], ib[j])]       # bottom annulus
    return tris


def prism_xz(profile, y0, y1):
    """Closed mesh: a simple polygon in the XZ plane (list of (x, z)) extruded from y0 to y1."""
    keys = list(range(len(profile)))
    p2 = {i: profile[i] for i in keys}
    if _area(keys, p2) < 0:
        keys.reverse()
    faces = _earclip(keys, p2)
    tris = []
    for a, b, c in faces:
        A0, B0, C0 = [(p2[k][0], y0, p2[k][1]) for k in (a, b, c)]
        A1, B1, C1 = [(p2[k][0], y1, p2[k][1]) for k in (a, b, c)]
        tris.append((A0, B0, C0))
        tris.append((A1, C1, B1))
    m = len(keys)
    for i in range(m):
        a, b = p2[keys[i]], p2[keys[(i + 1) % m]]
        a0, b0 = (a[0], y0, a[1]), (b[0], y0, b[1])
        a1, b1 = (a[0], y1, a[1]), (b[0], y1, b[1])
        tris.append((a0, a1, b1))
        tris.append((a0, b1, b0))
    if volume(tris) < 0:
        tris = [(t[0], t[2], t[1]) for t in tris]
    return tris
