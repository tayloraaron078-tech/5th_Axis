#!/usr/bin/env python3
"""
gen4axis.py - G-code generator for the CR-10S Pro tilt head (X Y Z + tilt B).

Writes Klipper G-code for test parts directly; no slicer involved.
Pure Python 3, no extra packages.

    python gen4axis.py armtest                 -> armtest.gcode  (+ .svg preview)
    python gen4axis.py pads                    -> pads.gcode (flat pads at B -15/0/+15: height check)
    python gen4axis.py tile                    -> tile_tilt.gcode
    python gen4axis.py tile --no-tilt          -> tile_notilt.gcode (same shape, B held at 0)
    python gen4axis.py pipe                    -> pipe.gcode (S pipe with two 90 deg bends)
    python gen4axis.py tile --help             -> all settings

Coordinate model
  - B is the tilt in degrees about an axis parallel to Y. Positive B swings the
    nozzle tip toward +X (verified on the printer 2026-11-27 and 2026-11-28).
  - Everything is planned at the nozzle TIP. At B=0 the tip is ARM mm straight
    below the pivot. The carriage position that puts the tip at (xt, yt, zt) is
        X = xt - ARM * sin(B)
        Z = zt - ARM * (1 - cos(B))
    Z is homed / offset with B=0, so at B=0 carriage and tip coincide.
  - The nozzle is held along the surface normal: for a surface z = f(x),
    B = atan(df/dx).
  - Moves that change B are split so B changes at most --max-db degrees per
    G1. Each piece is straight for the carriage, so the tip strays from the
    planned path by about ARM * (dB in radians)^2 / 8 (0.002 mm at 1 degree).

Before running a generated file on the printer
  1. X, Y and Z homed, Z offset set at B=0. Klipper refuses moves on an unhomed axis.
  2. Tilt zeroed at vertical and registered as G-code axis B (HOME_TILT does both
     and marks _TILT_STATE homed). The file starts with _CHECK_TILT_READY, which
     stops it otherwise; that macro must be on the host printer.cfg.
  3. The file heats the bed and nozzle itself. It does not home, probe or mesh.
"""

import argparse
import math
import os
import sys

FIL_DIAMETER = 1.75
FIL_AREA = math.pi * (FIL_DIAMETER / 2.0) ** 2


# --------------------------------------------------------------------- machine
class Machine:
    """Tip <-> carriage conversion plus limit checks."""

    # y_lim follows printer.cfg [stepper_y], shifted by -50.4 on 2026-11-29.
    # 2026-12-10: optional separate lever for the Z correction (--arm-z; default = --arm).
    # A paper test suggested 41.7, but the pads test and an angle gauge then showed the real cause:
    # the head leaned ~0.55 deg toward +X at B0 (+15 printed high, -15 fine). With that fixed in
    # HOME_TILT trip, one lever (46.0) explains both the armtest and the pads, so the default is back to it.
    def __init__(self, arm, max_tilt, x_lim=(-4.0, 300.0), y_lim=(-60.4, 257.6),
                 z_lim=(-3.0, 400.0), arm_z=None):
        self.arm = arm
        self.arm_z = arm if arm_z is None else arm_z
        self.max_tilt = max_tilt
        self.lims = {"X": x_lim, "Y": y_lim, "Z": z_lim}

    def carriage(self, xt, yt, zt, b):
        if abs(b) > self.max_tilt + 1e-9:
            raise ValueError(f"tilt {b:.2f} deg is past --max-tilt {self.max_tilt}")
        r = math.radians(b)
        x = xt - self.arm * math.sin(r)
        z = zt - self.arm_z * (1.0 - math.cos(r))
        for name, v in (("X", x), ("Y", yt), ("Z", z)):
            lo, hi = self.lims[name]
            if not lo <= v <= hi:
                raise ValueError(f"{name}={v:.3f} is outside the machine limits {lo}..{hi}")
        return x, yt, z


def dist3(a, b):
    return math.sqrt((a[0] - b[0]) ** 2 + (a[1] - b[1]) ** 2 + (a[2] - b[2]) ** 2)


# ---------------------------------------------------------------------- writer
class Writer:
    """Emits G-code. Positions are tip-space tuples (x, y, z, b)."""

    def __init__(self, machine, args):
        self.m = machine
        self.flow = args.flow
        self.retract = args.retract
        self.retract_f = args.retract_speed * 60.0
        self.hop = args.hop
        self.travel_f = args.travel_speed * 60.0
        self.max_db = args.max_db
        self.out = []
        self.pos = None
        self.retracted = False
        self.max_z = 0.0            # highest tip z printed so far
        self.e_total = 0.0
        self.max_b = 0.0
        self.paths = []             # (kind, [tip points]) for the preview
        # 2026-12-10: tilt-zero trim. The model plans with B, the printer is sent B + b_trim, so a
        # trim of +t has the same effect as raising HOME_TILT trip by t (tests a trip change
        # without editing printer.cfg).
        self.b_trim = getattr(args, "b_trim", 0.0)

    # raw output
    def emit(self, line):
        self.out.append(line)

    def comment(self, text):
        self.emit("; " + text)

    def _g1(self, p, e=None, f=None):
        x, y, z = self.m.carriage(*p)
        self.max_b = max(self.max_b, abs(p[3]))
        s = f"G1 X{x:.3f} Y{y:.3f} Z{z:.3f} B{p[3] + self.b_trim:.3f}"
        if e is not None:
            s += f" E{e:.5f}"
        if f is not None:
            s += f" F{f:.0f}"
        self.emit(s)

    def _split(self, a, b):
        """Tip-space pieces from a to b with B steps of at most max_db."""
        n = max(1, math.ceil(abs(b[3] - a[3]) / self.max_db - 1e-9))
        return [tuple(a[i] + (b[i] - a[i]) * k / n for i in range(4)) for k in range(1, n + 1)]

    # retraction
    def do_retract(self):
        if not self.retracted and self.retract > 0:
            self.emit(f"G1 E{-self.retract:.3f} F{self.retract_f:.0f}")
            self.retracted = True

    def do_unretract(self):
        if self.retracted:
            self.emit(f"G1 E{self.retract:.3f} F{self.retract_f:.0f}")
            self.retracted = False

    # motion
    def set_start(self, p):
        self.pos = tuple(p)

    def travel_to(self, p):
        """Retract, lift above everything printed, move over, descend."""
        p = tuple(p)
        if self.pos is None:
            raise RuntimeError("start position not set")
        if dist3(self.pos, p) < 1e-6 and abs(self.pos[3] - p[3]) < 1e-9:
            return
        self.do_retract()
        safe = max(self.max_z, self.pos[2], p[2]) + self.hop
        up = (self.pos[0], self.pos[1], safe, self.pos[3])
        self._g1(up, f=self.travel_f)
        over = (p[0], p[1], safe, p[3])
        if dist3(up, over) > 1e-6 or abs(up[3] - over[3]) > 1e-9:
            for q in self._split(up, over):
                self._g1(q, f=self.travel_f)
        self._g1(p, f=self.travel_f)
        self.pos = p

    def extrude_path(self, pts, speed, kind):
        """pts: list of (x, y, z, b, width, height). Travel to the first, extrude the rest."""
        f = speed * 60.0
        start = tuple(pts[0][:4])
        if self.pos is None or dist3(self.pos, start) > 1e-6 or abs(self.pos[3] - start[3]) > 1e-9:
            self.travel_to(start)
        self.do_unretract()
        trace = [start]
        prev = pts[0]
        last = start
        for q in pts[1:]:
            pieces = self._split(prev[:4], q[:4])
            n = len(pieces)
            for k, s in enumerate(pieces, 1):
                t = (k - 0.5) / n
                w = prev[4] + (q[4] - prev[4]) * t
                h = prev[5] + (q[5] - prev[5]) * t
                length = dist3(last, s)
                e = w * h * length / FIL_AREA * self.flow
                self._g1(s, e=e, f=f)
                self.e_total += e
                self.max_z = max(self.max_z, s[2])
                trace.append(s)
                last = s
            prev = q
        self.pos = tuple(prev[:4])
        self.paths.append((kind, trace))


# --------------------------------------------------------------- start / end
def fan_cmd(a):
    # 2026-12-10: part fan after the prime line, percent (--fan). 0 = off.
    s = max(0, min(255, round(a.fan * 2.55)))
    return "M107" if s == 0 else f"M106 S{s}"


def write_start(w, a, prime_from, prime_to, mode_line):
    w.comment("generated by gen4axis.py " + mode_line)
    w.comment(f"arm {a.arm} mm (X), {a.arm_z} mm (Z), max tilt {a.max_tilt} deg, flow {a.flow}, "
              f"nozzle {a.nozzle_temp} C, bed {a.bed_temp} C")
    w.comment("REQUIRES: Z offset set at B=0. Homes itself (X/Y/Z and tilt) with the nozzle cold:")
    w.comment("wipe the nozzle tip clean first. G28 refuses above 150 C, which stops the print.")
    w.emit("M107")
    w.emit(f"M140 S{a.bed_temp}")
    # 2026-12-11: home here, nozzle cold, like START_PRINT. A manual G28 with plastic on the tip
    # triggered the Z switch early and the tile's first layer printed ~0.4 mm high.
    w.emit("G28")
    w.emit("_CHECK_TILT_READY")
    w.emit(f"M104 S{a.nozzle_temp}")
    w.emit(f"M190 S{a.bed_temp}")
    w.emit(f"M109 S{a.nozzle_temp}")
    w.emit("G90")
    w.emit("M83")
    w.emit("G92 E0")
    # Known starting pose: lift first (carriage Z), then bring B to 0, then go over the prime line.
    # Z25 clears the bed-edge Z switch bracket (~14 mm tall) on the way over.
    w.emit("G1 Z25 F600")
    w.emit("G1 B0 F1200")
    w.emit(f"G1 X{prime_from[0]:.3f} Y{prime_from[1]:.3f} F{a.travel_speed * 60:.0f}")
    # 2026-12-09: the Bowden nozzle drains while it heats, so the old thin 60 mm line (no purge,
    # and a retract before it) ran out before the nozzle was full and the first part printed
    # empty. Now: go straight down (no retract), purge a blob slowly, then a fat line that
    # thins out. At B0 carriage = tip, so these raw moves are tip moves too.
    w.emit("G1 Z0.6 F600")
    w.comment(f"purge {a.purge:.0f} mm of filament in place")
    w.emit(f"G1 E{a.purge:.3f} F150")
    w.e_total += a.purge
    w.set_start((prime_from[0], prime_from[1], 0.6, 0.0))
    w.comment("prime line")
    dx = prime_to[0] - prime_from[0]
    dy = prime_to[1] - prime_from[1]
    k = min(1.0, 10.0 / max(1e-9, math.hypot(dx, dy)))   # first 10 mm: ramp from the blob down to 0.3
    w.extrude_path([(prime_from[0], prime_from[1], 0.6, 0.0, 1.2, 0.6),
                    (prime_from[0] + dx * k, prime_from[1] + dy * k, 0.3, 0.0, 1.0, 0.3),
                    (prime_to[0], prime_to[1], 0.3, 0.0, 0.8, 0.3)], speed=15, kind="prime")


def write_end(w, a):
    w.comment("end")
    w.do_retract()
    p = w.pos
    w.travel_to((p[0], p[1], w.max_z + 15.0, 0.0))
    w.emit("M104 S0")
    w.emit("M140 S0")
    w.emit("M107")
    w.comment("Motors stay enabled so the head can't swing. idle_timeout turns them off later.")


# -------------------------------------------------------------------- armtest
def build_armtest(a):
    m = Machine(a.arm, a.max_tilt, arm_z=a.arm_z)
    w = Writer(m, a)
    angles = [float(v) for v in a.angles.split(",")]
    seg = a.seg_len
    h = a.line_h
    lw = a.line_w
    cols = [a.x - 10.0, a.x + 10.0]
    write_start(w, a, (a.x - 30.0, a.y - 15.0), (a.x + 30.0, a.y - 15.0),
                f"armtest angles {a.angles}")
    # single-layer test: part fan stays off, like a slicer's first layer (2026-12-10 pads test)
    for c, x in enumerate(cols, 1):
        w.comment(f"column {c}: one line along Y at X={x}, printed in parts")
        for i, b in enumerate(angles):
            y0 = a.y + i * seg
            w.comment(f"part B={b:+.1f}")
            w.extrude_path([(x, y0, h, b, lw, h), (x, y0 + seg, h, b, lw, h)],
                           speed=a.speed, kind=f"B{b:+.0f}")
    write_end(w, a)
    bmax = max(abs(b) for b in angles)
    notes = [
        f"Two columns, each one straight line along Y printed in {len(angles)} parts:",
        "  " + ", ".join(f"B={b:+g}" for b in angles) + " (front to back).",
        "If --arm is right, the parts of a column line up in X.",
        f"Measure d = X of the B=+{bmax:g} part minus X of the B=-{bmax:g} part",
        "(positive if the + part sits toward +X). Then",
        f"  true arm = {a.arm} + d / (2 * sin({bmax:g} deg)) = {a.arm} + d * {1 / (2 * math.sin(math.radians(bmax))):.3f}",
        "A shift of the whole column (all parts together) is tilt-zero error, not arm error.",
    ]
    return w, notes


# ----------------------------------------------------------------------- pads
def build_pads(a):
    """Single-layer square pads side by side along X, each at its own constant tilt.
    If the height correction is right, every pad has the same squish as the B=0 pad."""
    m = Machine(a.arm, a.max_tilt, arm_z=a.arm_z)
    w = Writer(m, a)
    angles = [float(v) for v in a.angles.split(",")]
    # 2026-12-10: per-pad nozzle height offsets (a first-layer height ladder). Extrusion stays
    # sized for line_h, so a pad printed too high shows gaps and one too low ploughs.
    offs = [float(v) for v in a.z_offsets.split(",")]
    if len(offs) == 1:
        offs = offs * len(angles)
    if len(offs) != len(angles):
        raise ValueError("--z-offsets needs one value, or one per pad")
    # per-pad tilt-zero trims (added to --b-trim), to test HOME_TILT trip changes in one print
    trims = [float(v) for v in a.b_trims.split(",")]
    if len(trims) == 1:
        trims = trims * len(angles)
    if len(trims) != len(angles):
        raise ValueError("--b-trims needs one value, or one per pad")
    base_trim = w.b_trim
    lw, h, s = a.line_w, a.line_h, a.size
    gap = 5.0
    n = len(angles)
    span = n * s + (n - 1) * gap
    left = a.x - span / 2.0
    y0, y1 = a.y - s / 2.0, a.y + s / 2.0
    write_start(w, a, (left, y0 - 10.0), (left + span, y0 - 10.0), f"pads angles {a.angles}")
    # single-layer test: part fan stays off, like a slicer's first layer (2026-12-10 pads test)
    for i, (b, dz, tr) in enumerate(zip(angles, offs, trims)):
        x0 = left + i * (s + gap)
        zn = h + dz
        w.b_trim = base_trim + tr
        w.comment(f"pad {i + 1}: B={b:+.1f}, trim {w.b_trim:+.2f}, nozzle Z {zn:.2f} (offset {dz:+.2f}), "
                  f"X {x0:.1f}..{x0 + s:.1f}")
        xs = list(frange(x0 + lw / 2.0, x0 + s - lw / 2.0, lw))
        # 2026-12-10 (pads_trim): on a flat bed a tilted nozzle's face is not flat to the bed; its low
        # edge is on the side away from the tip lean. Stepping toward that low edge irons each new line
        # flat (B-15 stepping +X: solid); stepping the other way drags the high edge over the new line
        # and the low edge over the old one (B+15 stepping +X: gappy at every trim). So step away from
        # the lean: B>0 (tip toward +X) fills from +X to -X.
        if b > 0:
            xs.reverse()
        pts = []
        for j, x in enumerate(xs):
            ya, yb = (y0, y1) if j % 2 == 0 else (y1, y0)
            pts += [(x, ya, zn, b, lw, h), (x, yb, zn, b, lw, h)]
        w.extrude_path(pts, speed=a.speed, kind=f"B{b:+.0f}")
    w.b_trim = base_trim
    write_end(w, a)
    notes = [
        "Tilt trims per pad (deg, on top of --b-trim): " + ", ".join(f"{t:+.2f}" for t in trims) + ".",
        f"{n} single-layer pads, {s:g} x {s:g} mm, {h:g} mm thick, left to right (-X to +X): "
        + ", ".join(f"B={b:+g}" for b in angles) + ".",
        "Nozzle Z offsets per pad: " + ", ".join(f"{d:+.2f}" for d in offs) + " mm.",
        "Compare each tilted pad with the B=0 pad: same look = height right.",
        "Rough / ridged / ploughed, or see-through thin spots squeezed flat = nozzle too LOW at that tilt.",
        "Separate round lines with gaps between them = nozzle too HIGH.",
        f"Height lever used: arm_z {a.arm_z} (sideways arm {a.arm}).",
    ]
    return w, notes


# ----------------------------------------------------------------------- tile
def build_tile(a):
    m = Machine(a.arm, a.max_tilt, arm_z=a.arm_z)
    w = Writer(m, a)
    lw = a.line_w
    cx, cy = a.x, a.y
    hx, hy = a.size_x / 2.0, a.size_y / 2.0
    x0, x1, y0, y1 = cx - hx, cx + hx, cy - hy, cy + hy

    base_h = a.first_h + (a.base_layers - 1) * a.layer_h
    slope = math.radians(a.max_slope)
    radius = hx / math.sin(slope)
    drop = radius * math.cos(slope)

    def surf(x):
        u = x - cx
        return base_h + a.edge_h + math.sqrt(radius * radius - u * u) - drop

    def dsurf(x):
        u = x - cx
        return -u / math.sqrt(radius * radius - u * u)

    crown = surf(cx) - base_h
    n_np = math.ceil(crown / a.max_layer_h - 1e-9)
    t_min = a.edge_h / n_np
    if t_min < a.min_layer_h:
        raise ValueError(f"thinnest non-planar layer {t_min:.3f} mm is under --min-layer-h "
                         f"{a.min_layer_h}; raise --edge-h or --max-layer-h")

    mode = "tilt" if a.tilt else "no tilt (B held at 0)"
    write_start(w, a, (x0, y0 - 10.0), (x1, y0 - 10.0),
                f"tile {a.size_x}x{a.size_y} slope {a.max_slope} deg, {mode}")

    # ---- planar base: 2 perimeters + solid rectilinear infill, alternating direction
    for i in range(a.base_layers):
        h = a.first_h if i == 0 else a.layer_h
        z = a.first_h + i * a.layer_h
        sp = a.first_speed if i == 0 else a.base_speed
        if i == 1:
            w.emit(fan_cmd(a))
        w.comment(f"LAYER base {i + 1}/{a.base_layers} z={z:.3f}")
        for k in (0.5, 1.5):
            ins = k * lw
            loop = [(x0 + ins, y0 + ins), (x1 - ins, y0 + ins), (x1 - ins, y1 - ins),
                    (x0 + ins, y1 - ins), (x0 + ins, y0 + ins)]
            w.extrude_path([(p[0], p[1], z, 0.0, lw, h) for p in loop], speed=sp, kind="base")
        ins = 2.0 * lw - 0.15 * lw
        pts = []
        if i % 2 == 0:      # lines along Y
            xs = frange(x0 + ins + lw / 2, x1 - ins - lw / 2, lw)
            for j, x in enumerate(xs):
                ya, yb = (y0 + ins, y1 - ins) if j % 2 == 0 else (y1 - ins, y0 + ins)
                pts += [(x, ya, z, 0.0, lw, h), (x, yb, z, 0.0, lw, h)]
        else:               # lines along X
            ys = frange(y0 + ins + lw / 2, y1 - ins - lw / 2, lw)
            for j, y in enumerate(ys):
                xa, xb = (x0 + ins, x1 - ins) if j % 2 == 0 else (x1 - ins, x0 + ins)
                pts += [(xa, y, z, 0.0, lw, h), (xb, y, z, 0.0, lw, h)]
        w.extrude_path(pts, speed=sp, kind="base")

    # ---- non-planar layers, blended from the flat base top to the curved surface
    for k in range(1, n_np + 1):
        frac = k / n_np

        def zk(x, frac=frac):
            return base_h + frac * (surf(x) - base_h)

        def tk(x):
            return (surf(x) - base_h) / n_np

        def bk(x, frac=frac):
            return math.degrees(math.atan(frac * dsurf(x))) if a.tilt else 0.0

        def pt(x, y):
            return (x, y, zk(x), bk(x), lw, tk(x))

        w.comment(f"LAYER np {k}/{n_np}")
        # one perimeter loop, sampled along X where the height and tilt change
        ins = 0.5 * lw
        xa, xb, ya, yb = x0 + ins, x1 - ins, y0 + ins, y1 - ins
        loop = [pt(x, ya) for x in frange(xa, xb, a.sample)]
        loop += [pt(xb, yb)]
        loop += [pt(x, yb) for x in frange(xb, xa, -a.sample)]
        loop += [pt(xa, ya)]
        w.extrude_path(loop, speed=a.np_speed, kind="np")
        # lines along Y: tilt and height are constant along each line.
        # 2026-12-09: each half is filled from its X edge UP to the crown. Laid -X -> +X all the
        # way across, every line on the +X half went in downhill of the line just laid, and the
        # nozzle face ploughed that line (tile_notilt came out rough on one half).
        ins = 1.5 * lw - 0.15 * lw
        xs = frange(x0 + ins, x1 - ins, lw)
        rising = [x for x in xs if dsurf(x) >= 0.0]            # -X edge -> crown
        falling = [x for x in xs if dsurf(x) < 0.0][::-1]      # +X edge -> crown
        kind = "np_top" if k == n_np else "np"
        for half in (rising, falling):
            pts = []
            for j, x in enumerate(half):
                ya, yb = (y0 + lw, y1 - lw) if j % 2 == 0 else (y1 - lw, y0 + lw)
                pts += [pt(x, ya), pt(x, yb)]
            if pts:
                w.extrude_path(pts, speed=a.np_speed, kind=kind)

    write_end(w, a)
    notes = [
        f"Tile {a.size_x} x {a.size_y} mm at ({cx}, {cy}). Flat base {base_h:.2f} mm, "
        f"then {n_np} non-planar layers ({t_min:.3f} mm at the X edges, "
        f"{crown / n_np:.3f} mm at the crown).",
        f"Top: an arc along X, highest {surf(cx):.2f} mm at the middle, {base_h + a.edge_h:.2f} mm at the X edges, "
        f"steepest {a.max_slope} deg at the edges.",
        "Tilt: " + ("nozzle follows the slope (B = atan(slope))." if a.tilt
                    else "held at B=0, the 3-axis non-planar comparison."),
    ]
    return w, notes, (surf, base_h, n_np)


# ----------------------------------------------------------------------- pipe
def build_pipe(a):
    """S-shaped pipe in the XZ plane: up, 90 deg bend over to horizontal, straight run,
    90 deg bend back to vertical, short leg, flared lip. Each layer is a set of
    concentric rings square to the pipe; in the bends the rings fan around the bend
    axis (thin on the inside of the bend, thick on the outside). The nozzle stays
    square to the layer, so B goes 0 -> -90 -> 0 (or 0 -> +90 -> 0 with --mirror).
    The whole pipe is one continuous path: each layer runs the walls in the opposite
    radial order to the one before, so the next layer starts right above the end of the
    last one and there are no travels or retracts."""
    m = Machine(a.arm, a.max_tilt, arm_z=a.arm_z)
    w = Writer(m, a)
    lw = a.line_w
    sgn = -1.0 if a.mirror else 1.0          # +1: the pipe heads toward +X
    ro, rb = a.radius, a.bend_radius
    r_in = ro - a.walls * lw
    if r_in < 2.0:
        raise ValueError("bore under 4 mm: lower --walls or raise --radius")
    if rb < ro + 3.0:
        raise ValueError("--bend-radius must be at least --radius + 3")
    quarter = rb * math.pi / 2.0
    x_start = a.x - sgn * (2 * rb + a.run) / 2.0
    h1 = a.leg1
    s1 = h1                      # end of leg 1
    s2 = s1 + quarter            # end of bend 1
    s3 = s2 + a.run              # end of the run
    s4 = s3 + quarter            # end of bend 2
    s5 = s4 + a.leg2             # end of leg 2, lip starts
    s_end = s5 + a.lip_out + a.lip_h

    def station(s):
        """Centerline (x, z), tangent angle alpha (deg from +Z toward the run), bend axis or None."""
        if s <= s1:
            return x_start, s, 0.0, None
        if s <= s2:
            ph = (s - s1) / rb
            return (x_start + sgn * rb * (1 - math.cos(ph)), h1 + rb * math.sin(ph),
                    math.degrees(ph), (x_start + sgn * rb, h1))
        if s <= s3:
            return x_start + sgn * (rb + s - s2), h1 + rb, 90.0, None
        if s <= s4:
            ps = (s - s3) / rb
            return (x_start + sgn * (rb + a.run + rb * math.sin(ps)), h1 + 2 * rb - rb * math.cos(ps),
                    90.0 - math.degrees(ps), (x_start + sgn * (rb + a.run), h1 + 2 * rb))
        return x_start + sgn * (2 * rb + a.run), h1 + 2 * rb + (s - s4), 0.0, None

    def r_outer(s):
        if s <= s5:
            return ro
        return ro + min(a.lip_out, s - s5)   # 45 deg chamfer out, then straight

    # layer stations along the centerline
    stations = [a.first_h]
    while stations[-1] + a.layer_h <= s_end + 1e-9:
        stations.append(stations[-1] + a.layer_h)

    theta0 = math.pi / 2.0                    # seam on the +Y (back) side
    t_lo, t_hi = 1e9, 0.0
    layers = []
    prev_s = 0.0
    for i, s in enumerate(stations):
        cx, cz, alpha, axis = station(s)
        ar = math.radians(alpha)
        b = -sgn * alpha
        # ring frame: v in the XZ plane square to the tangent, u = +Y
        vx, vz = math.cos(ar), -sgn * math.sin(ar)
        ds = s - prev_s
        prev_s = s
        rout = r_outer(s)
        n = max(1, math.ceil((rout - r_in) / lw - 1e-9))
        sp = (rout - r_in) / n
        radii = [(r_in + (k + 0.5) * sp, sp) for k in range(n)]
        if i == 0:
            radii += [(ro + (j + 0.5) * lw, lw) for j in range(a.brim)]
        outward = (i % 2 == 1)
        radii.sort(key=lambda r: r[0], reverse=not outward)
        pts = []
        for rad, width in radii:
            nseg = max(24, math.ceil(2 * math.pi * rad / a.seg_len))
            for j in range(nseg + 1):
                th = theta0 + 2 * math.pi * j / nseg
                px = cx + rad * math.cos(th) * vx
                py = a.y + rad * math.sin(th)
                pz = cz + rad * math.cos(th) * vz
                if axis is None:
                    t = ds
                else:
                    t = ds * math.hypot(px - axis[0], pz - axis[1]) / rb
                t_lo, t_hi = min(t_lo, t), max(t_hi, t)
                pts.append((px, py, pz, b, width, t))
        layers.append(pts)

    if t_lo < a.min_layer_h or t_hi > a.max_layer_h:
        raise ValueError(f"layer thickness runs {t_lo:.3f}..{t_hi:.3f} mm in the bends, outside "
                         f"--min-layer-h {a.min_layer_h} / --max-layer-h {a.max_layer_h}: "
                         f"change --bend-radius or --layer-h")

    side = "+X" if sgn > 0 else "-X"
    write_start(w, a, (a.x - 30.0, a.y - ro - a.brim * lw - 12.0),
                (a.x + 30.0, a.y - ro - a.brim * lw - 12.0),
                f"pipe r{ro} bend {rb} toward {side}")
    w.comment(f"LAYER pipe 1/{len(layers)}")
    w.extrude_path(layers[0], speed=a.first_speed, kind="base")
    w.emit(fan_cmd(a))
    w.comment(f"LAYER pipe 2..{len(layers)} as one continuous path")
    rest = [p for lay in layers[1:] for p in lay]
    w.extrude_path(rest, speed=a.speed, kind="np_top")
    write_end(w, a)
    top = s_end + 0.0
    notes = [
        f"Pipe, outer radius {ro} mm, {a.walls} walls ({a.walls * lw:.2f} mm), bore {2 * r_in:.1f} mm.",
        f"Up {a.leg1} mm, 90 deg bend (radius {rb}) toward {side}, {a.run} mm run, 90 deg bend back up, "
        f"{a.leg2} mm leg, lip +{a.lip_out} mm x {a.lip_h} mm.",
        f"{len(layers)} layers; in the bends the layers run {t_lo:.3f} mm (inside) to {t_hi:.3f} mm (outside).",
        f"Tilt goes 0 -> {-sgn * 90:+.0f} -> 0 deg. In the run the carriage sits {a.arm_z:.1f} mm lower "
        f"and {a.arm:.1f} mm toward {side} of the tip.",
        f"Centerline length {top:.1f} mm, top of the pipe about {h1 + 2 * rb + a.leg2 + a.lip_out + a.lip_h:.0f} mm.",
        "Run armtest first: at 90 deg any arm error shows up 1:1 as a step in the pipe.",
    ]
    return w, notes


# ----------------------------------------------------------------------- horn
def rounded_ngon(n, apo, rc, phi, seg):
    """Closed convex outline: regular n-gon with apothem apo, corners rounded to radius rc,
    a corner pointing at angle phi. rc >= apo gives a circle of radius apo. Insetting by d is
    exactly rounded_ngon(n, apo - d, max(0, rc - d), ...). Points (p, q), roughly seg apart."""
    rc = max(0.0, min(rc, apo))
    half = math.pi / n
    rcen = (apo - rc) / math.cos(half)          # corner arc centres
    pts = []
    for k in range(n):
        c = phi + 2 * math.pi * k / n
        cx, cy = rcen * math.cos(c), rcen * math.sin(c)
        m = max(1, math.ceil(rc * 2 * half / seg)) if rc > 1e-9 else 0
        for j in range(m + 1):
            t = c - half + 2 * half * j / max(1, m)
            pts.append((cx + rc * math.cos(t), cy + rc * math.sin(t)))
        # straight edge to the next corner's arc
        c2 = c + 2 * half
        nx, ny = rcen * math.cos(c2) + rc * math.cos(c2 - half), rcen * math.sin(c2) + rc * math.sin(c2 - half)
        ex, ey = pts[-1]
        ne = max(1, math.ceil(math.hypot(nx - ex, ny - ey) / seg))
        for j in range(1, ne):
            pts.append((ex + (nx - ex) * j / ne, ey + (ny - ey) * j / ne))
    # drop duplicates (rc = 0 or circle), start at the point nearest +q (the back seam)
    clean = []
    for p in pts:
        if not clean or math.hypot(p[0] - clean[-1][0], p[1] - clean[-1][1]) > 1e-6:
            clean.append(p)
    if math.hypot(clean[0][0] - clean[-1][0], clean[0][1] - clean[-1][1]) < 1e-6:
        clean.pop()
    k0 = min(range(len(clean)), key=lambda i: abs(math.atan2(clean[i][0], clean[i][1])))
    clean = clean[k0:] + clean[:k0]
    return clean + [clean[0]]


def _signed_dist(pt, poly):
    """Signed distance from pt to a closed convex polygon (CCW or CW), + outside."""
    best = 1e9
    inside = True
    area = sum(poly[i][0] * poly[i + 1][1] - poly[i + 1][0] * poly[i][1] for i in range(len(poly) - 1))
    sg = 1.0 if area > 0 else -1.0
    for i in range(len(poly) - 1):
        ax, ay = poly[i]
        bx, by = poly[i + 1]
        dx, dy = bx - ax, by - ay
        L2 = dx * dx + dy * dy
        if L2 < 1e-12:
            continue
        t = max(0.0, min(1.0, ((pt[0] - ax) * dx + (pt[1] - ay) * dy) / L2))
        best = min(best, math.hypot(pt[0] - ax - t * dx, pt[1] - ay - t * dy))
        if sg * (dx * (pt[1] - ay) - dy * (pt[0] - ax)) < 0:
            inside = False
    return -best if inside else best


def build_horn(a):
    """Showpiece: a twisted hexagonal horn. A flared hex foot with a solid floor, a straight
    stem, a 90 deg sweep toward +X, a short run, then a bell that flares and morphs from a
    rounded hexagon into a circle, hanging sideways in mid-air. No supports: every layer is
    square to the horn's axis and the nozzle follows it (B 0 -> -90). The hexagon twists
    the whole way, so the facets spiral through the bend. One continuous path, like pipe."""
    m = Machine(a.arm, a.max_tilt, arm_z=a.arm_z)
    w = Writer(m, a)
    lw = a.line_w
    n = a.sides
    rb = a.bend_radius
    s_foot = a.foot_h
    s1 = a.stem                          # bend starts (centerline height)
    quarter = rb * math.pi / 2.0
    s2 = s1 + quarter
    s3 = s2 + a.run
    s4 = s3 + a.bell_len
    s_end = s4 + a.rim
    x0 = a.x
    if s_foot >= s1:
        raise ValueError("--foot-h must be below --stem")
    corner = a.apothem / math.cos(math.pi / n)
    if rb < corner + 8.0:
        raise ValueError("--bend-radius too small for the horn's corners")

    def station(s):
        if s <= s1:
            return x0, s, 0.0, None
        if s <= s2:
            ph = (s - s1) / rb
            return x0 + rb * (1 - math.cos(ph)), s1 + rb * math.sin(ph), math.degrees(ph), (x0 + rb, s1)
        return x0 + rb + (s - s2), s1 + rb, 90.0, None

    def smooth(u):
        return 0.5 - 0.5 * math.cos(math.pi * max(0.0, min(1.0, u)))

    def shape(s):
        """apothem, corner radius, twist angle (rad) of the OUTER surface at s."""
        apo, rc = a.apothem, a.corner
        if s < s_foot:
            apo = a.apothem + (a.foot_apothem - a.apothem) * (1.0 - smooth(s / s_foot))
        elif s > s3:
            u = min(1.0, (s - s3) / a.bell_len)
            apo = a.apothem + (a.bell_apothem - a.apothem) * u ** a.bell_power
            rc = a.corner + (apo - a.corner) * u ** 1.5
        phi = math.radians(a.twist) * s / s_end + math.pi / 2.0
        return apo, rc, phi

    stations = [a.first_h]
    while stations[-1] + a.layer_h <= s_end + 1e-9:
        stations.append(stations[-1] + a.layer_h)

    t_lo, t_hi = 1e9, 0.0
    worst_over = 0.0
    layers = []
    prev_s = 0.0
    prev_outer = None
    end_outer = False                    # where the previous layer finished
    for i, s in enumerate(stations):
        cx, cz, alpha, axis = station(s)
        ar = math.radians(alpha)
        b = -alpha
        vx, vz = math.cos(ar), -math.sin(ar)
        ds = s - prev_s
        prev_s = s
        apo, rc, phi = shape(s)
        floor = i < a.floor_layers
        insets = []
        k = 0
        while True:
            d = (k + 0.5) * lw
            if apo - d < (0.5 * lw if floor else 0.0):
                break
            if not floor and k >= a.walls:
                break
            insets.append((d, lw))
            k += 1
        if i == 0:
            insets = [(-(j + 0.5) * lw, lw) for j in range(a.brim)] + insets
        # Inward = increasing inset d. Layer 1 and any layer after one that ended on the outside
        # go inward; otherwise outward, so each layer starts right above where the last ended.
        inward = i == 0 or end_outer
        insets.sort(key=lambda r: r[0], reverse=not inward)
        end_outer = not inward
        outer2d = rounded_ngon(n, apo, rc, phi, a.seg_len)
        if prev_outer is not None and ds > 1e-9:
            for p2 in outer2d[::3]:
                off = abs(_signed_dist(p2, prev_outer))
                if axis is None:
                    t = ds
                else:
                    px = cx + p2[0] * vx
                    pz = cz + p2[0] * vz
                    t = ds * math.hypot(px - axis[0], pz - axis[1]) / rb
                worst_over = max(worst_over, math.degrees(math.atan2(off, t)))
        prev_outer = outer2d
        pts = []
        for d, width in insets:
            ring = rounded_ngon(n, apo - d, rc - d, phi, a.seg_len)
            for (pp, qq) in ring:
                px = cx + pp * vx
                py = a.y + qq
                pz = cz + pp * vz
                if axis is None:
                    t = ds
                else:
                    t = ds * math.hypot(px - axis[0], pz - axis[1]) / rb
                t_lo, t_hi = min(t_lo, t), max(t_hi, t)
                pts.append((px, py, pz, b, width, t))
        layers.append(pts)

    if t_lo < a.min_layer_h or t_hi > a.max_layer_h:
        raise ValueError(f"layer thickness runs {t_lo:.3f}..{t_hi:.3f} mm in the bend, outside "
                         f"--min-layer-h {a.min_layer_h} / --max-layer-h {a.max_layer_h}")
    if worst_over > a.max_overhang:
        raise ValueError(f"steepest overhang {worst_over:.1f} deg is past --max-overhang {a.max_overhang}")

    foot_r = a.foot_apothem / math.cos(math.pi / n) + a.brim * lw
    py_line = a.y - foot_r - 10.0
    write_start(w, a, (x0 - 30.0, py_line), (x0 + 30.0, py_line), f"horn {n}-sided, twist {a.twist}")
    w.comment(f"LAYER horn 1/{len(layers)}")
    w.extrude_path(layers[0], speed=a.first_speed, kind="base")
    w.emit(fan_cmd(a))
    w.comment(f"LAYER horn 2..{len(layers)} as one continuous path")
    rest = [p for lay in layers[1:] for p in lay]
    w.extrude_path(rest, speed=a.speed, kind="np_top")
    write_end(w, a)
    cz_run = s1 + rb
    notes = [
        f"Horn: {n}-sided, twisting {a.twist:g} deg end to end, {a.walls} walls ({a.walls * lw:.2f} mm).",
        f"Foot apothem {a.foot_apothem} -> stem {a.apothem} over {a.foot_h} mm ({a.floor_layers} solid floor "
        f"layers), stem to {a.stem} mm, 90 deg bend (radius {rb}) toward +X, {a.run} mm run, "
        f"{a.bell_len} mm bell to apothem {a.bell_apothem} (round), {a.rim} mm rim.",
        f"{len(layers)} layers; in the bend {t_lo:.3f} (inside) to {t_hi:.3f} mm (outside); "
        f"steepest overhang between layers {worst_over:.1f} deg.",
        f"Bell axis {cz_run:.0f} mm above the bed, mouth {2 * a.bell_apothem:.0f} mm across, "
        f"tip of the bell at X {x0 + rb + a.run + a.bell_len + a.rim:.0f}.",
        "The bore runs unbroken from the bell to the floor: pour sand or BBs in through the bell "
        "to weight the foot so it stands.",
    ]
    return w, notes


def frange(start, stop, step):
    """Inclusive range for floats; the last value lands exactly on stop."""
    n = max(1, int(math.floor(abs(stop - start) / abs(step) + 1e-9)))
    vals = [start + i * step for i in range(n + 1)]
    if abs(vals[-1] - stop) > 1e-6:
        vals.append(stop)
    return vals


# -------------------------------------------------------------------- preview
COLORS = {"prime": "#999999", "base": "#4a7bd0", "np": "#e0902a", "np_top": "#d03a3a"}


def write_svg(path, w, arm, zs_k=3.0):
    """Top view (XY) and side view (XZ) of the tip paths, plus nozzle axes on the last path."""
    pts = [p for _, tr in w.paths for p in tr]
    xs = [p[0] for p in pts]
    ys = [p[1] for p in pts]
    zs = [p[2] for p in pts]
    xmin, xmax = min(xs) - 5, max(xs) + 5
    ymin, ymax = min(ys) - 5, max(ys) + 5
    zmin, zmax = -2, max(zs) + 14
    scale = 520.0 / (xmax - xmin)
    top_h = (ymax - ymin) * scale
    side_h = (zmax - zmin) * scale * zs_k    # side view stretched zs_k times in Z
    W, H = 560, top_h + side_h + 70

    def tx(x):
        return 20 + (x - xmin) * scale

    out = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H:.0f}" '
           f'font-family="sans-serif" font-size="12">',
           '<rect width="100%" height="100%" fill="white"/>',
           '<text x="20" y="16">Top view (X right, Y up)</text>',
           f'<text x="20" y="{top_h + 46:.0f}">Side view (X right, Z up, Z x{zs_k:g}); '
           f'black ticks = nozzle axis</text>']
    for kind, tr in w.paths:
        tr = tr[::max(1, len(tr) // 20000)]
        col = COLORS.get(kind, "#7a4ad0" if kind.startswith("B-") else "#2a9d4a")
        d = " ".join(f"{tx(p[0]):.1f},{20 + (ymax - p[1]) * scale:.1f}" for p in tr)
        out.append(f'<polyline points="{d}" fill="none" stroke="{col}" stroke-width="0.6"/>')
        d = " ".join(f"{tx(p[0]):.1f},{top_h + 50 + (zmax - p[2]) * scale * zs_k:.1f}" for p in tr)
        out.append(f'<polyline points="{d}" fill="none" stroke="{col}" stroke-width="0.6"/>')
    last = w.paths[-1][1] if w.paths else []
    tick = 4.0
    for p in last[::max(4, len(last) // 300)]:
        r = math.radians(p[3])
        x2, z2 = p[0] - tick * math.sin(r), p[2] + tick * math.cos(r) / zs_k
        out.append(f'<line x1="{tx(p[0]):.1f}" y1="{top_h + 50 + (zmax - p[2]) * scale * zs_k:.1f}" '
                   f'x2="{tx(x2):.1f}" y2="{top_h + 50 + (zmax - z2) * scale * zs_k:.1f}" '
                   f'stroke="black" stroke-width="0.8"/>')
    out.append("</svg>")
    with open(path, "w", encoding="utf-8") as fh:
        fh.write("\n".join(out))


# ------------------------------------------------------------------------ cli
def common(p):
    p.add_argument("-o", "--out", help="output .gcode path")
    # 46.0 measured with armtest 2026-12-09 (0.6 nozzle; the design value 41.15 printed a 2.5 mm staircase).
    p.add_argument("--arm", type=float, default=46.0, help="pivot to nozzle tip, mm (default 46.0, armtest 2026-12-09)")
    p.add_argument("--arm-z", type=float, default=None,
                   help="lever for the HEIGHT correction Z = -arm_z*(1-cos B), mm (default: same as --arm)")
    p.add_argument("--max-tilt", type=float, default=20.0,
                   help="refuse any |B| above this, deg (default 20: X1E sock limit)")
    p.add_argument("--x", type=float, default=150.0, help="part centre X")
    p.add_argument("--y", type=float, default=150.0, help="part centre Y")
    p.add_argument("--nozzle-temp", type=int, default=220)
    p.add_argument("--fan", type=float, default=100, help="part fan after the prime line, percent (0 = off)")
    p.add_argument("--b-trim", type=float, default=0.0,
                   help="tilt-zero trim, deg: printer gets B + trim (same as raising HOME_TILT trip by trim)")
    p.add_argument("--purge", type=float, default=10.0,
                   help="filament pushed out in place before the prime line, mm (Bowden drains while heating)")
    p.add_argument("--bed-temp", type=int, default=60)
    p.add_argument("--flow", type=float, default=0.93,
                   help="extrusion multiplier (default 0.93: 2026-12-11 tile test, 1.00 over-extruded the crown by ~1 mm)")
    p.add_argument("--retract", type=float, default=4.0, help="retract length, mm (Bowden)")
    p.add_argument("--retract-speed", type=float, default=35.0, help="mm/s")
    p.add_argument("--hop", type=float, default=2.0, help="travel clearance above the highest printed point, mm")
    p.add_argument("--travel-speed", type=float, default=80.0, help="mm/s")
    p.add_argument("--max-db", type=float, default=1.0, help="largest B change per G1, deg")
    p.add_argument("--no-svg", action="store_true", help="skip the .svg preview")


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = ap.add_subparsers(dest="mode", required=True)

    p = sub.add_parser("armtest", help="calibrate the pivot-to-tip arm length")
    common(p)
    p.add_argument("--angles", default="-15,0,15", help="tilt of each part, deg, front to back")
    p.add_argument("--seg-len", type=float, default=20.0, help="length of each part, mm")
    p.add_argument("--line-h", type=float, default=0.3, help="line height above the bed, mm")
    p.add_argument("--line-w", type=float, default=0.65)  # 0.6 nozzle (2026-12-09)
    p.add_argument("--speed", type=float, default=15.0, help="mm/s")

    p = sub.add_parser("pads", help="check the height correction: one flat pad per tilt, compare the squish")
    common(p)
    p.add_argument("--angles", default="-15,0,15", help="tilt of each pad, deg, left to right")
    p.add_argument("--z-offsets", default="0", help="nozzle height offset per pad, mm (one value or one per pad)")
    p.add_argument("--b-trims", default="0", help="tilt-zero trim per pad, deg (one value or one per pad)")
    p.add_argument("--size", type=float, default=20.0, help="pad size, mm")
    p.add_argument("--line-h", type=float, default=0.3, help="pad thickness, mm")
    p.add_argument("--line-w", type=float, default=0.65)
    p.add_argument("--speed", type=float, default=20.0, help="mm/s")

    p = sub.add_parser("tile", help="flat base with an arched top along X")
    common(p)
    p.add_argument("--no-tilt", dest="tilt", action="store_false", help="hold B at 0 (comparison print)")
    p.add_argument("--size-x", type=float, default=40.0)
    p.add_argument("--size-y", type=float, default=40.0)
    p.add_argument("--max-slope", type=float, default=15.0, help="steepest top slope (at the X edges), deg")
    p.add_argument("--first-h", type=float, default=0.3, help="first layer height")
    p.add_argument("--layer-h", type=float, default=0.25, help="base layer height")
    p.add_argument("--base-layers", type=int, default=6)
    p.add_argument("--edge-h", type=float, default=2.0, help="non-planar part thickness at the X edges")
    p.add_argument("--max-layer-h", type=float, default=0.3, help="thickest non-planar layer (crown)")
    p.add_argument("--min-layer-h", type=float, default=0.08, help="refuse thinner non-planar layers")
    p.add_argument("--line-w", type=float, default=0.65)  # 0.6 nozzle (2026-12-09)
    p.add_argument("--sample", type=float, default=0.5, help="perimeter sampling along X, mm")
    p.add_argument("--first-speed", type=float, default=15.0)
    p.add_argument("--base-speed", type=float, default=30.0)
    p.add_argument("--np-speed", type=float, default=15.0, help="non-planar speed, mm/s")

    p = sub.add_parser("pipe", help="S pipe: up, 90 deg bend, run, 90 deg bend back up, lip")
    common(p)
    p.set_defaults(max_tilt=90.0, x=150.0, y=150.0)
    p.add_argument("--mirror", action="store_true", help="head toward -X instead (tilt goes to +90)")
    p.add_argument("--radius", type=float, default=10.0, help="pipe outer radius, mm")
    p.add_argument("--walls", type=int, default=3)
    p.add_argument("--bend-radius", type=float, default=25.0, help="centerline radius of each bend")
    p.add_argument("--leg1", type=float, default=30.0, help="first vertical leg, mm")
    p.add_argument("--run", type=float, default=20.0, help="horizontal run between the bends, mm")
    p.add_argument("--leg2", type=float, default=15.0, help="last vertical leg, mm")
    p.add_argument("--lip-out", type=float, default=2.5, help="lip sticks out this far (45 deg chamfer)")
    p.add_argument("--lip-h", type=float, default=6.0, help="straight height of the lip")
    p.add_argument("--brim", type=int, default=5, help="brim loops on the first layer")
    p.add_argument("--first-h", type=float, default=0.3)
    p.add_argument("--layer-h", type=float, default=0.2, help="layer height along the centerline")
    p.add_argument("--min-layer-h", type=float, default=0.08)
    p.add_argument("--max-layer-h", type=float, default=0.32)
    p.add_argument("--line-w", type=float, default=0.65)  # 0.6 nozzle (2026-12-09)
    p.add_argument("--seg-len", type=float, default=1.0, help="ring segment length, mm")
    p.add_argument("--first-speed", type=float, default=12.0)
    p.add_argument("--speed", type=float, default=15.0, help="mm/s")

    p = sub.add_parser("horn", help="showpiece: twisted hex horn, 90 deg sweep, bell hanging in mid-air")
    common(p)
    p.set_defaults(max_tilt=90.0, x=95.0, y=150.0)
    p.add_argument("--sides", type=int, default=6)
    p.add_argument("--twist", type=float, default=180.0, help="total twist foot to rim, deg")
    p.add_argument("--apothem", type=float, default=11.0, help="stem: centre to flat, mm")
    p.add_argument("--corner", type=float, default=2.5, help="stem corner radius, mm")
    p.add_argument("--foot-apothem", type=float, default=22.0)
    p.add_argument("--foot-h", type=float, default=22.0, help="height of the foot flare")
    p.add_argument("--floor-layers", type=int, default=4, help="solid floor layers")
    p.add_argument("--stem", type=float, default=45.0, help="height where the bend starts")
    p.add_argument("--bend-radius", type=float, default=45.0)
    p.add_argument("--run", type=float, default=12.0, help="straight run after the bend")
    p.add_argument("--bell-len", type=float, default=55.0)
    p.add_argument("--bell-apothem", type=float, default=27.0, help="bell mouth radius (round)")
    p.add_argument("--bell-power", type=float, default=2.5, help="flare curve exponent")
    p.add_argument("--rim", type=float, default=3.0, help="straight rim after the flare")
    p.add_argument("--walls", type=int, default=2)
    p.add_argument("--brim", type=int, default=4)
    p.add_argument("--first-h", type=float, default=0.3)
    p.add_argument("--layer-h", type=float, default=0.24)
    p.add_argument("--min-layer-h", type=float, default=0.08)
    p.add_argument("--max-layer-h", type=float, default=0.32)
    p.add_argument("--max-overhang", type=float, default=45.0, help="refuse steeper wall overhangs, deg")
    p.add_argument("--line-w", type=float, default=0.65)
    p.add_argument("--seg-len", type=float, default=1.0)
    p.add_argument("--first-speed", type=float, default=12.0)
    p.add_argument("--speed", type=float, default=15.0, help="mm/s")

    a = ap.parse_args(argv)
    if a.arm_z is None:
        a.arm_z = a.arm
    zs_k = 3.0
    if a.mode == "armtest":
        w, notes = build_armtest(a)
        default = "armtest.gcode"
    elif a.mode == "pads":
        w, notes = build_pads(a)
        default = "pads.gcode"
    elif a.mode == "pipe":
        w, notes = build_pipe(a)
        default = "pipe.gcode"
        zs_k = 1.0
    elif a.mode == "horn":
        w, notes = build_horn(a)
        default = "horn.gcode"
        zs_k = 1.0
    else:
        w, notes, _ = build_tile(a)
        default = "tile_tilt.gcode" if a.tilt else "tile_notilt.gcode"
    out = a.out or os.path.join(os.path.dirname(os.path.abspath(__file__)), default)

    header = [f"; {n}" for n in notes]
    header.append(f"; filament {w.e_total:.1f} mm (~{w.e_total * FIL_AREA * 1.24 / 1000:.2f} g PLA), "
                  f"max |B| {w.max_b:.2f} deg, {len(w.out)} lines")
    with open(out, "w", encoding="utf-8", newline="\n") as fh:
        fh.write("\n".join(header + w.out) + "\n")
    if not a.no_svg:
        write_svg(os.path.splitext(out)[0] + ".svg", w, a.arm, zs_k)
    print(f"wrote {out}")
    for n in notes:
        print("  " + n)
    print(f"  filament {w.e_total:.1f} mm, max |B| {w.max_b:.2f} deg, {len(w.out)} lines")


if __name__ == "__main__":
    try:
        main()
    except ValueError as exc:
        sys.exit(f"error: {exc}")
