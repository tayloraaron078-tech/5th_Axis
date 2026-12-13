#!/usr/bin/env python3
"""
chunk4axis.py - chunked (multidirectional) printing for the tilt head (B) + turntable (C).

Plan: Forca HQ projects/orca-regional-supports/PLAN_multidirectional.md (stage 0).
Pure Python 3, no extra packages. Imports gen4axis.Machine for the tip <-> carriage math.

    python chunk4axis.py selftest                   -> runs the math checks, exits 1 on a failure
    python chunk4axis.py elbow                      -> models/elbow.stl + models/elbow.chunks.json
    python chunk4axis.py solve models/x.chunks.json -> prints B/C and the frame of every chunk
    python chunk4axis.py cut models/x.stl models/x.chunks.json
        -> models/x.chunk<k>_<name>.stl (one per chunk, each in its own frame) + models/x.cut.json
    python chunk4axis.py map models/x.cut.json chunk0.gcode chunk1.gcode ... [--bed] [--tip-view]
        -> models/x_chunks.gcode (one machine file) [+ x_chunks_tipview.gcode]
    python chunk4axis.py check models/x_chunks.gcode models/x.cut.json
        -> report; exit 0 = passed, 1 = a problem (run it on every mapped file before printing)

Stage 0 is complete: kinematics with C, the B/C solver, the chunk frame, transitions, forward replay,
`cut`, `map`, `check`. A passed check is only as good as head_model.json (rough, from CAD, not
measured on the printer): air-run every new kind of print with the nozzle cold.

Using `check`
  Reads the machine settings map used from the file's '; chunk4axis-rig' line, the chunk STLs named
  in the cut file, and head_model.json (every part grown by --margin, default 1 mm). Replays every
  move by forward kinematics and reports:
  - each chunk's extruded tips that land more than --tip-tol outside that chunk's mesh (Forca's
    skirt / brim, and anything on the base's first layer, are counted apart: expected),
  - machine limits (carriage X/Y/Z, |B| <= the B range, |C| <= --c-limit for the table cable),
  - the fastest Z the file asks for and a print time with the Z cap,
  - head collisions: the head is posed every --pose-step mm of tip travel and every degree of B / C,
    and its parts' surface points are tested against the bed, the table (a solid cylinder up to its
    top), every finished chunk, and the chunk being printed up to its current layer. The hot-end
    parts (tilt:true) skip the chunk being printed (that is Forca's normal printing); the parts that
    do not tilt (bracket, plate, motor, gantry) do not.

Using `map`
  Slice every chunk STL in Forca on its own plate (unmoved), relative E, no arc fitting, no firmware
  retraction; brim / skirt only on chunk 0. Export one G-code per plate and pass them in chunk order.
  map refuses a file whose extrusion is not centred on the plate, whose height or footprint does not
  match its chunk, or (above the base) that is wider than its chunk (brim / skirt in the air).
  Inside a chunk every Forca point goes through the rigid chunk -> machine map (B, C fixed), E and
  F unchanged except F lowered so Z never exceeds --max-z-speed (Klipper would slow it anyway; this
  keeps the time estimate honest). Forca's own approach (moves before its first extrusion, including
  the E-5 / E+5 it opens a plate with) is replaced by a transition: retract (if not already), back
  off along the nozzle, lift the carriage to --safe-clearance above the highest printed tip, turn
  B / C up there, travel over, come down, approach along the new nozzle axis, unretract.
  Start = gen4axis's self-homing start and prime line, on the bed --table-radius + 60 mm in front of
  the table centre (the parts behind the nozzle reach ~53 mm back: check caught Y = edge - 15). Bed temperatures are
  Forca's unless --bed-temp forces them (0 once the bed heater is retired). C words are written only when a chunk needs the table turned; --bed refuses that.

Using `cut`
  The STL must be closed (watertight) and in the TABLE frame: origin on the C axis at the table
  top, bottom on z = 0. Chunk k is the part of the model on the far side of plane k (the side the
  normal points to) minus the later chunks; chunk 0 (the base) is what is left. Each chunk STL is
  turned so its direction is +Z with the cut face on z = 0, and centred on the plate (bounding
  box), because Forca centres an imported object: import each one on its own plate WITHOUT moving
  or rotating it. x.cut.json records B, C and where each cut-plane point sits on the plate
  ("plane_at"); `map` will read it.
  Checks (cut refuses on a failure): every chunk closed, chunk volumes add up to the model, no
  chunk empty, every separate piece of a chunk k > 0 touches its own cut face (a piece floating in
  the air would look "on the bed" to Forca), and the base sits on the table.

Frames
  table frame  p: origin on the C axis at the table top, Z up, X/Y as the machine at C = 0.
  machine tip  m = Rz(s_C * C) p + (Xc, Yc, Zt0)       (s_C = measured sign, +1 or -1)
  carriage     X = mx - arm sin B,  Y = my,  Z = mz - arm_z (1 - cos B)      (gen4axis.Machine)
  nozzle axis  n(B) = (-sin B, 0, cos B)   (tip -> pivot; +B swings the tip toward +X)
  chunk frame  q: what Forca slices. The chunk's direction d is +Z, its cut face is z = 0, and its
               plane point sits at the plate position (px, py, 0). Chosen so that the whole chain is
                   m = Ry(-B) (q - plate) + Rz(s_C C) o + (Xc, Yc, Zt0)
               i.e. chunk Y IS machine Y: lines along chunk Y never move Z (Z-speed cap, plan 4.4).
               In the table frame: p = Rz(-s_C C) Ry(-B) (q - plate) + o.
  So inside a chunk the map q -> m is rigid and the carriage offset is constant: Forca's
  extrusion, seams and straight lines survive unchanged. Only transitions move B or C.

Chunk file  models/<name>.chunks.json:
  {"plate": [150, 150],
   "chunks": [{"name": "base", "normal": [0, 0, 1], "point": [0, 0, 0]},
              {"name": "arm",  "normal": [0.7071, 0, 0.7071], "point": [0, 0, 30], "parent": "base"}]}
  normal = chunk direction d (away from the parent), point = a point on the cut plane, both in the
  table frame (mm). Optional per chunk: "B", "C" to force a solution.
"""

import argparse
import json
import math
import os
import re
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from gen4axis import Machine  # noqa: E402
import gen4axis as g4  # noqa: E402
from bend4axis import read_stl, write_stl, FlatGcode, parse_flat, make_g4_args  # noqa: E402
import chunkmesh as cm  # noqa: E402

EPS = 1e-9
E_TOL = 1e-3       # mm of filament: retract bookkeeping tolerance (slicer E has 5 decimals)


# ------------------------------------------------------------------ small vector math
def dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def norm(a):
    return math.sqrt(dot(a, a))


def unit(a):
    n = norm(a)
    if n < EPS:
        raise ValueError("zero-length direction")
    return (a[0] / n, a[1] / n, a[2] / n)


def add(a, b):
    return (a[0] + b[0], a[1] + b[1], a[2] + b[2])


def sub(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def rot_z(deg, v):
    r = math.radians(deg)
    c, s = math.cos(r), math.sin(r)
    return (c * v[0] - s * v[1], s * v[0] + c * v[1], v[2])


def rot_y(deg, v):
    """Right-handed rotation about +Y: +Z goes toward +X for positive angles."""
    r = math.radians(deg)
    c, s = math.cos(r), math.sin(r)
    return (c * v[0] + s * v[2], v[1], -s * v[0] + c * v[2])


def wrap180(a):
    return (a + 180.0) % 360.0 - 180.0


def nozzle_axis(b):
    r = math.radians(b)
    return (-math.sin(r), 0.0, math.cos(r))


# --------------------------------------------------------------------------- machine
class Table:
    """The C axis. Centre, top height and sign are placeholders until the C calibration test."""

    def __init__(self, xc=150.0, yc=120.0, top=63.45, sign=1.0):
        if sign not in (1.0, -1.0):
            raise ValueError("C sign must be +1 or -1")
        self.xc, self.yc, self.top, self.sign = xc, yc, top, sign

    def to_machine(self, p, c):
        """Table-frame point -> machine tip at table angle c (deg)."""
        return add(rot_z(self.sign * c, p), (self.xc, self.yc, self.top))

    def to_table(self, m, c):
        return rot_z(-self.sign * c, sub(m, (self.xc, self.yc, self.top)))


class Rig:
    """Machine (tip <-> carriage, limits) + Table (C). b_limit is the B print range (plan 4.3)."""

    def __init__(self, machine, table, b_limit=90.0):
        self.m, self.t, self.b_limit = machine, table, b_limit

    def carriage(self, tip, b):
        return self.m.carriage(tip[0], tip[1], tip[2], b)

    def tip_from_carriage(self, x, y, z, b):
        r = math.radians(b)
        return (x + self.m.arm * math.sin(r), y, z + self.m.arm_z * (1.0 - math.cos(r)))

    def forward(self, x, y, z, b, c):
        """Carriage pose -> tip in the table frame (the replay used by `check`)."""
        return self.t.to_table(self.tip_from_carriage(x, y, z, b), c)


# ------------------------------------------------------------------------- B/C solver
def solve_bc(d, b_limit=90.0, c_now=0.0, sign=1.0):
    """All (B, C) that put the nozzle axis along table direction d, best first.

    Prefers B <= 0 (probe-dock wing swings up out of the way, plan 1), then the smaller C move.
    A vertical d keeps the current C. Solutions with |B| > b_limit are dropped.
    """
    d = unit(d)
    h = math.hypot(d[0], d[1])
    theta = math.degrees(math.atan2(h, d[2]))          # 0 = straight up, 180 = straight down
    if h < 1e-12:
        sols = [(0.0, c_now)] if d[2] > 0 else [(-180.0, c_now), (180.0, c_now)]
    else:
        phi = math.degrees(math.atan2(d[1], d[0]))
        # B = -theta: after C, d must point toward +X  ->  sign*C = -phi
        # B = +theta: after C, d must point toward -X  ->  sign*C = 180 - phi
        sols = []
        for b, target in ((-theta, -phi), (theta, 180.0 - phi)):
            c = target / sign
            c = c_now + wrap180(c - c_now)                 # nearest equivalent turn
            sols.append((b, c))
    sols = [s for s in sols if abs(s[0]) <= b_limit + EPS]
    sols.sort(key=lambda s: (s[0] > EPS, abs(s[1] - c_now)))
    return sols


# --------------------------------------------------------------------------- chunks
class Chunk:
    def __init__(self, name, normal, point, plate, b, c, parent=None):
        self.name, self.parent = name, parent
        self.d = unit(normal)
        self.o = tuple(point)
        self.plate = (plate[0], plate[1], 0.0)
        self.b, self.c = b, c

    def to_table(self, q, sign):
        """Chunk frame (Forca G-code coordinates) -> table frame."""
        return add(rot_z(-sign * self.c, rot_y(-self.b, sub(q, self.plate))), self.o)

    def from_table(self, p, sign):
        return add(rot_y(self.b, rot_z(sign * self.c, sub(p, self.o))), self.plate)

    def tip(self, q, table):
        return table.to_machine(self.to_table(q, table.sign), self.c)


def load_chunks(path, rig):
    with open(path, encoding="utf-8") as fh:
        return chunks_from_spec(json.load(fh), rig)


def chunks_from_spec(data, rig):
    plate = data.get("plate", [150.0, 150.0])
    out, c_now = [], 0.0
    names = set()
    for i, ch in enumerate(data["chunks"]):
        name = ch.get("name", f"chunk{i}")
        if name in names:
            raise ValueError(f"duplicate chunk name {name}")
        parent = ch.get("parent")
        if i > 0 and parent not in names:
            raise ValueError(f"chunk {name}: parent {parent!r} must be an earlier chunk")
        names.add(name)
        if "B" in ch and "C" in ch:
            b, c = float(ch["B"]), float(ch["C"])
        else:
            sols = solve_bc(ch["normal"], rig.b_limit, c_now, rig.t.sign)
            if not sols:
                raise ValueError(f"chunk {name}: direction {ch['normal']} needs |B| > {rig.b_limit}")
            b, c = sols[0]
        out.append(Chunk(name, ch["normal"], ch.get("point", [0, 0, 0]), plate, b, c, parent))
        c_now = c
    return out


# ------------------------------------------------------------------------------ cut
def cut_model(tris, chunks, sign, plate):
    """Split the model (table frame) into one closed mesh per chunk, checked.

    Returns a list of dicts: name, tris_table, tris_frame, volume, plane_at, size.
    """
    total = cm.volume(tris)
    if total <= 0:
        raise ValueError("model volume is not positive (inside-out or open STL)")
    if cm.check_closed(tris):
        raise ValueError(f"model is not closed: {cm.check_closed(tris)} open edges (repair the STL first)")
    pieces = [None] * len(chunks)
    remaining = tris
    for k in range(len(chunks) - 1, 0, -1):
        ch = chunks[k]
        pos, remaining = cm.split(remaining, ch.d, ch.o)
        pieces[k] = pos
    pieces[0] = remaining

    out, vsum = [], 0.0
    for k, (ch, piece) in enumerate(zip(chunks, pieces)):
        if not piece:
            raise ValueError(f"chunk {ch.name} is empty: its plane does not cut the model")
        bad = cm.check_closed(piece)
        if bad:
            raise ValueError(f"chunk {ch.name}: {bad} open edges after the cut")
        vol = cm.volume(piece)
        if vol <= 1e-6:
            raise ValueError(f"chunk {ch.name} has no volume ({vol:.4f} mm3)")
        vsum += vol
        # every connected piece must rest on this chunk's own cut face
        for comp in cm.components(piece):
            low = min(dot(sub(p, ch.o), ch.d) for i in comp for p in piece[i])
            if low > 1e-4:
                where = piece[comp[0]][0]
                raise ValueError(f"chunk {ch.name}: a piece near ({where[0]:.1f}, {where[1]:.1f}, {where[2]:.1f}) "
                                 f"floats {low:.2f} mm off its cut face. Another plane cut it loose: "
                                 "move a plane, or add a chunk for it.")
            if low < -1e-4:
                raise ValueError(f"chunk {ch.name}: a piece reaches {-low:.2f} mm behind its cut face")
        # into the chunk frame, then centre the bounding box on the plate
        q0 = [tuple(sub(ch.from_table(p, sign), ch.plate) for p in t) for t in piece]
        xs = [p[0] for t in q0 for p in t]
        ys = [p[1] for t in q0 for p in t]
        zs = [p[2] for t in q0 for p in t]
        cx, cy = (min(xs) + max(xs)) / 2, (min(ys) + max(ys)) / 2
        shift = (plate[0] - cx, plate[1] - cy, 0.0)
        frame = [tuple(add(p, shift) for p in t) for t in q0]
        out.append(dict(name=ch.name, tris_table=piece, tris_frame=frame, volume=vol,
                        plane_at=(shift[0], shift[1]),
                        size=(max(xs) - min(xs), max(ys) - min(ys), max(zs) - min(zs)), zmin=min(zs)))
    zlow = min(p[2] for t in tris for p in t)
    if abs(zlow) > 1e-4:
        raise ValueError(f"the model's bottom is at z = {zlow:.3f}, not on the table (z = 0, table frame)")
    if abs(vsum - total) > 1e-6 * max(1.0, total):
        raise ValueError(f"chunk volumes add up to {vsum:.4f} mm3, the model is {total:.4f} mm3")
    return out, total


def elbow_model(angle=45.0, height=30.0, side=20.0, length=25.0):
    """Stage 1 test part: a side x side column whose top is bevelled square to the arm, and a
    side x side arm leaning `angle` deg toward +X (B -angle), `length` long. Table frame, column
    centred on the C axis. Returns (tris, chunk spec)."""
    if not 10.0 <= angle <= 70.0:
        raise ValueError("elbow angle must be 10..70 deg")
    a = math.radians(angle)
    w = side / 2.0
    d = (math.sin(a), math.cos(a))            # arm direction in (x, z)
    t = (-math.cos(a), math.sin(a))           # across the arm
    o = (0.0, height)
    if height - w * math.tan(a) < 3.0:
        raise ValueError("elbow column too short for this angle (bevel reaches the table)")
    a1 = (o[0] - w * t[0], o[1] - w * t[1])
    a2 = (o[0] + w * t[0], o[1] + w * t[1])
    profile = [(-w, 0.0), (w, 0.0), (w, height - w * math.tan(a)), a1,
               (a1[0] + length * d[0], a1[1] + length * d[1]),
               (a2[0] + length * d[0], a2[1] + length * d[1]), a2, (-w, height + w * math.tan(a))]
    tris = cm.prism_xz(profile, -w, w)
    spec = {"plate": [150, 150],
            "note": f"elbow block (PLAN_multidirectional stage 1): {side:g} mm column, arm at {angle:g} deg "
                    f"toward +X (B -{angle:g}), {length:g} mm long. Made by chunk4axis.py elbow.",
            "chunks": [{"name": "base", "normal": [0, 0, 1], "point": [0, 0, 0]},
                       {"name": "arm", "normal": [round(d[0], 9), 0, round(d[1], 9)],
                        "point": [0, 0, height], "parent": "base"}]}
    return tris, spec


# ----------------------------------------------------------------------- transitions
def transition(rig, tip_from, b_from, c_from, tip_to, b_to, c_to, z_safe, back_off=3.0, n_steps=12):
    """Machine poses (X, Y, Z, B, C) from the end of one chunk to the start of the next.

    tip_from / tip_to are machine-tip points. Order: back off along the old nozzle axis, raise the
    carriage to z_safe, turn C and tilt B up there (B and C never change below z_safe), move over
    the new approach point, come down, approach along the new nozzle axis.
    The head-vs-part check of these poses is `check`'s job (not built yet).
    """
    poses = []
    n_old = nozzle_axis(b_from)
    p = add(tip_from, tuple(back_off * v for v in n_old))
    x, y, z = rig.carriage(p, b_from)
    poses.append((x, y, z, b_from, c_from))
    poses.append((x, y, max(z, z_safe), b_from, c_from))
    for k in range(1, n_steps + 1):
        f = k / n_steps
        b = b_from + (b_to - b_from) * f
        c = c_from + (c_to - c_from) * f
        poses.append((x, y, max(z, z_safe), b, c))
    n_new = nozzle_axis(b_to)
    a = add(tip_to, tuple(back_off * v for v in n_new))
    ax, ay, az = rig.carriage(a, b_to)
    poses.append((ax, ay, max(az, z_safe), b_to, c_to))
    poses.append((ax, ay, az, b_to, c_to))
    tx, ty, tz = rig.carriage(tip_to, b_to)
    poses.append((tx, ty, tz, b_to, c_to))
    return poses


# ------------------------------------------------------------------------------ map
def chunks_from_cut(cut):
    return [Chunk(c["name"], c["normal"], c["point"], c["plane_at"], c["B"], c["C"], c.get("parent"))
            for c in cut["chunks"]]


def first_extrusion(moves):
    """Index of the first move that extrudes WHILE moving. Forca opens a plate with E-5, travel, E+5:
    that unretract is not the first extrusion, and it goes with the dropped approach (map does its own)."""
    for i, (k, d) in enumerate(moves):
        if k == "move" and d[2] and d[2] > 0 and None not in d[0] and \
                any(abs(d[0][j] - d[1][j]) > 1e-12 for j in range(3)):
            return i
    raise ValueError("no extrusion found")


def check_placement(k, name, moves, size, plate, a):
    """The G-code must be this chunk, imported unmoved: extrusion bbox centred on the plate, height
    and footprint matching the chunk STL. Above the base no brim or skirt (it would print in the air)."""
    pts = [d[1] for kind, d in moves if kind == "move" and d[2] and d[2] > 0 and None not in d[1]]
    if not pts:
        raise ValueError(f"chunk {name}: no extrusion in its G-code")
    xs, ys, zs = [p[0] for p in pts], [p[1] for p in pts], [p[2] for p in pts]
    cx, cy = (min(xs) + max(xs)) / 2, (min(ys) + max(ys)) / 2
    off = math.hypot(cx - plate[0], cy - plate[1])
    if off > a.plate_tol:
        raise ValueError(f"chunk {name}: its G-code is centred at X{cx:.2f} Y{cy:.2f}, not on the plate centre "
                         f"X{plate[0]:g} Y{plate[1]:g} ({off:.2f} mm off). Import the chunk STL without moving it "
                         "(or the files are in the wrong order).")
    sx, sy, top = max(xs) - min(xs), max(ys) - min(ys), max(zs)
    if abs(top - size[2]) > a.height_tol:
        raise ValueError(f"chunk {name}: its G-code is {top:.2f} mm tall, the chunk STL {size[2]:.2f} mm "
                         "(wrong file for this chunk, or the object was scaled / rotated in Forca)")
    if sx < size[0] - 2.0 or sy < size[1] - 2.0:
        raise ValueError(f"chunk {name}: its G-code covers {sx:.1f} x {sy:.1f} mm, the chunk {size[0]:.1f} x "
                         f"{size[1]:.1f} mm (wrong file, or rotated in Forca)")
    if k > 0 and (sx > size[0] + 2.0 or sy > size[1] + 2.0):
        raise ValueError(f"chunk {name}: its G-code covers {sx:.1f} x {sy:.1f} mm, more than the chunk "
                         f"{size[0]:.1f} x {size[1]:.1f} mm: brim or skirt above the base would print in the air. "
                         "Turn them off for this plate.")
    return cx, cy


class MapWriter:
    """Machine-move emitter on top of gen4axis.Writer's output list. Positions are carriage XYZ."""

    def __init__(self, rig, w, a, use_c):
        self.rig, self.w, self.a, self.use_c = rig, w, a, use_c
        self.car, self.b, self.c = None, 0.0, 0.0
        self.f = None                     # F last written to the file (mm/min)
        self.retracted = 0.0              # mm of filament pulled back right now
        self.max_tip_z = rig.t.top        # highest machine tip z printed so far (and the table top)
        self.seconds = 0.0
        self.capped = 0
        self.e_body = 0.0
        self.tip_view = []                # (x, y, z, e, f, comment) at C = 0, for Forca's viewer
        self.b_seen, self.c_seen = [0.0, 0.0], [0.0, 0.0]

    def _f(self, f):
        if f is not None and (self.f is None or abs(f - self.f) > 0.5):
            self.f = f
            return f" F{f:.0f}"
        return ""

    def move(self, car, e=None, f=None):
        x, y, z = car
        f = f if f is not None else self.f
        fo = f
        if self.car is not None and f:
            d = math.dist(self.car, car)
            dz = abs(z - self.car[2])
            if d > 1e-9 and dz > 1e-9 and f / 60.0 * dz / d > self.a.max_z_speed:
                fo = self.a.max_z_speed * 60.0 * d / dz
                self.capped += 1
            if d > 1e-9:
                self.seconds += d / (fo / 60.0)
        s = f"G1 X{x:.3f} Y{y:.3f} Z{z:.3f}"
        if e is not None:
            s += f" E{e:.5f}"
        self.w.emit(s + self._f(fo))
        self.car = car

    def turn(self, b, c):
        """B and/or C only, carriage still."""
        s = "G1"
        if abs(b - self.b) > 1e-9:
            s += f" B{b + self.a.b_trim:.3f}"
            self.seconds += abs(b - self.b) / (self.a.bc_speed / 60.0)
        if self.use_c and abs(c - self.c) > 1e-9:
            s += f" C{c:.3f}"
            self.seconds += abs(c - self.c) / (self.a.bc_speed / 60.0)
        if s != "G1":
            self.w.emit(s + self._f(self.a.bc_speed))
        self.b, self.c = b, c
        self.b_seen = [min(self.b_seen[0], b), max(self.b_seen[1], b)]
        self.c_seen = [min(self.c_seen[0], c), max(self.c_seen[1], c)]

    def e_only(self, e, f=None):
        self.w.emit(f"G1 E{e:.5f}" + self._f(f))
        self.retracted = max(0.0, self.retracted - e)
        if self.retracted < E_TOL:          # slicer E is rounded to 5 decimals: drop the residue
            self.retracted = 0.0

    def retract(self):
        if self.retracted < E_TOL and self.a.retract > 0:
            self.e_only(-self.a.retract, self.a.retract_speed * 60.0)

    def unretract(self):
        if self.retracted >= E_TOL:
            self.e_only(self.retracted, self.a.retract_speed * 60.0)

    def go(self, tip_to, b_to, c_to):
        """Checked transition from where the head is to tip_to at (b_to, c_to)."""
        tip_from = self.rig.tip_from_carriage(*self.car, self.b)
        z_safe = max(self.max_tip_z, tip_from[2], tip_to[2]) + self.a.safe_clearance
        self.retract()
        travel = self.a.travel_speed * 60.0
        for x, y, z, b, c in transition(self.rig, tip_from, self.b, self.c, tip_to, b_to, c_to, z_safe,
                                        back_off=self.a.back_off):
            if abs(b - self.b) > 1e-9 or abs(c - self.c) > 1e-9:
                if math.dist((x, y, z), self.car) > 1e-9:
                    raise RuntimeError("transition turns B/C while moving")      # transition() guarantees this
                self.turn(b, c)
            elif math.dist((x, y, z), self.car) > 1e-9:
                self.move((x, y, z), f=travel)
        self.unretract()


def emit_chunk(mw, k, ch, moves, path):
    a, rig, w = mw.a, mw.rig, mw.w
    i0 = first_extrusion(moves)
    q0 = moves[i0][1][0]
    w.comment(f"---- chunk {k} {ch.name}: B {ch.b:+.3f} C {ch.c:+.3f}, from {os.path.basename(path)}")
    mw.go(ch.tip(q0, rig.t), ch.b, ch.c)
    cur_f = None
    for i, (kind, d) in enumerate(moves):
        if kind == "comment":
            w.comment(f"{ch.name}: {d}")
            mw.tip_view.append(("comment", d))
            continue
        if kind == "raw":
            if a.bed_temp is not None and re.match(r"M1(40|90)\b", d):
                d = f"{d.split()[0]} S{int(a.bed_temp)}"    # --bed-temp given: it overrides Forca's later-layer temp
            w.emit(d)
            continue
        p_from, p_to, e, f = d
        if f is not None:
            cur_f = f
        if i < i0:
            continue          # the slicer's own approach: replaced by the transition above
        if e is not None and all(abs(p_from[j] - p_to[j]) < 1e-12 for j in range(3)):
            mw.e_only(e, cur_f)
            continue
        if e is not None and e > 0 and mw.retracted >= E_TOL:
            raise ValueError(f"chunk {ch.name}: extrusion while {mw.retracted:.3f} mm retracted (slicer E bookkeeping?)")
        tip = ch.tip(p_to, rig.t)
        try:
            car = rig.carriage(tip, ch.b)
        except ValueError as exc:
            raise ValueError(f"chunk {ch.name}, Forca point X{p_to[0]:.2f} Y{p_to[1]:.2f} Z{p_to[2]:.2f}: {exc}")
        mw.move(car, e, cur_f)
        if e is not None and e < 0:
            mw.retracted -= e
        if e is not None and e > 0:
            mw.e_body += e
            mw.max_tip_z = max(mw.max_tip_z, tip[2])
        p = add(ch.to_table(p_to, rig.t.sign), (rig.t.xc, rig.t.yc, rig.t.top))
        mw.tip_view.append(("move", (p, e, cur_f)))


def write_tip_view(path, mw):
    """Plain 3-axis G-code of the nozzle tip with the table at C = 0: open it in Forca's G-code
    viewer, it must look like the whole model (no B/C, not for printing)."""
    out = ["; tip view from chunk4axis.py map: NOT FOR PRINTING (tip positions, table at C = 0)", "G90", "M83"]
    f_last = None
    for kind, d in mw.tip_view:
        if kind == "comment":
            if d.startswith("TYPE:") or d.startswith("LAYER_CHANGE"):
                out.append(";" + d)
            continue
        p, e, f = d
        s = f"G1 X{p[0]:.3f} Y{p[1]:.3f} Z{p[2]:.3f}"
        if e is not None and e > 0:
            s += f" E{e:.5f}"
        if f and f != f_last:
            s += f" F{f:.0f}"
            f_last = f
        out.append(s)
    with open(path, "w", encoding="utf-8", newline="\n") as fh:
        fh.write("\n".join(out) + "\n")


def map_chunks(a, rig, cut, gcode_paths):
    """Returns (lines, summary) for the machine file."""
    chunks = chunks_from_cut(cut)
    if len(gcode_paths) != len(chunks):
        raise ValueError(f"{len(chunks)} chunks in the cut file but {len(gcode_paths)} G-code files given "
                         "(one per chunk, in chunk order)")
    if float(cut.get("c_sign", 1.0)) != rig.t.sign:
        raise ValueError("the cut file was made with the other --c-sign: run cut again")
    use_c = any(abs(ch.c) > 1e-9 for ch in chunks)
    if use_c and a.bed:
        raise ValueError("a chunk needs the table turned (C != 0) but --bed says there is no table")
    for ch in chunks:
        if abs(ch.b) > rig.b_limit + EPS:
            raise ValueError(f"chunk {ch.name}: B {ch.b:.2f} is past the B print range {rig.b_limit}")
    plate = cut.get("plate", [150.0, 150.0])
    parsed, temps, pa = [], None, None
    for k, (ch, path) in enumerate(zip(chunks, gcode_paths)):
        fg = FlatGcode(path)
        # Forca's pressure advance sits in the start part, which map replaces: carry it over, same for all chunks
        pa_k = next((ln.split(";", 1)[0].strip() for ln in fg.lines if ln.startswith("SET_PRESSURE_ADVANCE")), None)
        if k == 0:
            pa = pa_k
        elif pa_k != pa:
            raise ValueError(f"chunk {ch.name} was sliced with another pressure advance than chunk 0 "
                             f"({pa_k} vs {pa})")
        moves, _ = parse_flat(fg)
        check_placement(k, ch.name, moves, cut["chunks"][k]["size"], plate, a)
        parsed.append(moves)
        if temps is None:
            temps = fg.temps
        elif fg.temps.get("EXTRUDER_TEMP", fg.temps.get("M104")) != temps.get("EXTRUDER_TEMP", temps.get("M104")):
            raise ValueError(f"chunk {ch.name} was sliced with another nozzle temperature than chunk 0")

    ga = make_g4_args(a, temps or {})
    w = g4.Writer(rig.m, ga)
    xc, yc = rig.t.xc, rig.t.yc
    # The prime line is on the bed in front of the table (-Y). The cradle, rotor and pivot bracket sit up to
    # ~53 mm behind the nozzle (+Y) and below the table top while the nozzle is at the bed, so the line
    # has to be that far clear of the table edge (check found it: Y = edge - 15 put the rotor in the table).
    py = yc - (a.table_radius + 60.0 if a.table_radius > 0 else 40.0)
    if py < rig.m.lims["Y"][0] + 1.0:
        raise ValueError(f"no room for the prime line in front of the table (Y{py:.1f}); move the table centre")
    prime_from, prime_to = (xc - 30.0, py), (xc + 30.0, py)
    g4.write_start(w, ga, prime_from, prime_to, f"chunk4axis map ({len(chunks)} chunks)")
    if pa:
        w.emit(pa)
    mw = MapWriter(rig, w, a, use_c)
    mw.car = rig.carriage((prime_to[0], prime_to[1], 0.3), 0.0)
    mw.f = None
    for k, (ch, moves, path) in enumerate(zip(chunks, parsed, gcode_paths)):
        emit_chunk(mw, k, ch, moves, path)
    # end: retract, back off along the nozzle, lift clear, head upright (the table stays where it is)
    w.comment("end")
    mw.retract()
    tip = rig.tip_from_carriage(*mw.car, mw.b)
    away = add(tip, tuple(a.back_off * v for v in nozzle_axis(mw.b)))
    mw.move(rig.carriage(away, mw.b), f=a.travel_speed * 60.0)
    z_safe = max(mw.max_tip_z, away[2]) + a.safe_clearance
    mw.move((mw.car[0], mw.car[1], max(mw.car[2], z_safe)), f=a.travel_speed * 60.0)
    mw.turn(0.0, mw.c)
    w.emit("M104 S0")
    w.emit("M140 S0")
    w.emit("M107")
    w.comment("Motors stay enabled so the head can't swing. idle_timeout turns them off later.")

    e_total = w.e_total + mw.e_body
    summary = [
        f"chunk4axis map: {len(chunks)} chunks from {cut.get('source_stl', '?')}: "
        + ", ".join(f"{ch.name} B{ch.b:+.1f}" + (f" C{ch.c:+.1f}" if use_c else "") for ch in chunks),
        f"table centre X{xc:g} Y{yc:g}, top Z{rig.t.top:g}" + (" (bare bed)" if a.bed else "")
        + f"; arm {rig.m.arm} / arm_z {rig.m.arm_z}; B range {mw.b_seen[0]:+.1f}..{mw.b_seen[1]:+.1f}"
        + (f", C range {mw.c_seen[0]:+.1f}..{mw.c_seen[1]:+.1f}" if use_c else ", C not used (no C words)"),
        f"Z capped at {a.max_z_speed:g} mm/s: {mw.capped} moves slowed (Klipper would do the same); "
        f"time ~{mw.seconds / 3600:.2f} h (no acceleration, body + transitions)",
        f"filament {e_total:.1f} mm (~{e_total * g4.FIL_AREA * 1.24 / 1000:.2f} g PLA); nozzle {ga.nozzle_temp} C, "
        f"bed {ga.bed_temp} C",
        "Run chunk4axis.py check on this file before printing, then air-run it with the nozzle cold.",
    ]
    if use_c:
        summary.append("uses the C axis: Klipper must have the table registered as G-code axis C and homed.")
    summary.append("chunk4axis-rig " + json.dumps({
        "arm": rig.m.arm, "arm_z": rig.m.arm_z, "xc": rig.t.xc, "yc": rig.t.yc, "top": rig.t.top,
        "sign": rig.t.sign, "radius": a.table_radius, "bed": bool(a.bed), "b_trim": a.b_trim,
        "b_limit": rig.b_limit, "max_z_speed": a.max_z_speed}))
    return w.out, summary, mw


def cmd_map(a, rig):
    with open(a.cut, encoding="utf-8") as fh:
        cut = json.load(fh)
    lines, summary, mw = map_chunks(a, rig, cut, a.gcode)
    out = a.out or os.path.splitext(a.cut)[0].removesuffix(".cut") + "_chunks.gcode"
    with open(out, "w", encoding="utf-8", newline="\n") as fh:
        fh.write("\n".join(["; " + s for s in summary] + lines) + "\n")
    print(f"wrote {out}")
    for s in summary:
        print("  " + s)
    if a.tip_view:
        tv = os.path.splitext(out)[0] + "_tipview.gcode"
        write_tip_view(tv, mw)
        print(f"wrote {tv} (open in Forca's G-code viewer: must look like the whole model)")
    return 0


# ---------------------------------------------------------------------------- check
def _box_surface(mn, mx, step):
    n = [max(1, math.ceil((mx[i] - mn[i]) / step)) for i in range(3)]
    g = [[mn[i] + (mx[i] - mn[i]) * k / n[i] for k in range(n[i] + 1)] for i in range(3)]
    pts = set()
    for i in range(3):
        j, k = [x for x in range(3) if x != i]
        for v in (mn[i], mx[i]):
            for a_ in g[j]:
                for b_ in g[k]:
                    p = [0.0, 0.0, 0.0]
                    p[i], p[j], p[k] = v, a_, b_
                    pts.add(tuple(p))
    return list(pts)


class Head:
    """Head parts as surface sample points in the pivot frame (head_model.json), grown by margin."""

    def __init__(self, path, margin=1.0, step=2.0):
        with open(path, encoding="utf-8") as fh:
            data = json.load(fh)
        self.bed = data.get("bed", {"x": [0, 300], "y": [-20, 290]})
        self.parts = []
        for p in data["parts"]:
            if p.get("collide", True) is False:
                continue
            part = {"name": p["name"], "tilt": bool(p.get("tilt")), "xworld": p.get("xWorld")}
            if p.get("type") == "cyl":
                r, (cu, cw) = p["r"] + margin, p["c"]
                y0, y1 = p["y"][0] - margin, p["y"][1] + margin
                na = max(12, math.ceil(2 * math.pi * r / step))
                ny = max(1, math.ceil((y1 - y0) / step))
                ys = [y0 + (y1 - y0) * k / ny for k in range(ny + 1)]
                pts = [(cu + r * math.cos(2 * math.pi * i / na), y, cw + r * math.sin(2 * math.pi * i / na))
                       for i in range(na) for y in ys]
                for rr in [r * k / max(1, math.ceil(r / step)) for k in range(max(1, math.ceil(r / step)))]:
                    nn = max(6, math.ceil(2 * math.pi * rr / step))
                    pts += [(cu + rr * math.cos(2 * math.pi * i / nn), y, cw + rr * math.sin(2 * math.pi * i / nn))
                            for i in range(nn) for y in (y0, y1)]
                part["samples"] = pts
                part["corners"] = [(cu + sx * r, y, cw + sz * r) for sx in (-1, 1) for sz in (-1, 1) for y in (y0, y1)]
            else:
                mn = [p["min"][i] - margin for i in range(3)]
                mx = [p["max"][i] + margin for i in range(3)]
                if part["xworld"]:
                    # a beam along world X: cross-section outline in (y, w); x is filled in per pose
                    ny = max(1, math.ceil((mx[1] - mn[1]) / step))
                    nw = max(1, math.ceil((mx[2] - mn[2]) / step))
                    yz = set()
                    for k in range(ny + 1):
                        yy = mn[1] + (mx[1] - mn[1]) * k / ny
                        yz.add((yy, mn[2]))
                        yz.add((yy, mx[2]))
                    for k in range(nw + 1):
                        ww = mn[2] + (mx[2] - mn[2]) * k / nw
                        yz.add((mn[1], ww))
                        yz.add((mx[1], ww))
                    part["yz"] = list(yz)
                    part["corners"] = [(0.0, y, w) for y in (mn[1], mx[1]) for w in (mn[2], mx[2])]
                else:
                    part["samples"] = _box_surface(mn, mx, step)
                    part["corners"] = [(u, y, w) for u in (mn[0], mx[0]) for y in (mn[1], mx[1]) for w in (mn[2], mx[2])]
            self.parts.append(part)


def _rig_from_file(lines):
    for ln in lines[:40]:
        if ln.startswith("; chunk4axis-rig "):
            return json.loads(ln[len("; chunk4axis-rig "):])
    raise ValueError("no '; chunk4axis-rig' line in the file: check only reads files written by chunk4axis.py map")


class Checker:
    def __init__(self, a, cut, cut_dir, lines):
        self.a = a
        r = _rig_from_file(lines)
        self.cfg = r
        if a.max_z_speed is None:
            a.max_z_speed = r["max_z_speed"]
        self.rig = Rig(Machine(r["arm"], r["b_limit"], arm_z=r["arm_z"]),
                       Table(r["xc"], r["yc"], r["top"], r["sign"]), r["b_limit"])
        self.chunks = chunks_from_cut(cut)
        self.solids = []
        for ch, c in zip(self.chunks, cut["chunks"]):
            frame = read_stl(os.path.join(cut_dir, c["stl"]))
            table = [tuple(ch.to_table(q, r["sign"]) for q in t) for t in frame]
            self.solids.append(cm.ColumnSolid(table, a.solid_step))
        self.head = Head(a.head, a.margin)
        self.events = {}            # (part, what) -> list of [first_line, last_line, poses, last_pose]
        self.n_pose = 0
        self.limit_bad = []
        self.tips = {ch.name: {"n": 0, "out": 0, "worst": 0.0, "brim": 0, "where": None} for ch in self.chunks}

    # ---- obstacles
    def pose_hits(self, X, Y, Z, B, C, k, own_z, done):
        """Hits for one head pose. done = number of finished chunks; k / own_z = chunk being
        printed (its own plastic up to chunk height own_z counts for the parts that do not tilt)."""
        rig, cfg, hits = self.rig, self.cfg, []
        arm_z = rig.m.arm_z
        th = math.radians(-B)
        c_, s_ = math.cos(th), math.sin(th)
        cr, sr = math.cos(math.radians(-cfg["sign"] * C)), math.sin(math.radians(-cfg["sign"] * C))
        xc, yc, top, R = cfg["xc"], cfg["yc"], cfg["top"], cfg["radius"]
        table = not cfg["bed"] and R > 0
        bedx, bedy = self.head.bed["x"], self.head.bed["y"]
        cands_all = [(j, self.solids[j]) for j in range(done)]
        if own_z is not None:
            cands_all.append((k, self.solids[k]))

        def to_m(u, y, w, part):
            if part["tilt"]:
                u, w = u * c_ + w * s_, -u * s_ + w * c_
            return (u if part["xworld"] else X + u, Y + y, Z + arm_z + w)

        def to_t(m):
            dx, dy = m[0] - xc, m[1] - yc
            return (cr * dx - sr * dy, sr * dx + cr * dy, m[2] - top)

        for part in self.head.parts:
            if part["xworld"]:
                xs = part["xworld"]
                cm_ = [to_m(x, y, w, part) for x in xs for (_, y, w) in part["corners"]]
            else:
                cm_ = [to_m(*q, part) for q in part["corners"]]
            lo = [min(p[i] for p in cm_) for i in range(3)]
            hi = [max(p[i] for p in cm_) for i in range(3)]
            near_bed = lo[2] < 0.0
            near_table = table and lo[2] < top and hi[0] > xc - R and lo[0] < xc + R and hi[1] > yc - R and lo[1] < yc + R
            # part box in the table frame (rotate its machine box corners)
            tc = [to_t((x, y, z)) for x in (lo[0], hi[0]) for y in (lo[1], hi[1]) for z in (lo[2], hi[2])]
            tlo = [min(p[i] for p in tc) for i in range(3)]
            thi = [max(p[i] for p in tc) for i in range(3)]
            cands = []
            for j, sol in cands_all:
                if j == k and own_z is not None and part["tilt"]:
                    continue                     # the hot end over its own layers is Forca's normal printing
                b = sol.bbox
                if thi[0] < b[0] or tlo[0] > b[1] or thi[1] < b[2] or tlo[1] > b[3] or thi[2] < b[4] or tlo[2] > b[5]:
                    continue
                cands.append((j, sol))
            if not (near_bed or near_table or cands):
                continue
            if part["xworld"]:
                x_lo, x_hi = max(part["xworld"][0], lo[0]), min(part["xworld"][1], hi[0])
                if cands or near_table:
                    xs_need = []
                    for _, sol in cands:
                        b = sol.bbox
                        rad = math.hypot(max(abs(b[0]), abs(b[1])), max(abs(b[2]), abs(b[3])))
                        xs_need.append((xc - rad - 2, xc + rad + 2))
                    if near_table:
                        xs_need.append((xc - R - 2, xc + R + 2))
                    x_lo = max(x_lo, min(v[0] for v in xs_need))
                    x_hi = min(x_hi, max(v[1] for v in xs_need))
                nx = max(1, math.ceil((x_hi - x_lo) / 2.0))
                samples = ((x_lo + (x_hi - x_lo) * i / nx, y, w) for i in range(nx + 1) for (y, w) in part["yz"])
            else:
                samples = part["samples"]
            hit = None
            for q in samples:
                m = to_m(*q, part)
                if near_bed and m[2] < -0.05 and bedx[0] <= m[0] <= bedx[1] and bedy[0] <= m[1] <= bedy[1]:
                    hit = "bed"
                    break
                if near_table and m[2] < top - 0.05 and math.hypot(m[0] - xc, m[1] - yc) < R:
                    hit = "table"
                    break
                if cands:
                    t = to_t(m)
                    for j, sol in cands:
                        if sol.inside(t):
                            if j == k and own_z is not None and \
                                    self.chunks[k].from_table(t, cfg["sign"])[2] > own_z + 1e-6:
                                continue                 # not printed yet
                            hit = "chunk " + self.chunks[j].name
                            break
                    if hit:
                        break
            if hit:
                hits.append((part["name"], hit))
        return hits

    def record(self, hits, line_no):
        self.n_pose += 1
        for key in hits:
            ev = self.events.setdefault(key, [])
            if ev and self.n_pose - ev[-1][3] <= 300:
                ev[-1][1], ev[-1][3] = line_no, self.n_pose
                ev[-1][2] += 1
            else:
                ev.append([line_no, line_no, 1, self.n_pose])

    # ---- extruded tips against the chunk meshes
    DIRS = [(dx, dy, dz) for dx in (-1, 0, 1) for dy in (-1, 0, 1) for dz in (-1, 0, 1) if (dx, dy, dz) != (0, 0, 0)]

    def tip_check(self, k, tip_t, first_layer_z, line_no, kind=""):
        ch, sol = self.chunks[k], self.solids[k]
        st = self.tips[ch.name]
        st["n"] += 1
        if sol.inside(tip_t):
            return
        if k == 0 and (kind in ("Skirt", "Brim") or
                       ch.from_table(tip_t, self.cfg["sign"])[2] <= first_layer_z + 1e-6):
            st["brim"] += 1                      # Forca's skirt / brim (or anything on the base's first layer)
            return
        dist = None
        for r in (0.25, 0.5, 1.0, 2.0, 4.0):
            for d in self.DIRS:
                L = math.sqrt(d[0] ** 2 + d[1] ** 2 + d[2] ** 2)
                if sol.inside((tip_t[0] + r * d[0] / L, tip_t[1] + r * d[1] / L, tip_t[2] + r * d[2] / L)):
                    dist = r
                    break
            if dist is not None:
                break
        dist = 99.0 if dist is None else dist
        if dist > self.a.tip_tol:
            st["out"] += 1
            if dist > st["worst"]:
                st["worst"], st["where"] = dist, line_no

    # ---- the replay
    def run(self, lines):
        a, rig, cfg = self.a, self.rig, self.cfg
        lims = rig.m.lims
        pos = [None, None, None]
        b, c, f = 0.0, 0.0, None
        k, done, own_z, started, first_z, kind = -1, 0, None, False, None, ""
        seconds, max_vz, b_rng, c_rng, e_total = 0.0, 0.0, [0.0, 0.0], [0.0, 0.0], 0.0
        for ln_no, ln in enumerate(lines, 1):
            if ln.startswith("; ---- chunk "):
                k = int(ln.split()[3])
                done, own_z, started = k, None, False
                continue
            if ln.startswith("; end"):
                done, own_z, k = len(self.chunks), None, -1
                continue
            if ln.startswith(";") and ": TYPE:" in ln:
                kind = ln.split(": TYPE:", 1)[1].strip()        # map keeps Forca's ;TYPE: markers
                continue
            code = ln.split(";", 1)[0].strip()
            if not code:
                continue
            word = code.split()[0]
            if word == "G28":
                pos = [None, None, None]
                continue
            if word not in ("G0", "G1"):
                continue
            vals = {kk: float(v) for kk, v in re.findall(r"([XYZBCEF])(-?\d*\.?\d+)", code)}
            new = list(pos)
            for i, ax in enumerate("XYZ"):
                if ax in vals:
                    new[i] = vals[ax]
            nb = vals["B"] - cfg["b_trim"] if "B" in vals else b
            nc = vals.get("C", c)
            f = vals.get("F", f)
            e = vals.get("E")
            if None in pos or None in new:
                pos, b, c = new, nb, nc
                continue
            d = math.dist(pos, new)
            dz = abs(new[2] - pos[2])
            if f:
                if d > 1e-9:
                    vz = f / 60.0 * dz / d
                    max_vz = max(max_vz, vz)
                    seconds += max(d / (f / 60.0), dz / a.max_z_speed if a.max_z_speed > 0 else 0.0)
                elif abs(nb - b) > 1e-9 or abs(nc - c) > 1e-9:
                    seconds += max(abs(nb - b), abs(nc - c)) / (f / 60.0)
            # machine limits at the end of the move
            for i, ax in enumerate("XYZ"):
                lo_, hi_ = lims[ax]
                if not lo_ - 1e-6 <= new[i] <= hi_ + 1e-6:
                    self.limit_bad.append(f"line {ln_no}: {ax}{new[i]:.3f} outside {lo_}..{hi_}")
            if abs(nb) > rig.b_limit + 1e-6:
                self.limit_bad.append(f"line {ln_no}: B{nb:.3f} past the B range {rig.b_limit}")
            if abs(nc) > a.c_limit + 1e-6:
                self.limit_bad.append(f"line {ln_no}: C{nc:.3f} past +-{a.c_limit} (cable wind-up)")
            b_rng = [min(b_rng[0], nb), max(b_rng[1], nb)]
            c_rng = [min(c_rng[0], nc), max(c_rng[1], nc)]
            extruding = e is not None and e > 0 and d > 1e-9
            if extruding and k >= 0:
                tip_t = rig.forward(*new, nb, nc)
                if not started:
                    started = True
                    first_z = self.chunks[k].from_table(tip_t, cfg["sign"])[2]
                own_z = self.chunks[k].from_table(tip_t, cfg["sign"])[2]
                self.tip_check(k, tip_t, first_z, ln_no, kind)
                e_total += e
            # head poses along the move: every pose_step mm of tip travel and every degree of B / C
            t0 = rig.tip_from_carriage(*pos, b)
            t1 = rig.tip_from_carriage(*new, nb)
            n = max(1, math.ceil(math.dist(t0, t1) / a.pose_step), math.ceil(abs(nb - b)), math.ceil(abs(nc - c)))
            for i in range(1, n + 1):
                s = i / n
                hits = self.pose_hits(pos[0] + (new[0] - pos[0]) * s, pos[1] + (new[1] - pos[1]) * s,
                                      pos[2] + (new[2] - pos[2]) * s, b + (nb - b) * s, c + (nc - c) * s,
                                      k, own_z if started else None, done)
                self.record(hits, ln_no)
            pos, b, c = new, nb, nc
        self.seconds, self.max_vz, self.b_rng, self.c_rng, self.e_total = seconds, max_vz, b_rng, c_rng, e_total

    def report(self):
        out, ok = [], True
        cfg = self.cfg
        out.append(f"rig from the file: arm {cfg['arm']} / arm_z {cfg['arm_z']}, table centre X{cfg['xc']:g} Y{cfg['yc']:g} "
                   f"top {cfg['top']:g}" + (" (bare bed)" if cfg["bed"] else f" radius {cfg['radius']:g}")
                   + f"; head {os.path.basename(self.a.head)} grown by {self.a.margin:g} mm")
        out.append(f"B {self.b_rng[0]:+.1f}..{self.b_rng[1]:+.1f}, C {self.c_rng[0]:+.1f}..{self.c_rng[1]:+.1f}; "
                   f"fastest Z in the file {self.max_vz:.2f} mm/s (cap {self.a.max_z_speed:g}); "
                   f"time ~{self.seconds / 3600:.2f} h with the Z cap, no acceleration")
        if self.max_vz > self.a.max_z_speed + 0.01:
            out.append(f"  note: some moves ask for Z faster than {self.a.max_z_speed:g} mm/s; Klipper slows them "
                       "(the gen4axis start block does this on purpose)")
        for ch in self.chunks:
            st = self.tips[ch.name]
            line = (f"chunk {ch.name}: {st['n']} extrusions, {st['out']} more than {self.a.tip_tol:g} mm outside "
                    f"the chunk mesh")
            if st["out"]:
                ok = False
                lv = [0.25, 0.5, 1.0, 2.0, 4.0]
                w_ = st["worst"]
                worst = "> 4" if w_ > 4 else f"{lv[lv.index(w_) - 1] if lv.index(w_) else 0:g}..{w_:g}"
                line += f" (worst {worst} mm, line {st['where']})"
            if st["brim"]:
                line += f"; {st['brim']} brim / skirt points outside it (expected)"
            out.append(line)
        if self.limit_bad:
            ok = False
            out.append(f"MACHINE LIMITS: {len(self.limit_bad)} problems, first: {self.limit_bad[0]}")
        if self.events:
            ok = False
            out.append(f"COLLISIONS ({self.n_pose} head poses checked):")
            for (part, what), evs in sorted(self.events.items(), key=lambda kv: kv[1][0][0]):
                for first, last, n, _ in evs[:5]:
                    out.append(f"  {part} <-> {what}: lines {first}..{last} ({n} poses)")
                if len(evs) > 5:
                    out.append(f"  {part} <-> {what}: {len(evs) - 5} more stretches")
        else:
            out.append(f"no collisions ({self.n_pose} head poses checked against the bed, "
                       + ("the table, " if not cfg["bed"] else "") + "finished chunks and, for the parts that do "
                       "not tilt, the chunk being printed)")
        out.append("A clear result is only as good as head_model.json (rough, not measured): air-run before printing.")
        return ok, out


def air_lines(lines):
    """The same file for an air run: nozzle never heated, no E (Klipper refuses cold extrusion and
    would stop the print), E-only lines (retracts, purge) dropped. Every X/Y/Z/B/C/F is kept as is."""
    out = ["; AIR RUN (chunk4axis air): nozzle stays cold, nothing extrudes. Motion identical to the source.",
           "; Watch the head, cables and B/C turns; keep a hand on the e-stop."]
    for ln in lines:
        code, sep, cmt = ln.partition(";")
        words = code.split()
        if not words:
            out.append(ln)
            continue
        if words[0] in ("M104", "M109"):
            out.append("M104 S0 ; air run: was " + code.strip())
            continue
        if words[0] in ("G0", "G1") and any(w_[0] == "E" for w_ in words[1:]):
            kept = [w_ for w_ in words[1:] if w_[0] != "E"]
            if not any(w_[0] in "XYZBC" for w_ in kept):
                fw = [w_ for w_ in kept if w_[0] == "F"]   # retract / unretract / purge: nothing moves,
                if fw:                                     # but its F stays modal for the next moves
                    out.append(f"{words[0]} {fw[-1]}")
                continue
            out.append(" ".join([words[0]] + kept) + ((" ;" + cmt) if sep else ""))
            continue
        out.append(ln)
    return out


def cmd_air(a):
    with open(a.gcode, encoding="utf-8", errors="replace") as fh:
        lines = fh.read().splitlines()
    if not any(ln.startswith("; chunk4axis-rig ") for ln in lines[:40]):
        raise ValueError("not a chunk4axis map file")
    out = a.output or os.path.splitext(a.gcode)[0] + "_AIR.gcode"
    res = air_lines(lines)
    with open(out, "w", encoding="utf-8", newline="\n") as fh:
        fh.write("\n".join(res) + "\n")
    print(f"wrote {out}: E removed, nozzle never heated, motion and feed rates as in the source")
    return 0


def cmd_check(a):
    with open(a.cut, encoding="utf-8") as fh:
        cut = json.load(fh)
    with open(a.gcode, encoding="utf-8", errors="replace") as fh:
        lines = fh.read().splitlines()
    chk = Checker(a, cut, os.path.dirname(os.path.abspath(a.cut)), lines)
    chk.run(lines)
    ok, rep = chk.report()
    print(("CHECK PASSED" if ok else "CHECK FAILED") + f": {os.path.basename(a.gcode)}")
    for r in rep:
        print("  " + r)
    return 0 if ok else 1


# ----------------------------------------------------------------- test G-code helpers
def fake_forca(sx, sy, h, layer=0.3, plate=(150.0, 150.0), brim=0.0, temp=215, xmax=None):
    """A small Forca-style file: rectangle loops sx x sy centred on the plate, every layer up to h,
    with retracts, a wipe (E- while moving), layer markers and a fan change. xmax(z), if given, cuts
    the loops' +X side back (for a bevelled top). For tests only."""
    cx, cy = plate
    out = ["; fake Forca file for chunk4axis selftest", "M83", f"START_PRINT BED_TEMP=60 EXTRUDER_TEMP={temp}",
           "SET_PRESSURE_ADVANCE ADVANCE=0.04; Override pressure advance value", "G90", "G1 Z5 F600", "G1 X10 Y10 F9000"]
    n = int(math.floor(h / layer + 1e-9))
    for i in range(1, n + 1):
        z = round(i * layer, 6)
        w2 = sx / 2 + (brim if i == 1 else 0.0)
        h2 = sy / 2 + (brim if i == 1 else 0.0)
        out += [";LAYER_CHANGE", f";Z:{z}"]
        if i == 1:
            out.append("G1 E-0.8 F2100")          # like Forca: a plate opens retracted, then unretracts
        out += [f"G1 Z{z} F600", f"G1 X{cx - w2:.3f} Y{cy - h2:.3f} F9000", "G1 E0.8 F2100", ";TYPE:Outer wall"]
        if i == 2:
            out += ["M106 S255", "M140 S55"]          # like Forca: the other-layers bed temp on layer 2
        xr = cx + w2 if xmax is None else min(cx + w2, xmax(z))
        corners = [(xr, cy - h2), (xr, cy + h2), (cx - w2, cy + h2), (cx - w2, cy - h2)]
        prev = (cx - w2, cy - h2)
        for x, y in corners:
            e = math.dist(prev, (x, y)) * 0.05
            out.append(f"G1 X{x:.3f} Y{y:.3f} E{e:.5f} F1800")
            prev = (x, y)
        out += [f"G1 X{cx - w2 + 2:.3f} Y{cy - h2:.3f} E-0.2 F3000", "G1 E-0.6 F2100"]
    out += ["PRINT_END", "; EXECUTABLE_BLOCK_END"]
    return "\n".join(out) + "\n"


def replay(lines, b_trim=0.0):
    """G1 lines of a machine file -> events (prev_xyz, xyz, b, c, e, f, comment_before)."""
    pos, b, c, f = [None, None, None], 0.0, 0.0, None
    ev, last_comment = [], ""
    for ln in lines:
        if ln.startswith(";"):
            last_comment = ln
            continue
        code = ln.split(";", 1)[0].strip()
        if not code.startswith("G1"):
            continue
        vals = {k: float(v) for k, v in re.findall(r"([XYZBCEF])(-?\d*\.?\d+)", code)}
        new = list(pos)
        for i, k in enumerate("XYZ"):
            if k in vals:
                new[i] = vals[k]
        nb = vals["B"] - b_trim if "B" in vals else b
        nc = vals.get("C", c)
        f = vals.get("F", f)
        ev.append((tuple(pos), tuple(new), b, nb, c, nc, vals.get("E"), f, last_comment))
        pos, b, c = new, nb, nc
    return ev


# -------------------------------------------------------------------------- selftest
def selftest():
    fails = []

    def check(cond, msg):
        if not cond:
            fails.append(msg)

    for sign in (1.0, -1.0):
        rig = Rig(Machine(46.0, 90.0), Table(sign=sign), 90.0)

        # 1. B/C solver on the 26 axis / diagonal directions: nozzle axis after C lands on d.
        for dx in (-1, 0, 1):
            for dy in (-1, 0, 1):
                for dz in (-1, 0, 1):
                    if (dx, dy, dz) == (0, 0, 0):
                        continue
                    d = unit((dx, dy, dz))
                    sols = solve_bc(d, 180.0, 0.0, sign)
                    check(bool(sols), f"no solution for {d}")
                    for b, c in sols:
                        n_table = rig.t.to_table(add(nozzle_axis(b), (rig.t.xc, rig.t.yc, rig.t.top)), c)
                        err = norm(sub(n_table, d))
                        check(err < 1e-9, f"sign {sign} d {d}: B {b:.3f} C {c:.3f} axis error {err:.2e}")
                    if dz >= 0 and (dx, dy) != (0, 0):
                        check(sols[0][0] <= EPS, f"d {d}: first solution should have B <= 0, got {sols[0]}")
                    lim = solve_bc(d, 90.0, 0.0, sign)
                    check(all(abs(b) <= 90 + EPS for b, _ in lim), f"d {d}: b_limit not applied")

        # 2. Rigid round trip chunk -> table -> machine -> table -> chunk, and chunk Y == machine Y.
        for normal in ((0, 0, 1), (1, 0, 1), (-1, 0, 1), (0, 1, 1), (1, -2, 0.5), (0.3, 0.4, -0.2)):
            sols = solve_bc(normal, 180.0, 10.0, sign)
            b, c = sols[0]
            ch = Chunk("t", normal, (5.0, -3.0, 30.0), (150, 150), b, c)
            # chunk +Z must be the chunk direction in the table frame
            up = sub(ch.to_table((150, 150, 1.0), sign), ch.to_table((150, 150, 0.0), sign))
            check(norm(sub(up, unit(normal))) < 1e-9, f"{normal}: chunk +Z is not the direction")
            # the plate point must sit on the cut plane point
            check(norm(sub(ch.to_table((150, 150, 0.0), sign), ch.o)) < 1e-9, f"{normal}: plate != plane point")
            for q in ((150, 150, 0), (163.2, 141.7, 4.5), (120.0, 171.0, 22.2)):
                m = ch.tip(q, rig.t)
                back = ch.from_table(rig.t.to_table(m, c), sign)
                check(norm(sub(back, q)) < 1e-9, f"{normal}: round trip error {norm(sub(back, q)):.2e}")
                # carriage <-> tip (only where the carriage is inside the machine limits)
                try:
                    x, y, z = rig.carriage(m, b)
                except ValueError:
                    continue
                p = rig.forward(x, y, z, b, c)
                check(norm(sub(p, ch.to_table(q, sign))) < 1e-9, f"{normal}: forward replay error")
            # a move along chunk Y moves only machine Y
            a, bq = ch.tip((150, 150, 2), rig.t), ch.tip((150, 170, 2), rig.t)
            dm = sub(bq, a)
            check(abs(dm[0]) < 1e-9 and abs(dm[2]) < 1e-9 and abs(dm[1] - 20) < 1e-9,
                  f"{normal}: chunk Y line moved machine X/Z {dm}")
            # rigid: the carriage offset from the tip is the same for every chunk point
            offs = []
            for q in ((150, 150, 0), (170, 140, 9)):
                m = ch.tip(q, rig.t)
                try:
                    offs.append(sub(rig.carriage(m, b), m))
                except ValueError:
                    pass
            if len(offs) == 2:
                check(norm(sub(offs[0], offs[1])) < 1e-9, f"{normal}: carriage offset not constant")

        # 3. One-layer chunk at B -45 lands square on its plane (a first layer at chunk z = h sits
        #    exactly h above the cut plane, along the direction, everywhere on the layer).
        ch_n = (1.0, 0.0, 1.0)
        b, c = solve_bc(ch_n, 90.0, 0.0, sign)[0]
        check(abs(b + 45.0) < 1e-9, f"(1,0,1) should be B -45, got {b}")
        ch = Chunk("l", ch_n, (0.0, 0.0, 30.0), (150, 150), b, c)
        for q in ((140, 140, 0.3), (160, 140, 0.3), (160, 160, 0.3), (140, 160, 0.3)):
            p = ch.to_table(q, sign)
            hgt = dot(sub(p, ch.o), ch.d)
            check(abs(hgt - 0.3) < 1e-9, f"layer point {q} is {hgt:.6f} above the plane, want 0.3")
        # and the chunk grows toward +X in the table frame at C = 0 (plan stage 1, B -45 -> +X)
        if sign == 1.0:
            top = ch.to_table((150, 150, 10.0), sign)
            check(top[0] > ch.o[0] + 7.0, f"B -45 chunk should grow toward +X, top at {top}")

        # 4. Transition: B and C change only at or above z_safe.
        b0, c0 = 0.0, 0.0
        b1, c1 = solve_bc((0.0, 1.0, 1.0), 90.0, c0, sign)[0]
        z_safe = 120.0
        poses = transition(rig, (150.0, 120.0, 93.45), b0, c0, (150.0, 130.0, 100.0), b1, c1, z_safe)
        for (pa, pb) in zip(poses, poses[1:]):
            if abs(pa[3] - pb[3]) > EPS or abs(pa[4] - pb[4]) > EPS:
                check(pa[2] >= z_safe - EPS and pb[2] >= z_safe - EPS,
                      f"B/C moved below z_safe: {pa} -> {pb}")
        last = poses[-1]
        tipm = rig.tip_from_carriage(last[0], last[1], last[2], last[3])
        check(norm(sub(tipm, (150.0, 130.0, 100.0))) < 1e-9, "transition does not end at the target tip")

    # 5. cut: the elbow at three angles.
    rig = Rig(Machine(46.0, 90.0), Table(), 90.0)
    for ang in (30.0, 45.0, 60.0):
        tris, spec = elbow_model(ang)
        chunks = chunks_from_spec(spec, rig)
        res, total = cut_model(tris, chunks, 1.0, (150.0, 150.0))
        base, arm = res
        want_arm = 20.0 * 20.0 * 25.0
        check(abs(arm["volume"] - want_arm) < 1e-6, f"elbow {ang}: arm volume {arm['volume']:.4f}, want {want_arm}")
        check(abs(arm["size"][2] - 25.0) < 1e-6, f"elbow {ang}: arm height in its frame {arm['size'][2]:.4f}")
        check(abs(arm["size"][0] - 20.0) < 1e-6 and abs(arm["size"][1] - 20.0) < 1e-6,
              f"elbow {ang}: arm section {arm['size'][:2]}")
        check(abs(base["zmin"]) < 1e-9 and abs(arm["zmin"]) < 1e-9, f"elbow {ang}: chunk not on z = 0")
        cap_area = sum(0.5 * norm(cm.tri_normal(t)) for t in arm["tris_frame"]
                       if all(abs(p[2]) < 1e-6 for p in t))
        check(abs(cap_area - 400.0) < 1e-6, f"elbow {ang}: arm cut face {cap_area:.4f} mm2, want 400")
        # the arm STL, put back through the frame, must land on the original model
        ch = chunks[1]
        moved = Chunk(ch.name, ch.d, ch.o, arm["plane_at"], ch.b, ch.c)
        worst = max(norm(sub(moved.to_table(q, 1.0), p))
                    for tq, tp in zip(arm["tris_frame"], arm["tris_table"]) for q, p in zip(tq, tp))
        check(worst < 1e-9, f"elbow {ang}: frame -> table round trip off by {worst:.2e}")
        check(cm.check_closed(base["tris_frame"]) == 0 and cm.check_closed(arm["tris_frame"]) == 0,
              f"elbow {ang}: frame meshes not closed")

    # 6. cut face with a hole: a tube cut by a tilted plane.
    tube = cm.tube_z(10.0, 6.0, 0.0, 40.0, n=32)
    spec = {"chunks": [{"name": "base", "normal": [0, 0, 1], "point": [0, 0, 0]},
                       {"name": "top", "normal": [0.4, 0.2, 1.0], "point": [0, 0, 20], "parent": "base"}]}
    res, total = cut_model(tube, chunks_from_spec(spec, rig), 1.0, (150.0, 150.0))
    check(abs(sum(r["volume"] for r in res) - total) < 1e-6, "tube: volumes do not add up")
    top_cap = [t for t in res[1]["tris_frame"] if all(abs(p[2]) < 1e-6 for p in t)]
    ring_area = sum(0.5 * norm(cm.tri_normal(t)) for t in top_cap)
    n_ = unit((0.4, 0.2, 1.0))
    want = 32 / 2 * math.sin(2 * math.pi / 32) * (100 - 36) / n_[2]     # polygon annulus / cos(tilt)
    check(abs(ring_area - want) < 1e-6, f"tube: cut ring {ring_area:.4f} mm2, want {want:.4f}")

    # 7. faces lying in the plane: a T cut exactly at the underside of its bar.
    t_shape = cm.prism_xz([(-5, 0), (5, 0), (5, 20), (15, 20), (15, 25), (-15, 25), (-15, 20), (-5, 20)], -5, 5)
    spec = {"chunks": [{"name": "stem", "normal": [0, 0, 1], "point": [0, 0, 0]},
                       {"name": "bar", "normal": [0, 0, 1], "point": [0, 0, 20], "parent": "stem"}]}
    res, _ = cut_model(t_shape, chunks_from_spec(spec, rig), 1.0, (150.0, 150.0))
    check(abs(res[0]["volume"] - 2000.0) < 1e-6 and abs(res[1]["volume"] - 1500.0) < 1e-6,
          f"T: volumes {res[0]['volume']:.4f} / {res[1]['volume']:.4f}, want 2000 / 1500")

    # 8. a piece cut loose must be refused: elbow plus a small block out at +X.
    tris, spec = elbow_model(45.0)
    block = cm.prism_xz([(40, 0), (45, 0), (45, 5), (40, 5)], -2, 2)
    try:
        cut_model(tris + block, chunks_from_spec(spec, rig), 1.0, (150.0, 150.0))
        check(False, "floating piece was not refused")
    except ValueError as exc:
        check("floats" in str(exc), f"floating piece refused for the wrong reason: {exc}")

    # 9. map: the elbow (cut for real), synthetic Forca files, replayed by forward kinematics.
    with tempfile.TemporaryDirectory() as tmp:
        def files(specs):
            paths = []
            for i, (sx, sy, h, brim) in enumerate(specs):
                p = os.path.join(tmp, f"g{i}_{sx}_{h}_{brim}.gcode")
                with open(p, "w", encoding="utf-8") as fh:
                    fh.write(fake_forca(sx, sy, h, brim=brim))
                paths.append(p)
            return paths

        def run_map(cut, paths, extra):
            a = build_parser().parse_args(["map", "unused.json"] + paths + extra)
            r = make_rig(a)
            lines, summary, mw = map_chunks(a, r, cut, paths)
            return a, r, lines, mw

        tris, spec = elbow_model(45.0)
        rig45 = Rig(Machine(46.0, 90.0), Table(150.0, 150.0, 0.0, 1.0), 90.0)
        chunks = chunks_from_spec(spec, rig45)
        res, _ = cut_model(tris, chunks, 1.0, (150.0, 150.0))
        cut = {"plate": [150, 150], "c_sign": 1.0, "chunks": [
            {"name": ch.name, "normal": list(ch.d), "point": list(ch.o), "B": ch.b, "C": ch.c,
             "plane_at": list(r["plane_at"]), "size": list(r["size"])} for ch, r in zip(chunks, res)]}
        g_base, g_arm = files([(20.0, 20.0, 40.0, 3.0), (20.0, 20.0, 25.0, 0.0)])
        a, r, lines, mw = run_map(cut, [g_base, g_arm], ["--bed"])
        ev = replay(lines)
        chs = chunks_from_cut(cut)
        k_now, max_tip, retracted, started = -1, 0.0, 0.0, False
        worst_layer, worst_side, zfast, bc_low, wet_retract, over_push = 0.0, 0.0, 0.0, [], 0, 0.0
        for (p0, p1, b0, b1, c0, c1, e, f, cmt) in ev:
            if "---- chunk" in cmt:
                k_now = int(cmt.split("---- chunk")[1].split()[0])
                started = True
            moved = None not in p0 and None not in p1 and math.dist(p0, p1) > 1e-9
            if moved and f and started:       # the shared gen4axis start block is Klipper-capped as before
                dz = abs(p1[2] - p0[2])
                zfast = max(zfast, f / 60.0 * dz / math.dist(p0, p1))
            if abs(b1 - b0) > 1e-9 or abs(c1 - c0) > 1e-9:
                if p1[2] < max_tip + a.safe_clearance - 1e-3:
                    bc_low.append((p1[2], max_tip))
            if not started or e is None:
                continue
            if not moved or e < 0:
                retracted -= e
                if retracted < -1e-3:
                    over_push = max(over_push, -retracted)
                continue
            if retracted > 1e-9:
                wet_retract += 1
            tip_t = r.forward(*p1, b1, c1)
            ch = chs[k_now]
            q = ch.from_table(tip_t, 1.0)
            layer_err = abs(q[2] / 0.3 - round(q[2] / 0.3)) * 0.3
            worst_layer = max(worst_layer, layer_err)
            half = 10.0 + (3.0 if (k_now == 0 and round(q[2] / 0.3) == 1) else 0.0)
            worst_side = max(worst_side, abs(q[0] - 150.0) - half, abs(q[1] - 150.0) - half)
            max_tip = max(max_tip, r.tip_from_carriage(*p1, b1)[2])
        check(worst_layer < 2e-3, f"map: extruded tips off their layer by {worst_layer:.4f} mm")
        check(worst_side < 2e-3, f"map: extruded tips outside the chunk loops by {worst_side:.4f} mm")
        check(zfast <= a.max_z_speed + 0.01, f"map: a move runs Z at {zfast:.3f} mm/s (cap {a.max_z_speed:g})")
        check(not bc_low, f"map: B/C turned below the safe height: {bc_low[:3]}")
        check(wet_retract == 0, f"map: {wet_retract} extrusions while retracted")
        check(over_push == 0.0, f"map: unretracts push {over_push:.3f} mm more than was retracted (blob)")
        check(mw.capped > 0, "map: the B -45 chunk should have Z-capped moves")
        check(not any(re.search(r"\bC-?\d", ln) for ln in lines if not ln.startswith(";")),
              "map: C words written although no chunk turns the table")
        check(any(re.match(r"G1 B-45\.000", ln) for ln in lines), "map: no turn to B -45")
        beds = [ln.split(";")[0].strip() for ln in lines if re.match(r"M1(40|90) ", ln)]
        check("M190 S60" in beds and "M140 S55" in beds, f"map: Forca's bed temps not kept (60 first, 55 later): {beds[:4]}")
        check(sum(ln.startswith("SET_PRESSURE_ADVANCE ADVANCE=0.04") for ln in lines) == 1,
              "map: Forca's pressure advance not carried over once")
        # the first arm layer sits 0.3 above the cut plane, along the arm direction
        arm_first = [ev_ for ev_ in ev if "arm" in ev_[8] and ev_[6] and ev_[6] > 0]
        if arm_first:
            p = r.forward(*arm_first[0][1], arm_first[0][3], arm_first[0][5])
            check(abs(dot(sub(p, chs[1].o), chs[1].d) - 0.3) < 2e-3, "map: first arm layer not 0.3 above the plane")

        # refusals: swapped files, brim above the base, centre off, C on the bare bed
        for paths, extra, want in (([g_arm, g_base], ["--bed"], "tall"),
                                   (files([(20.0, 20.0, 40.0, 0.0), (20.0, 20.0, 25.0, 3.0)]), ["--bed"], "brim"),
                                   ):
            try:
                run_map(cut, paths, extra)
                check(False, f"map should refuse ({want})")
            except ValueError as exc:
                check(want in str(exc), f"map refused for the wrong reason (wanted {want}): {exc}")
        off = os.path.join(tmp, "off.gcode")
        with open(off, "w", encoding="utf-8") as fh:
            fh.write(fake_forca(20.0, 20.0, 25.0, plate=(155.0, 150.0)))
        try:
            run_map(cut, [g_base, off], ["--bed"])
            check(False, "map should refuse an off-centre chunk")
        except ValueError as exc:
            check("centred" in str(exc), f"off-centre refused for the wrong reason: {exc}")

        # a chunk toward +Y turns the table: C words, B/C high, and refused on the bare bed
        sols = solve_bc((0.0, 1.0, 1.0), 90.0, 0.0, 1.0)
        cut_y = {"plate": [150, 150], "c_sign": 1.0, "chunks": [
            {"name": "base", "normal": [0, 0, 1], "point": [0, 0, 0], "B": 0.0, "C": 0.0,
             "plane_at": [150.0, 150.0], "size": [20.0, 20.0, 30.0]},
            {"name": "side", "normal": list(unit((0, 1, 1))), "point": [0, 0, 30], "B": sols[0][0], "C": sols[0][1],
             "plane_at": [150.0, 150.0], "size": [20.0, 20.0, 20.0]}]}
        gy = files([(20.0, 20.0, 30.0, 0.0), (20.0, 20.0, 20.0, 0.0)])
        a, r, lines, mw = run_map(cut_y, gy, ["--c-centre", "150", "120"])
        check(any(re.search(r"\bC-?\d", ln) for ln in lines if ln.startswith("G1")), "map: no C words for a +Y chunk")
        try:
            run_map(cut_y, gy, ["--bed"])
            check(False, "map should refuse C on the bare bed")
        except ValueError as exc:
            check("table" in str(exc), f"C on the bed refused for the wrong reason: {exc}")

    # 10. check: the elbow cut, sliced (fake, following the bevel), mapped, replayed. Clean on the bed and
    #     on the table; then controls that must fail: a part below the tip, a 2 mm mapping error, transitions
    #     through the table, a move past the machine limits.
    with tempfile.TemporaryDirectory() as tmp:
        tris, spec = elbow_model(45.0)
        rig_c = Rig(Machine(46.0, 90.0), Table(), 90.0)
        chs = chunks_from_spec(spec, rig_c)
        res, _ = cut_model(tris, chs, 1.0, (150.0, 150.0))
        cut = {"plate": [150, 150], "c_sign": 1.0, "chunks": []}
        for i, (ch, r) in enumerate(zip(chs, res)):
            write_stl(os.path.join(tmp, f"c{i}.stl"), r["tris_frame"])
            cut["chunks"].append({"name": ch.name, "stl": f"c{i}.stl", "normal": list(ch.d), "point": list(ch.o),
                                  "B": ch.b, "C": ch.c, "plane_at": list(r["plane_at"]), "size": list(r["size"])})
        cut_path = os.path.join(tmp, "e.cut.json")
        with open(cut_path, "w", encoding="utf-8") as fh:
            json.dump(cut, fh)
        px = 150.0 - cut["chunks"][0]["plane_at"][0]          # table x = frame x - plane_at x
        g0 = os.path.join(tmp, "base.gcode")
        g1 = os.path.join(tmp, "arm.gcode")
        with open(g0, "w", encoding="utf-8") as fh:
            fh.write(fake_forca(20.0, 20.0, 40.0, brim=3.0, xmax=lambda z: 150.0 + (30.0 - z)))
        with open(g1, "w", encoding="utf-8") as fh:
            fh.write(fake_forca(20.0, 20.0, 25.0))
        assert abs(px) < 1e-9

        def mapped(extra, name):
            a = build_parser().parse_args(["map", cut_path, g0, g1, "-o", os.path.join(tmp, name)] + extra)
            r = make_rig(a)
            lines, summary, _ = map_chunks(a, r, cut, [g0, g1])
            return ["; " + s for s in summary] + lines

        def checked(lines, extra=()):
            a = build_parser().parse_args(["check", "x.gcode", cut_path] + list(extra))
            ck = Checker(a, cut, tmp, lines)
            ck.run(lines)
            return ck

        for where, extra in (("bed", ["--bed"]), ("table", [])):
            ck = checked(mapped(extra, where + ".gcode"))
            ok, rep = ck.report()
            check(ok, f"check, elbow on the {where}: not clean: " + " | ".join(rep[2:]))
            check(ck.tips["arm"]["n"] > 100 and ck.tips["base"]["n"] > 100, "check: too few extrusions replayed")
            check(ck.tips["base"]["brim"] > 0, "check: the base's brim was not recognised")
        bed_lines = mapped(["--bed"], "bed.gcode")
        drop = os.path.join(tmp, "head_drop.json")
        with open(os.path.join(HERE, "head_model.json"), encoding="utf-8") as fh:
            hm = json.load(fh)
        for p in hm["parts"]:
            if p["name"] == "duct nose":
                p["min"][2] = -50.0
        with open(drop, "w", encoding="utf-8") as fh:
            json.dump(hm, fh)
        ck = checked(bed_lines, ["--head", drop])
        whats = {w for (_, w) in ck.events}
        check("bed" in whats and "chunk base" in whats, f"check: a part 4 mm below the tip was not caught: {whats}")
        shifted = json.loads(json.dumps(cut))
        shifted["chunks"][1]["plane_at"][0] += 2.0
        a = build_parser().parse_args(["check", "x.gcode", cut_path])
        ck = Checker(a, shifted, tmp, bed_lines)
        ck.run(bed_lines)
        check(ck.tips["arm"]["out"] > 50, f"check: a 2 mm mapping error was not caught ({ck.tips['arm']['out']})")
        ck = checked(mapped(["--safe-clearance", "-70"], "low.gcode"))
        check(any(w == "table" for (_, w) in ck.events), "check: transitions through the table were not caught")
        bad = [re.sub(r"^G1 X[-\d.]+ Y", "G1 X305.000 Y", ln) if ln.startswith("G1 X1") else ln for ln in bed_lines]
        ck = checked(bad)
        check(bool(ck.limit_bad), "check: a move past X300 was not caught")

    # 11. air: same motion and feeds, no E, nothing heated
    src = ["; chunk4axis-rig {}", "M104 S215", "M109 S215", "G1 X1 Y1 F3000", "G1 E-2 F2100", "G1 X5 Y1",
           "G1 X9 Y1 E0.4", "G1 E2", "G1 B-10 F1200", "G1 Z3 ; lift"]
    out = air_lines(src)
    def feed_seq(ls):
        f_, seq = None, []
        for ln in ls:
            c_ = ln.split(";")[0].split()
            if not c_ or c_[0] != "G1":
                continue
            f_ = next((w_ for w_ in c_[1:] if w_[0] == "F"), f_)
            mv = [w_ for w_ in c_[1:] if w_[0] in "XYZBC"]
            if mv:
                seq.append((" ".join(mv), f_))
        return seq
    check(feed_seq(src) == feed_seq(out), f"air: motion or feeds changed: {feed_seq(out)}")
    check(not any(re.search(r"\bE-?\d", ln.split(";")[0]) for ln in out), "air: an E word is left")
    check(not any(re.match(r"M10[49] S[1-9]", ln) for ln in out), "air: the nozzle is still heated")

    if fails:
        for f in fails[:40]:
            print("FAIL " + f)
        print(f"selftest: {len(fails)} failure(s)")
        return 1
    print("selftest: all checks passed (B/C solver, rigid round trip, chunk Y = machine Y, "
          "first layer square on the plane, transitions, cut: elbow 30/45/60, tube hole, T in-plane faces, "
          "floating piece refused; map: tips on their layers, Z cap, B/C only up high, retracts, refusals, C; "
          "check: clean elbow on bed + table, part below tip, 2 mm offset, table hit, limits caught; air)")
    return 0


def cmd_cut(a, rig):
    tris = read_stl(a.stl)
    with open(a.chunks, encoding="utf-8") as fh:
        spec = json.load(fh)
    chunks = chunks_from_spec(spec, rig)
    plate = spec.get("plate", [150.0, 150.0])
    res, total = cut_model(tris, chunks, rig.t.sign, plate)
    stem = os.path.splitext(a.stl)[0]
    out = {"source_stl": os.path.basename(a.stl), "chunk_file": os.path.basename(a.chunks),
           "plate": plate, "c_sign": rig.t.sign, "b_limit": rig.b_limit,
           "model_volume_mm3": round(total, 4), "chunks": []}
    for k, (ch, r) in enumerate(zip(chunks, res)):
        path = f"{stem}.chunk{k}_{ch.name}.stl"
        write_stl(path, r["tris_frame"], name=f"chunk4axis {ch.name}")
        out["chunks"].append({"name": ch.name, "parent": ch.parent, "stl": os.path.basename(path),
                              "normal": list(ch.d), "point": list(ch.o), "B": round(ch.b, 6), "C": round(ch.c, 6),
                              "plane_at": [round(v, 6) for v in r["plane_at"]],
                              "volume_mm3": round(r["volume"], 4), "size": [round(v, 3) for v in r["size"]]})
        print(f"{ch.name:10s} B {ch.b:+8.3f}  C {ch.c:+8.3f}  {r['size'][0]:6.1f} x {r['size'][1]:6.1f} x "
              f"{r['size'][2]:6.1f} mm  {r['volume'] / 1000:8.3f} cm3  -> {os.path.basename(path)}")
    jpath = f"{stem}.cut.json"
    with open(jpath, "w", encoding="utf-8", newline="\n") as fh:
        json.dump(out, fh, indent=1)
        fh.write("\n")
    print(f"wrote {jpath}. Checks passed: closed chunks, volumes add up ({total / 1000:.3f} cm3), "
          "every piece on its cut face.")
    print("Forca: each chunk STL on its own plate, imported as is (no move / rotate). Settings: plan stage 1.")
    return 0


# ------------------------------------------------------------------------------ CLI
def build_parser():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub_ = ap.add_subparsers(dest="cmd", required=True)
    sub_.add_parser("selftest")
    e = sub_.add_parser("elbow", help="write the stage 1 elbow test part and its chunk file")
    e.add_argument("--angle", type=float, default=45.0, help="arm lean toward +X, deg (B = -angle)")
    e.add_argument("--height", type=float, default=30.0, help="column height at its axis, mm")
    e.add_argument("--side", type=float, default=20.0)
    e.add_argument("--length", type=float, default=25.0, help="arm length, mm")
    e.add_argument("--name", default="elbow", help="file stem under models/")
    s = sub_.add_parser("solve", help="print B/C and frames for a chunk file")
    s.add_argument("chunks")
    c = sub_.add_parser("cut", help="cut an STL into chunk STLs (each in its own frame)")
    c.add_argument("stl")
    c.add_argument("chunks")
    m = sub_.add_parser("map", help="Forca G-code per chunk -> one machine file")
    m.add_argument("cut", help="the <name>.cut.json written by cut")
    m.add_argument("gcode", nargs="+", help="Forca G-code, one per chunk, in chunk order")
    m.add_argument("-o", "--out", help="output path (default <name>_chunks.gcode)")
    m.add_argument("--bed", action="store_true",
                   help="print on the bare bed: no table, top Z 0, centre 150 150 unless --c-centre; C must stay 0")
    m.add_argument("--table-radius", type=float, default=63.0,
                   help="table top radius, mm: the prime line goes outside it (126 mm prototype = 63)")
    m.add_argument("--max-z-speed", type=float, default=15.0,
                   help="Klipper max_z_velocity, mm/s: moves are slowed to it (default 15: the Z test passed "
                        "20 on 2026-12-12; must match printer.cfg)")
    m.add_argument("--safe-clearance", type=float, default=25.0,
                   help="carriage Z above the highest printed tip while B/C turn between chunks, mm")
    m.add_argument("--back-off", type=float, default=3.0, help="move away along the nozzle before lifting, mm")
    m.add_argument("--plate-tol", type=float, default=1.0, help="G-code centre vs plate centre, mm")
    m.add_argument("--height-tol", type=float, default=1.0, help="G-code height vs chunk height, mm")
    m.add_argument("--nozzle-temp", type=int, default=None, help="default: from chunk 0's G-code")
    m.add_argument("--bed-temp", type=int, default=None,
                   help="default: Forca's bed temperatures. Give one (0 once the bed heater is retired) to force them all")
    m.add_argument("--fan", type=float, default=0, help="fan during the prime line, percent (the body has Forca's)")
    m.add_argument("--purge", type=float, default=10.0)
    m.add_argument("--retract", type=float, default=4.0, help="retract for transitions, mm (Bowden)")
    m.add_argument("--retract-speed", type=float, default=35.0)
    m.add_argument("--travel-speed", type=float, default=80.0, help="transition moves, mm/s")
    m.add_argument("--bc-speed", type=float, default=1200.0, help="F for B/C turns (gen4axis uses F1200)")
    m.add_argument("--b-trim", type=float, default=0.0, help="tilt-zero trim, deg (as gen4axis)")
    m.add_argument("--tip-view", action="store_true", help="also write <out>_tipview.gcode for Forca's viewer")
    ar = sub_.add_parser("air", help="copy of a mapped file for an air run: nozzle cold, no extrusion")
    ar.add_argument("gcode")
    ar.add_argument("-o", "--output", default=None, help="default: <file>_AIR.gcode")
    k = sub_.add_parser("check", help="replay a mapped file: tips vs chunk meshes, limits, head collisions")
    k.add_argument("gcode", help="a file written by map")
    k.add_argument("cut", help="the cut.json it was mapped from (its chunk STLs are read next to it)")
    k.add_argument("--head", default=os.path.join(HERE, "head_model.json"))
    k.add_argument("--margin", type=float, default=1.0, help="grow every head part by this much, mm")
    k.add_argument("--pose-step", type=float, default=2.0, help="head pose every this much tip travel, mm")
    k.add_argument("--tip-tol", type=float, default=0.5, help="extruded tip allowed outside its chunk mesh, mm")
    k.add_argument("--solid-step", type=float, default=0.5, help="column grid of the chunk solids, mm")
    k.add_argument("--max-z-speed", type=float, default=None, help="default: the value map used")
    k.add_argument("--c-limit", type=float, default=360.0, help="largest |C| from home, deg (table cable)")
    for p in (s, c, m):
        p.add_argument("--arm", type=float, default=46.0)
        p.add_argument("--arm-z", type=float, default=None)
        p.add_argument("--b-limit", type=float, default=90.0, help="B print range, deg (plan 4.3)")
        p.add_argument("--c-centre", type=float, nargs=2, default=None, metavar=("X", "Y"),
                       help="C axis position (default 150 120; with --bed 150 150)")
        p.add_argument("--table-top", type=float, default=63.45)
        p.add_argument("--c-sign", type=float, default=1.0, choices=[1.0, -1.0])
    return ap


def make_rig(a):
    """Resolve --bed / defaults on the parsed args and build the rig."""
    bed = getattr(a, "bed", False)
    if bed:
        a.table_top, a.table_radius = 0.0, 0.0
    if a.c_centre is None:
        a.c_centre = [150.0, 150.0] if bed else [150.0, 120.0]
    a.max_tilt = a.b_limit          # gen4axis / bend4axis name for it
    # gen4axis.Writer settings that only its start block uses (prime-line travel); map does its own moves
    a.hop = getattr(a, "hop", 2.0)
    a.max_db = getattr(a, "max_db", 1.0)
    return Rig(Machine(a.arm, a.b_limit, arm_z=a.arm_z),
               Table(a.c_centre[0], a.c_centre[1], a.table_top, a.c_sign), a.b_limit)


def main(argv=None):
    a = build_parser().parse_args(argv)
    if a.cmd == "selftest":
        return selftest()
    if a.cmd == "elbow":
        tris, spec = elbow_model(a.angle, a.height, a.side, a.length)
        base = os.path.join(HERE, "models", a.name)
        write_stl(base + ".stl", tris, name="chunk4axis elbow")
        with open(base + ".chunks.json", "w", encoding="utf-8", newline="\n") as fh:
            json.dump(spec, fh, indent=1)
            fh.write("\n")
        print(f"wrote {base}.stl ({cm.volume(tris) / 1000:.3f} cm3) and {base}.chunks.json")
        return 0

    if a.cmd == "air":
        return cmd_air(a)
    if a.cmd == "check":
        return cmd_check(a)
    rig = make_rig(a)
    if a.cmd == "cut":
        return cmd_cut(a, rig)
    if a.cmd == "map":
        return cmd_map(a, rig)
    for ch in load_chunks(a.chunks, rig):
        print(f"{ch.name:12s} d=({ch.d[0]:+.3f},{ch.d[1]:+.3f},{ch.d[2]:+.3f})  B {ch.b:+8.3f}  C {ch.c:+8.3f}"
              f"  parent {ch.parent or '-'}")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except ValueError as exc:
        sys.exit(f"error: {exc}")
