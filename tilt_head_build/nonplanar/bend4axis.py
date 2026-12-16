#!/usr/bin/env python3
"""
bend4axis.py - slice real models for the tilt head by bending them flat, slicing the flat
model in an ordinary slicer (Forca), and bending the G-code back.

    python bend4axis.py pipe-stl                     -> models/pipe_real.stl + models/pipe.bend.json
    python bend4axis.py flatten models/pipe_real.stl -> models/pipe_real.flat.stl
    (slice the .flat.stl in Forca with the object centred on the bend origin, export G-code)
    python bend4axis.py unflatten flat.gcode --bend models/pipe.bend.json -> flat_4axis.gcode
    python bend4axis.py check flat_4axis.gcode --flat models/pipe_real.flat.stl
    python bend4axis.py air flat_4axis.gcode          -> flat_4axis_AIR.gcode (cold, no E)
    python bend4axis.py bar                            -> models/elbow_curved.stl / .flat.stl / .bend.json
    python bend4axis.py selftest

Curved layers replaced chunking on 2026-12-12: a chunked elbow snapped at its seam, because
the outer walls must run unbroken through a bend. Here every layer is a full cross-section,
laid on the layer printed seconds before.

unflatten writes a '; bend4axis-rig' line (arm, tilt limit, Z speed, the bend itself) that check
and air read. Bed temperatures are Forca's (first layer from START_PRINT, later layers its M140)
unless --bed-temp forces them all (0 once the bed heater is retired). Forca's SET_PRESSURE_ADVANCE is carried over. check replays the file: extruded tips
against the flat model, machine limits, Z speed / time, and head poses (head_model.json, as in
chunk4axis check) against the bed and the plastic already printed (the model as real-space
voxels, each tagged with the layer that prints it).

How it works (milestone 1: a sweep along a centerline in the XZ plane)
  The bend is a centerline that starts on the bed at (x0, y0) heading straight up and is made
  of straight lines and arcs that turn toward +X or -X. Every real point P is written as
      P = C(s) + u * N(s) + v * Y
  where C(s) is the centerline point at arc length s, T(s) its tangent, N(s) the in-plane
  normal (+X at the start) and Y the bed's Y axis. The flat model is the same point at
      (x0 + u, y0 + v, s)
  so the curved layers "s = const" (planes square to the centerline) become flat layers. The
  slicer slices the flat model normally; unflatten maps each flat point back, holds the nozzle
  along T(s) (B = -angle of T from +Z), and scales extrusion by the local layer stretch
      J = 1 - u * kappa(s)          (kappa = signed curvature; J < 1 on the inside of a bend)
  Moves inside one flat layer stay straight in real space (the map is affine at fixed s), so
  only moves that change the flat Z (layer changes, z-hops) are split.

The internals carry the full 3D nozzle direction (T) so a turntable (C axis) can be added
later; today anything that would need the nozzle to lean in Y is refused.

Pure Python 3, no extra packages. Uses gen4axis.py (same folder) for the machine model and
the self-homing start / end.
"""

import argparse
import json
import math
import os
import re
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import gen4axis as g4  # noqa: E402


# ------------------------------------------------------------------- the bend
class SweepXZ:
    """Centerline in the plane y = y0: straight lines and arcs, starting at (x0, z=0) going +Z.
    alpha = tangent angle from +Z toward +X (radians)."""

    def __init__(self, spec):
        self.spec = spec
        self.x0, self.y0 = spec["origin"]
        self.segs = []
        s, x, z, a = 0.0, self.x0, 0.0, 0.0
        for seg in spec["segments"]:
            if "line" in seg:
                L = float(seg["line"])
                self.segs.append(dict(kind="line", s0=s, s1=s + L, x=x, z=z, a=a, k=0.0, R=0.0))
                x += L * math.sin(a)
                z += L * math.cos(a)
                s += L
            else:
                R = float(seg["arc"]["radius"])
                turn = math.radians(float(seg["arc"]["angle"]))   # + toward +X
                k = 1.0 if turn > 0 else -1.0
                kx, kz = x + k * R * math.cos(a), z - k * R * math.sin(a)   # centre = start + kR*N(a)
                self.segs.append(dict(kind="arc", s0=s, s1=s + R * abs(turn), x=x, z=z, a=a, k=k, R=R,
                                      kx=kx, kz=kz))
                a += turn
                cx, cz = self._arc_point(self.segs[-1], a)
                x, z = cx, cz
                s += R * abs(turn)
        self.length = s

    @staticmethod
    def _arc_point(g, a):
        # C = K - k R N(a),  N(a) = (cos a, -sin a)
        return g["kx"] - g["k"] * g["R"] * math.cos(a), g["kz"] + g["k"] * g["R"] * math.sin(a)

    def _seg_at(self, s):
        for g in self.segs:
            if s <= g["s1"] + 1e-9:
                return g
        return self.segs[-1]

    def _on_seg(self, g, s):
        """(cx, cz, alpha, kappa) for s inside segment g."""
        if g["kind"] == "line":
            d = s - g["s0"]
            return g["x"] + d * math.sin(g["a"]), g["z"] + d * math.cos(g["a"]), g["a"], 0.0
        a = g["a"] + g["k"] * (s - g["s0"]) / g["R"]
        cx, cz = self._arc_point(g, a)
        return cx, cz, a, g["k"] / g["R"]

    def station(self, s):
        """(cx, cz, alpha, kappa) at arc length s. Beyond either end the end tangent continues."""
        if s < 0:
            g = self.segs[0]
            cx, cz, a, _ = self._on_seg(g, 0.0)
            return cx + s * math.sin(a), cz + s * math.cos(a), a, 0.0
        if s > self.length:
            g = self.segs[-1]
            cx, cz, a, _ = self._on_seg(g, g["s1"])
            d = s - self.length
            return cx + d * math.sin(a), cz + d * math.cos(a), a, 0.0
        return self._on_seg(self._seg_at(s), s)

    def to_real(self, xf, yf, zf):
        """Flat point -> (real x, y, z, alpha, J)."""
        u, v = xf - self.x0, yf - self.y0
        cx, cz, a, kap = self.station(zf)
        return cx + u * math.cos(a), self.y0 + v, cz - u * math.sin(a), a, 1.0 - u * kap

    def to_flat(self, px, py, pz):
        """Real point -> flat (x, y, z). Picks the centerline point nearest to P among the
        segments whose square-to-the-centerline plane passes through P."""
        best = None
        n = len(self.segs)
        for i, g in enumerate(self.segs):
            lo_open, hi_open = i == 0, i == n - 1
            if g["kind"] == "line":
                tx, tz = math.sin(g["a"]), math.cos(g["a"])
                t = (px - g["x"]) * tx + (pz - g["z"]) * tz
                s = g["s0"] + t
                if (s < g["s0"] - 1e-6 and not lo_open) or (s > g["s1"] + 1e-6 and not hi_open):
                    continue
                cx, cz = g["x"] + t * tx, g["z"] + t * tz
                a = g["a"]
            else:
                k = g["k"]
                dx, dz = px - g["kx"], pz - g["kz"]
                a = math.atan2(k * dz, -k * dx)            # direction K->P = -k N(a)
                # bring a next to the segment's range
                while a < g["a"] - math.pi:
                    a += 2 * math.pi
                while a > g["a"] + math.pi:
                    a -= 2 * math.pi
                phi = k * (a - g["a"])
                s = g["s0"] + g["R"] * phi
                if s < g["s0"] - 1e-6 or s > g["s1"] + 1e-6:
                    continue
                cx, cz = self._arc_point(g, a)
            u = (px - cx) * math.cos(a) - (pz - cz) * math.sin(a)
            along = (px - cx) * math.sin(a) + (pz - cz) * math.cos(a)
            if abs(along) > 1e-3:      # not in this segment's plane (numerical guard)
                continue
            d = math.hypot(u, py - self.y0)
            if best is None or d < best[0]:
                best = (d, s, u)
        if best is None:
            raise ValueError(f"point ({px:.2f}, {py:.2f}, {pz:.2f}) is not square to any part of the centerline")
        _, s, u = best
        return self.x0 + u, py, s

    def min_bend_radius(self):
        rs = [g["R"] for g in self.segs if g["kind"] == "arc"]
        return min(rs) if rs else math.inf


class RoofX:
    """Roof layers (2026-12-13): every layer is a roof whose ridge runs along Y at x = x0. Flat
    point (x, y, h) -> real (x, y, z) with
        z = h - g(h) * rho(u),   u = x - x0,   rho(u) = sqrt(u^2 + r^2) - r   (|u| rounded at the ridge)
    g = tan(roof angle) ramps linearly from 0 at h <= h0 (flat layers on the bed) to `slope` at h >= h1.
    The nozzle is held square to the roof: alpha = atan(g * rho'(u)) (B = -alpha: left half B+, right
    half B-). Extrusion is scaled by the map's volume factor J = 1 - g'(h) * rho(u), so a model's volume
    is printed exactly; within one layer g is constant, so every layer is an exact (convex) roof and
    everything printed earlier lies below it. X and Y are unchanged."""

    curved_layers = True

    def __init__(self, spec):
        self.spec = spec
        self.x0, self.y0 = spec["origin"]
        self.r = float(spec.get("ridge_radius", 4.0))
        self.G = float(spec["slope"])
        self.h0, self.h1 = (float(v) for v in spec["ramp"])
        if not self.h1 > self.h0 >= 0:
            raise ValueError("roof ramp must be [h0, h1] with 0 <= h0 < h1")
        self.length = 0.0

    def g(self, h):
        if h <= self.h0:
            return 0.0
        if h >= self.h1:
            return self.G
        return self.G * (h - self.h0) / (self.h1 - self.h0)

    def dg(self, h):
        return self.G / (self.h1 - self.h0) if self.h0 < h < self.h1 else 0.0

    def rho(self, u):
        return math.sqrt(u * u + self.r * self.r) - self.r

    def drho(self, u):
        return u / math.sqrt(u * u + self.r * self.r)

    def to_real(self, xf, yf, zf):
        u = xf - self.x0
        g = self.g(zf)
        return (xf, yf, zf - g * self.rho(u), math.atan(g * self.drho(u)), 1.0 - self.dg(zf) * self.rho(u))

    def thick(self, xf, yf, zf):
        """Real layer thickness (square to the layer) per mm of flat layer height."""
        _, _, _, al, J = self.to_real(xf, yf, zf)
        return J * math.cos(al)

    def to_flat(self, px, py, pz):
        rho = self.rho(px - self.x0)
        cands = []
        if pz <= self.h0:
            cands.append(pz)
        h = pz + self.G * rho
        if h >= self.h1:
            cands.append(h)
        k = self.G * rho / (self.h1 - self.h0)
        if abs(1.0 - k) > 1e-12:            # k > 1: this column folds inside the ramp (caught as 2+ heights)
            h = (pz - k * self.h0) / (1.0 - k)
            if self.h0 < h < self.h1:
                cands.append(h)
        if len(cands) != 1:
            raise ValueError(f"point ({px:.2f}, {py:.2f}, {pz:.2f}) is {'folded' if cands else 'not reached'} "
                             f"by the roof map ({len(cands)} flat heights): lengthen the ramp")
        return px, py, cands[0]

    def min_bend_radius(self):
        return math.inf


def make_bend(spec):
    t = spec.get("type")
    if t == "sweep_xz":
        return SweepXZ(spec)
    if t == "roof_x":
        return RoofX(spec)
    raise ValueError(f"unknown bend type {t!r} (sweep_xz or roof_x)")


def load_bend(path):
    with open(path, encoding="utf-8") as fh:
        return make_bend(json.load(fh))


# ------------------------------------------------------------------- STL i/o
def read_stl(path):
    with open(path, "rb") as fh:
        data = fh.read()
    tris = []
    if len(data) >= 84:
        n = struct.unpack_from("<I", data, 80)[0]
        if 84 + 50 * n == len(data):
            for i in range(n):
                f = struct.unpack_from("<12f", data, 84 + 50 * i)
                tris.append((f[3:6], f[6:9], f[9:12]))
            return tris
    text = data.decode("ascii", "replace")
    vs = [tuple(float(x) for x in m.groups()) for m in
          re.finditer(r"vertex\s+(\S+)\s+(\S+)\s+(\S+)", text)]
    return [tuple(vs[i:i + 3]) for i in range(0, len(vs) - 2, 3)]


def write_stl(path, tris, name="bend4axis"):
    out = bytearray(name.encode()[:80].ljust(80, b" "))
    out += struct.pack("<I", len(tris))
    for a, b, c in tris:
        ux, uy, uz = b[0] - a[0], b[1] - a[1], b[2] - a[2]
        vx, vy, vz = c[0] - a[0], c[1] - a[1], c[2] - a[2]
        nx, ny, nz = uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx
        L = math.sqrt(nx * nx + ny * ny + nz * nz) or 1.0
        out += struct.pack("<12fH", nx / L, ny / L, nz / L, *a, *b, *c, 0)
    with open(path, "wb") as fh:
        fh.write(out)


def mesh_volume(tris):
    v = 0.0
    for a, b, c in tris:
        v += (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
              + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6.0
    return v


def subdivide(tris, max_edge):
    """Split triangles until every edge is at most max_edge (edge midpoints are shared, so a
    watertight mesh stays watertight)."""
    out = []
    stack = list(tris)
    while stack:
        a, b, c = stack.pop()
        e = [(math.dist(a, b), 0), (math.dist(b, c), 1), (math.dist(c, a), 2)]
        L, i = max(e)
        if L <= max_edge:
            out.append((a, b, c))
            continue
        # split the longest edge only (deterministic midpoint -> neighbours split identically)
        if i == 0:
            m = tuple((a[j] + b[j]) / 2 for j in range(3))
            stack += [(a, m, c), (m, b, c)]
        elif i == 1:
            m = tuple((b[j] + c[j]) / 2 for j in range(3))
            stack += [(a, b, m), (a, m, c)]
        else:
            m = tuple((c[j] + a[j]) / 2 for j in range(3))
            stack += [(a, b, m), (m, b, c)]
    return out


# ------------------------------------------------------------- test model
def pipe_spec(a):
    sgn = -1.0 if a.mirror else 1.0
    x0 = a.x - sgn * (2 * a.bend_radius + a.run) / 2.0
    return {
        "type": "sweep_xz",
        "origin": [x0, a.y],
        "segments": [
            {"line": a.leg1},
            {"arc": {"radius": a.bend_radius, "angle": 90.0 * sgn}},
            {"line": a.run},
            {"arc": {"radius": a.bend_radius, "angle": -90.0 * sgn}},
            {"line": a.leg2 + a.lip_out + a.lip_h},
        ],
        "note": "S pipe, same centerline as gen4axis.py pipe",
    }


def flat_pipe_mesh(a, x0, y0, length):
    """Straight tube in FLAT space (axis = Z at x0, y0), with the flared lip at the top."""
    r_in = a.radius - a.walls * a.line_w
    s5 = length - a.lip_out - a.lip_h

    def r_out(s):
        return a.radius if s <= s5 else a.radius + min(a.lip_out, s - s5)

    ss = [0.0]
    while ss[-1] + a.ds < length - 1e-9:
        ss.append(ss[-1] + a.ds)
    for extra in (s5, s5 + a.lip_out):
        if all(abs(extra - s) > 1e-6 for s in ss):
            ss.append(extra)
    ss.append(length)
    ss = sorted(set(round(s, 6) for s in ss))
    nt = a.n_theta
    th = [2 * math.pi * j / nt for j in range(nt)]

    def ring(r, z):
        return [(x0 + r * math.cos(t), y0 + r * math.sin(t), z) for t in th]

    outer = [ring(r_out(s), s) for s in ss]
    inner = [ring(r_in, s) for s in ss]
    tris = []
    for i in range(len(ss) - 1):
        for j in range(nt):
            k = (j + 1) % nt
            o0, o1, p0, p1 = outer[i][j], outer[i][k], outer[i + 1][j], outer[i + 1][k]
            tris += [(o0, o1, p1), (o0, p1, p0)]                 # outward
            i0, i1, q0, q1 = inner[i][j], inner[i][k], inner[i + 1][j], inner[i + 1][k]
            tris += [(i0, q1, i1), (i0, q0, q1)]                 # facing the bore
    for j in range(nt):                                          # bottom and top annulus
        k = (j + 1) % nt
        tris += [(outer[0][j], inner[0][j], inner[0][k]), (outer[0][j], inner[0][k], outer[0][k])]
        tris += [(outer[-1][j], outer[-1][k], inner[-1][k]), (outer[-1][j], inner[-1][k], inner[-1][j])]
    return tris


def cmd_pipe_stl(a):
    spec = pipe_spec(a)
    bend = SweepXZ(spec)
    flat = flat_pipe_mesh(a, bend.x0, bend.y0, bend.length)
    real = []
    for tri in flat:
        real.append(tuple(bend.to_real(*p)[:3] for p in tri))
    os.makedirs(os.path.dirname(a.out_stl), exist_ok=True)
    write_stl(a.out_stl, real, "pipe_real")
    with open(a.out_bend, "w", encoding="utf-8") as fh:
        json.dump(spec, fh, indent=2)
    print(f"wrote {a.out_stl} ({len(real)} triangles, volume {mesh_volume(real):.1f} mm3)")
    print(f"wrote {a.out_bend} (centerline {bend.length:.2f} mm)")


# ----------------------------------------------------------------- flatten
def cmd_flatten(a):
    bend = load_bend(a.bend)
    tris = read_stl(a.stl)
    vol_real = mesh_volume(tris)
    tris = subdivide(tris, a.max_edge)
    cache = {}

    def fl(p):
        key = (round(p[0], 6), round(p[1], 6), round(p[2], 6))
        if key not in cache:
            cache[key] = bend.to_flat(*p)
        return cache[key]

    flat = [tuple(fl(p) for p in tri) for tri in tris]
    us = [p[0] - bend.x0 for p in cache.values()]
    zs = [p[2] for p in cache.values()]
    R = bend.min_bend_radius()
    if max(abs(u) for u in us) >= R:
        raise ValueError(f"the model reaches {max(abs(u) for u in us):.1f} mm from the centerline, "
                         f"past the smallest bend radius {R}: it would fold over itself")
    if min(zs) < -1e-3:
        raise ValueError(f"part of the model maps below the bed (flat z {min(zs):.3f})")
    out = a.out or os.path.splitext(a.stl)[0] + ".flat.stl"
    write_stl(out, flat, "flat")
    print(f"wrote {out}: {len(flat)} triangles, flat height {max(zs):.2f} mm, "
          f"|u| up to {max(abs(u) for u in us):.2f} (bend radius {R})")
    print(f"  real volume {vol_real:.1f} mm3, flat volume {mesh_volume(flat):.1f} mm3")
    print(f"  In Forca, place the object so its flat X/Y origin sits at X{bend.x0:g} Y{bend.y0:g}"
          f" (for a centred part: the object's centre there), bottom on the bed, no rotation/scale.")


# --------------------------------------------------------------- unflatten
NUM = re.compile(r"([A-Z])(-?\d*\.?\d+)")
RIG_TAG = "; bend4axis-rig "


class FlatGcode:
    """The part of a slicer file between the first layer change and the end block."""

    def __init__(self, path):
        with open(path, encoding="utf-8", errors="replace") as fh:
            self.lines = fh.read().splitlines()
        self.temps = {}
        for ln in self.lines:
            m = re.match(r"\s*(M104|M109|M140|M190)\b.*?\bS(\d+)", ln)
            if m and int(m.group(2)) > 0:
                self.temps.setdefault(m.group(1), int(m.group(2)))
            m = re.match(r"\s*START_PRINT\b(.*)", ln)
            if m:
                for k, v in re.findall(r"(\w+)=([\d.]+)", m.group(1)):
                    self.temps.setdefault(k.upper(), float(v))
        first = next((i for i, ln in enumerate(self.lines) if ln.startswith(";LAYER_CHANGE")), None)
        if first is None:
            raise ValueError("no ';LAYER_CHANGE' found: export from Forca/OrcaSlicer with layer markers")
        end = len(self.lines)
        for i in range(first, len(self.lines)):
            ln = self.lines[i].strip()
            if ln.startswith("PRINT_END") or ln.startswith("; EXECUTABLE_BLOCK_END") or \
                    ln.startswith("; filament end gcode"):
                end = i
                break
        self.body = self.lines[first:end]
        # relative or absolute E: last M82/M83 before the body
        self.rel_e = True
        for ln in self.lines[:first]:
            if re.match(r"\s*M82\b", ln):
                self.rel_e = False
            elif re.match(r"\s*M83\b", ln):
                self.rel_e = True
        # flat position at the start of the body: last X/Y/Z before it
        self.start = [None, None, None]
        absolute = True
        for ln in self.lines[:first]:
            code = ln.split(";", 1)[0].strip()
            if re.match(r"G91\b", code):
                absolute = False
            elif re.match(r"G90\b", code):
                absolute = True
            elif re.match(r"G[01]\b", code) and absolute:
                for k, v in NUM.findall(code):
                    if k in "XYZ":
                        self.start["XYZ".index(k)] = float(v)


def make_g4_args(a, temps):
    ns = argparse.Namespace(
        arm=a.arm, arm_z=a.arm if a.arm_z is None else a.arm_z, max_tilt=a.max_tilt,
        nozzle_temp=int(a.nozzle_temp or temps.get("M109") or temps.get("M104") or
                        temps.get("EXTRUDER_TEMP") or 220),
        # Forca's START_PRINT BED_TEMP is the first-layer bed temperature; a later M140 is the other layers'
        bed_temp=int(a.bed_temp if a.bed_temp is not None else
                     (temps.get("BED_TEMP") or temps.get("M190") or temps.get("M140") or 60)),
        fan=a.fan, b_trim=0.0, purge=a.purge, flow=1.0, retract=a.retract,
        retract_speed=a.retract_speed, hop=a.hop, travel_speed=a.travel_speed, max_db=a.max_db)
    return ns


def parse_flat(fg):
    """First pass over a slicer body (also used by chunk4axis.py map).

    Returns (moves, fx): moves is a list of ("comment", text), ("raw", code) and
    ("move", (from_xyz, to_xyz, e_relative_or_None, f_mm_per_min_or_None)); fx holds the XY of
    every first-layer extrusion end (placement check). Refuses what the mapping cannot handle.
    """
    pos = list(fg.start)
    e_abs_last = 0.0
    moves = []          # (kind, data)
    fx = []
    first_z = None
    absolute = True
    for raw in fg.body:
        code = raw.split(";", 1)[0].strip()
        if not code:
            if raw.startswith(";TYPE:") or raw.startswith(";LAYER_CHANGE"):
                moves.append(("comment", raw.lstrip(";").strip()))
            continue
        word = code.split()[0].upper()
        if word in ("G2", "G3"):
            raise ValueError("arc moves (G2/G3) in the flat G-code: turn off 'Arc fitting' in Forca")
        if word in ("G10", "G11"):
            raise ValueError("firmware retraction (G10/G11) in the flat G-code: turn it off in Forca")
        if word == "G91":
            absolute = False
            continue
        if word == "G90":
            absolute = True
            continue
        if word == "M82":
            fg.rel_e = False
            continue
        if word == "M83":
            fg.rel_e = True
            continue
        if word == "G92":
            vals = dict(NUM.findall(code))
            if "E" in vals:
                e_abs_last = float(vals["E"])
            if any(k in vals for k in "XYZ"):
                raise ValueError("G92 on X/Y/Z inside the flat G-code is not supported")
            continue
        if word in ("G0", "G1"):
            if not absolute:
                vals = dict(NUM.findall(code))
                if any(k in vals for k in "XYZ"):
                    raise ValueError("relative XYZ moves (G91) in the flat G-code are not supported")
            vals = {k: float(v) for k, v in NUM.findall(code)}
            new = list(pos)
            for i, k in enumerate("XYZ"):
                if k in vals:
                    new[i] = vals[k]
            e = None
            if "E" in vals:
                if fg.rel_e:
                    e = vals["E"]
                else:
                    e = vals["E"] - e_abs_last
                    e_abs_last = vals["E"]
            f = vals.get("F")
            moves.append(("move", (tuple(pos), tuple(new), e, f)))
            if e and e > 0 and None not in new:
                if first_z is None:
                    first_z = new[2]
                if abs(new[2] - first_z) < 1e-6:
                    fx.append((new[0], new[1]))
            pos = new
            continue
        if word.startswith("EXCLUDE_OBJECT") or word in ("M73", "M117", "SET_PRINT_STATS_INFO", "M106", "M107",
                                                          "M204", "SET_VELOCITY_LIMIT", "G4", "M400"):
            if word in ("M106", "M107", "M204", "SET_VELOCITY_LIMIT", "G4", "M400"):
                moves.append(("raw", code))
            continue
        if word in ("M104", "M109", "M140", "M190"):
            moves.append(("raw", code))
            continue
        raise ValueError(f"unsupported command in the flat G-code: {code!r}")
    if not fx:
        raise ValueError("no extrusion on the first layer")
    return moves, fx


def split_params(bend, p_from, p_to, max_db, max_dz):
    """Fractions t (0 < t <= 1, last = 1) at which to cut a flat move so that B changes at most
    max_db per piece and flat Z at most max_dz.
    Sweep: in-layer moves stay whole (the map is affine at fixed s); layer changes are cut evenly,
    as before 2026-12-13. Roof: the layer itself curves at the ridge, so cut adaptively along the move."""
    dz = abs(p_to[2] - p_from[2])
    if not getattr(bend, "curved_layers", False):
        if dz <= 1e-9:
            return [1.0]
        a0 = bend.to_real(*p_from)[3]
        a1 = bend.to_real(*p_to)[3]
        n = max(1, math.ceil(math.degrees(abs(a1 - a0)) / max_db - 1e-9), math.ceil(dz / max_dz - 1e-9))
        return [i / n for i in range(1, n + 1)]
    L = math.dist(p_from, p_to)
    m = max(1, math.ceil(L / 0.1))
    al = [math.degrees(bend.to_real(*(p_from[j] + (p_to[j] - p_from[j]) * (i / m) for j in range(3)))[3])
          for i in range(m + 1)]
    cuts, a_cut, z_cut = [], al[0], 0.0
    for i in range(1, m + 1):
        t = i / m
        if i == m:
            cuts.append(1.0)
        elif abs(al[i + 1] - a_cut) > max_db or (t + 1.0 / m - z_cut) * dz > max_dz:
            cuts.append(t)
            a_cut, z_cut = al[i], t
    return cuts


def cmd_unflatten(a):
    bend = load_bend(a.bend)
    fg = FlatGcode(a.gcode)
    ga = make_g4_args(a, fg.temps)
    m = g4.Machine(ga.arm, ga.max_tilt, arm_z=ga.arm_z)
    w = g4.Writer(m, ga)
    # Forca sends the filament's pressure advance in its start block, which unflatten replaces
    pa = next((ln.split(";", 1)[0].strip() for ln in fg.lines if ln.startswith("SET_PRESSURE_ADVANCE")), None)

    # ---- first pass: flat moves, first-layer extents (placement check), E mode
    moves, fx = parse_flat(fg)
    # Filament shrink compensation: Forca scales the plate's X/Y by 100/shrink% about X0 Y0, which
    # also moves the part off the bend origin (12-12: 99.725% put a part at X150 at X150.41). Plastic
    # shrinks within a layer, so keep Forca's in-layer scale but move it back onto the centerline:
    # flat X/Y - (k - 1) * origin  (= the design scaled by k about the bend origin).
    shrink = next((float(m_.group(1)) for ln in fg.lines
                   for m_ in [re.match(r";\s*filament_shrink\s*=\s*([\d.]+)%", ln)] if m_), 100.0)
    k_xy = 100.0 / shrink
    # 12-13: that shift only happens when the part was placed before the scaling (the 12-12 elbow);
    # placed through Forca's AI transform the scaled part already sits on X150 Y150. Use the case
    # the first layer shows: no shift, or (k - 1) * origin, whichever lands nearer the bend origin.
    if abs(k_xy - 1.0) > 1e-9:
        ox, oy = (k_xy - 1.0) * bend.x0, (k_xy - 1.0) * bend.y0
        rcx = (min(p[0] for p in fx) + max(p[0] for p in fx)) / 2
        rcy = (min(p[1] for p in fx) + max(p[1] for p in fx)) / 2
        if math.hypot(rcx - bend.x0, rcy - bend.y0) <= math.hypot(rcx - ox - bend.x0, rcy - oy - bend.y0):
            ox = oy = 0.0

        def unshift(p):
            return (None if p[0] is None else p[0] - ox, None if p[1] is None else p[1] - oy, p[2])
        moves = [(k_, (unshift(d_[0]), unshift(d_[1]), d_[2], d_[3]) if k_ == "move" else d_) for k_, d_ in moves]
        fx = [(x_ - ox, y_ - oy) for x_, y_ in fx]
    cx = (min(p[0] for p in fx) + max(p[0] for p in fx)) / 2
    cy = (min(p[1] for p in fx) + max(p[1] for p in fx)) / 2
    if a.check_center:
        off = math.hypot(cx - bend.x0, cy - bend.y0)
        if off > a.center_tol:
            raise ValueError(
                f"first layer is centred at X{cx:.2f} Y{cy:.2f}, not on the bend origin X{bend.x0:g} Y{bend.y0:g} "
                f"({off:.2f} mm off). Move the object in Forca (or pass --no-center-check for an "
                f"off-centre part).")

    # ---- second pass: emit
    stats = dict(j_min=9, j_max=0, h_min=9, h_max=0, n=0)
    # 2026-12-16: purge blob + prime line 12 mm in front of the first layer (brim included), not at a
    # fixed origin - 30: the headphone stand's 92 mm base covered the old spot and printed over the blob.
    py = min(bend.y0 - 30.0, min(p[1] for p in fx) - 12.0)
    start_prime = (bend.x0 - 30.0, py)
    g4.write_start(w, ga, start_prime, (bend.x0 + 30.0, py),
                   f"bend4axis unflatten {os.path.basename(a.gcode)}")
    if pa:
        w.emit(pa + " ; from the flat file")
    # the slicer's own fan / temperature commands follow in the body
    w.emit("; ---- body (flat G-code from " + os.path.basename(a.gcode) + " mapped through the bend)")
    # Go straight from the prime line to where the first extrusion starts. The slicer's own XYZ
    # moves before that (from wherever its start block left the head) are dropped; its E-only
    # retract / unretract pairs and fan / temperature lines before it are kept.
    i_first = next(i for i, (k, d) in enumerate(moves)
                   if k == "move" and d[2] and d[2] > 0 and None not in d[0])
    p0 = bend.to_real(*moves[i_first][1][0])
    w.travel_to((p0[0], p0[1], p0[2], -math.degrees(p0[3])))
    w.do_unretract()
    moves = [(k, d) for i, (k, d) in enumerate(moves)
             if i >= i_first or k != "move" or
             (d[2] is not None and all(abs(d[0][j] - d[1][j]) < 1e-9 for j in range(3) if d[0][j] is not None))]
    cur_f = None
    trace = []
    prev_layer_z = None
    layer_h = None
    for kind, d in moves:
        if kind == "comment":
            w.comment(d)
            continue
        if kind == "raw":
            if a.bed_temp is not None and d.split()[0] in ("M140", "M190"):
                d = f"{d.split()[0]} S{ga.bed_temp}"     # --bed-temp given: it overrides Forca's later-layer temp
            w.emit(d)
            continue
        p_from, p_to, e, f = d
        if f is not None:
            cur_f = f
        if e is not None and all(p_from[j] == p_to[j] for j in range(3)):
            # E only (retract / unretract): passed through unscaled
            w.emit(f"G1 E{e:.5f}" + (f" F{cur_f:.0f}" if cur_f else ""))
            continue
        if None in p_from or None in p_to:
            raise ValueError("a move before the flat Z is known reached the body")
        # layer height of the flat layer this move prints on
        if p_to[2] != prev_layer_z and e and e > 0:
            if prev_layer_z is not None and p_to[2] > prev_layer_z:
                layer_h = p_to[2] - prev_layer_z
            elif prev_layer_z is None:
                layer_h = p_to[2]
            prev_layer_z = p_to[2]
        dz = abs(p_to[2] - p_from[2])
        ts = split_params(bend, p_from, p_to, ga.max_db, a.max_dz)
        n = len(ts)
        last = p_from
        prev_t = 0.0
        last_f = None
        for i, t in enumerate(ts, 1):
            q = tuple(p_from[j] + (p_to[j] - p_from[j]) * t for j in range(3))
            mid = tuple((last[j] + q[j]) / 2 for j in range(3))
            rx, ry, rz, al, _ = bend.to_real(*q)
            b = -math.degrees(al)
            ee = None
            if e is not None:
                J = bend.to_real(*mid)[4]
                ee = e * (t - prev_t) * J
                if e > 0:
                    th = bend.thick(*mid) if hasattr(bend, "thick") else J
                    stats["j_min"] = min(stats["j_min"], J)
                    stats["j_max"] = max(stats["j_max"], J)
                    if layer_h:
                        stats["h_min"] = min(stats["h_min"], layer_h * th)
                        stats["h_max"] = max(stats["h_max"], layer_h * th)
                    stats["n"] += 1
                    w.e_total += ee
            # 2026-12-13: cap the tilt rate (roof layers swing B at every ridge crossing). Slow the
            # feed for this piece if B would turn faster than --max-b-speed deg/s.
            f_piece = cur_f
            if cur_f and a.max_b_speed > 0:
                lx, ly, lz, lal, _ = bend.to_real(*last)
                cx_ = m.carriage(lx, ly, lz, -math.degrees(lal))
                cy_ = m.carriage(rx, ry, rz, b)
                L = math.dist(cx_, cy_)
                db = abs(b + math.degrees(lal))
                if db > 1e-9:
                    f_cap = 60.0 * a.max_b_speed * L / db if L > 1e-9 else None
                    if f_cap is not None and f_cap < cur_f:
                        f_piece = max(f_cap, 30.0)
                        stats["b_slowed"] = stats.get("b_slowed", 0) + 1
            emit_f = f_piece if (i == 1 or f_piece != last_f) else None
            w._g1((rx, ry, rz, b), e=ee, f=emit_f)
            last_f = f_piece
            prev_t = t
            if e is not None and e > 0:
                if not trace:
                    lx, ly, lz, lal, _ = bend.to_real(*last)
                    trace.append((lx, ly, lz, -math.degrees(lal)))
                trace.append((rx, ry, rz, b))
                w.max_z = max(w.max_z, rz)
            elif trace:
                w.paths.append(("np_top", trace))
                trace = []
            last = q
        w.pos = tuple(bend.to_real(*p_to)[:3]) + (-math.degrees(bend.to_real(*p_to)[3]),)
    if trace:
        w.paths.append(("np_top", trace))
    w.retracted = False
    if a.max_b_speed > 0:   # the end move swings B back to 0: ~0.8 mm of carriage travel per degree
        w.travel_f = min(w.travel_f, 60.0 * a.max_b_speed * ga.arm * math.radians(1.0) * 0.98)
    g4.write_end(w, ga)

    if stats["h_min"] < a.min_layer_h or stats["h_max"] > a.max_layer_h:
        raise ValueError(f"real layers run {stats['h_min']:.3f}..{stats['h_max']:.3f} mm, outside "
                         f"{a.min_layer_h}..{a.max_layer_h}: change the flat layer height in Forca")
    out = a.out or os.path.splitext(a.gcode)[0] + "_4axis.gcode"
    rig = {"arm": ga.arm, "arm_z": ga.arm_z, "max_tilt": ga.max_tilt, "max_z_speed": a.max_z_speed,
           "max_b_speed": a.max_b_speed, "bend": bend.spec}
    header = [
        f"; bend4axis unflatten: {os.path.basename(a.gcode)} through {os.path.basename(a.bend)}",
        RIG_TAG + json.dumps(rig, separators=(",", ":")),
        f"; real layers {stats['h_min']:.3f}..{stats['h_max']:.3f} mm (stretch J {stats['j_min']:.3f}.."
        f"{stats['j_max']:.3f}), first layer centred X{cx:.2f} Y{cy:.2f}",
        f"; filament {w.e_total:.1f} mm (~{w.e_total * g4.FIL_AREA * 1.24 / 1000:.2f} g PLA), "
        f"max |B| {w.max_b:.2f} deg, {len(w.out)} lines",
        f"; arm {ga.arm} mm, nozzle {ga.nozzle_temp} C, bed {ga.bed_temp} C; extrusion = Forca's E x J (no extra flow factor)",
        f"; filament shrink {shrink:g}%: Forca's X/Y scale {k_xy:.6f} kept, re-centred on the bend origin",
        f"; tilt rate capped at {a.max_b_speed:g} deg/s: {stats.get('b_slowed', 0)} pieces slowed",
    ]
    with open(out, "w", encoding="utf-8", newline="\n") as fh:
        fh.write("\n".join(header + w.out) + "\n")
    if not a.no_svg:
        g4.write_svg(os.path.splitext(out)[0] + ".svg", w, ga.arm, 1.0)
    print(f"wrote {out}")
    for h in header[1:]:
        print("  " + h[2:])


# ------------------------------------------------------------------- check
def rig_from_lines(lines):
    for ln in lines[:20]:
        if ln.startswith(RIG_TAG):
            return json.loads(ln[len(RIG_TAG):])
    return None


class RealGrid:
    """The model in real space as voxels (cube `step`), each holding its flat z: the layer that
    prints it. A head point hits plastic when its voxel exists and that layer is already printed."""

    def __init__(self, bend, flat_tris, step=0.5):
        import chunkmesh as cm
        self.step = step
        self.solid = cm.ColumnSolid(flat_tris, min(step, 0.5))
        fb = self.solid.bbox
        # real bounding box: the flat box's edges mapped through the bend, every 0.5 mm of flat z
        pts = []
        zs = [fb[4] + (fb[5] - fb[4]) * i / max(1, math.ceil((fb[5] - fb[4]) / 0.5))
              for i in range(max(1, math.ceil((fb[5] - fb[4]) / 0.5)) + 1)]
        for z in zs:
            for x in (fb[0], fb[1]) + ((bend.x0,) if fb[0] < bend.x0 < fb[1] else ()):
                for y in (fb[2], fb[3]):
                    pts.append(bend.to_real(x, y, z)[:3])
        self.lo = [min(p[i] for p in pts) - step for i in range(3)]
        self.hi = [max(p[i] for p in pts) + step for i in range(3)]
        n = [math.ceil((self.hi[i] - self.lo[i]) / step) for i in range(3)]
        self.cells = {}
        for i in range(n[0]):
            px = self.lo[0] + (i + 0.5) * step
            for k in range(n[2]):
                pz = self.lo[2] + (k + 0.5) * step
                for j in range(n[1]):
                    py = self.lo[1] + (j + 0.5) * step
                    f = self.flat_of((px, py, pz), bend)
                    if f is not None and self.solid.inside(f):
                        self.cells[(i, j, k)] = f[2]

    @staticmethod
    def flat_of(p, bend):
        """Flat point of a real point, or None where the bend does not map it one to one."""
        try:
            f = bend.to_flat(*p)
        except ValueError:
            return None
        r = bend.to_real(*f)
        if abs(r[0] - p[0]) + abs(r[1] - p[1]) + abs(r[2] - p[2]) > 1e-3:
            return None
        return f

    def layer_at(self, p):
        """Flat z of the plastic at real point p, or None if p is not in the model."""
        if not (self.lo[0] <= p[0] < self.hi[0] and self.lo[1] <= p[1] < self.hi[1] and self.lo[2] <= p[2] < self.hi[2]):
            return None
        return self.cells.get((int((p[0] - self.lo[0]) / self.step), int((p[1] - self.lo[1]) / self.step),
                               int((p[2] - self.lo[2]) / self.step)))


class BendChecker:
    """Replays a 4-axis file: extruded tips against the model (in flat space), machine limits,
    Z speed / time, and head poses (head_model.json, same as chunk4axis check) against the bed and
    the plastic printed so far."""

    DIRS = [(dx, dy, dz) for dx in (-1, 0, 1) for dy in (-1, 0, 1) for dz in (-1, 0, 1) if (dx, dy, dz) != (0, 0, 0)]

    def __init__(self, a, lines):
        import chunk4axis as c4                     # here, not at the top: chunk4axis imports this file
        self.a = a
        rig = rig_from_lines(lines)
        if rig is None and not a.bend:
            raise ValueError("no '; bend4axis-rig' line in the file: pass --bend (and --arm) for an older file")
        self.rig = rig or {"arm": a.arm, "arm_z": a.arm, "max_tilt": 90.0, "max_z_speed": 15.0}
        self.bend = load_bend(a.bend) if a.bend else make_bend(rig["bend"])
        self.max_b_speed = self.rig.get("max_b_speed", 0.0)
        if a.max_z_speed is None:
            a.max_z_speed = self.rig["max_z_speed"]
        self.m = g4.Machine(self.rig["arm"], self.rig["max_tilt"], arm_z=self.rig["arm_z"])
        self.grid = RealGrid(self.bend, read_stl(a.flat), a.grid_step) if a.flat else None
        self.head = c4.Head(a.head, a.margin) if self.grid else None
        self.assume_all_printed = False             # selftest control: every voxel counts as printed

    def pose_hits(self, X, Y, Z, B, printed_z):
        arm_z = self.m.arm_z
        th = math.radians(-B)
        c_, s_ = math.cos(th), math.sin(th)
        g = self.grid
        bedx, bedy = self.head.bed["x"], self.head.bed["y"]
        hits = []
        for part in self.head.parts:
            def to_m(u, y, w):
                if part["tilt"]:
                    u, w = u * c_ + w * s_, -u * s_ + w * c_
                return (u if part["xworld"] else X + u, Y + y, Z + arm_z + w)

            if part["xworld"]:
                cm_ = [to_m(x, y, w) for x in part["xworld"] for (_, y, w) in part["corners"]]
            else:
                cm_ = [to_m(*q) for q in part["corners"]]
            lo = [min(p[i] for p in cm_) for i in range(3)]
            hi = [max(p[i] for p in cm_) for i in range(3)]
            near_bed = lo[2] < 0.0
            near_part = printed_z is not None and all(hi[i] >= g.lo[i] and lo[i] <= g.hi[i] for i in range(3))
            if not (near_bed or near_part):
                continue
            if part["xworld"]:
                x0, x1 = part["xworld"]
                if near_part and not near_bed:
                    x0, x1 = max(x0, g.lo[0]), min(x1, g.hi[0])
                nx = max(1, math.ceil((x1 - x0) / 2.0))
                samples = [(x0 + (x1 - x0) * i / nx, y, w) for i in range(nx + 1) for (y, w) in part["yz"]]
            else:
                samples = part["samples"]
            hit = None
            for q in samples:
                m = to_m(*q)
                if near_bed and m[2] < -0.05 and bedx[0] <= m[0] <= bedx[1] and bedy[0] <= m[1] <= bedy[1]:
                    hit = "bed"
                    break
                if near_part:
                    fz = g.layer_at(m)
                    if fz is not None and (self.assume_all_printed or fz <= printed_z + 1e-6):
                        hit = "the part"
                        break
            if hit:
                hits.append((part["name"], hit))
        return hits

    def tip_outside(self, tip):
        """Distance class (mm) of an extruded tip from the model, 0 if inside."""
        sol, bend = self.grid.solid, self.bend
        f = RealGrid.flat_of(tip, bend)
        if f is not None and sol.inside(f):
            return 0.0, f
        for r in (0.25, 0.5, 1.0, 2.0, 4.0):
            for d in self.DIRS:
                L = math.sqrt(d[0] ** 2 + d[1] ** 2 + d[2] ** 2)
                q = RealGrid.flat_of((tip[0] + r * d[0] / L, tip[1] + r * d[1] / L, tip[2] + r * d[2] / L), bend)
                if q is not None and sol.inside(q):
                    return r, f
        return 99.0, f

    def run(self, lines):
        a, m, bend = self.a, self.m, self.bend
        arm, arm_z = m.arm, m.arm_z
        pos, b, f = [None, None, None], 0.0, None
        printed_z, first_z = None, None
        self.events, self.limit_bad = {}, []
        self.n_pose = self.n_tip = self.n_out = self.n_brim = 0
        self.worst, self.worst_line, self.worst_b = 0.0, None, 0.0
        seconds, max_vz, b_rng, e_total = 0.0, 0.0, [0.0, 0.0], 0.0
        kind = ""
        for ln_no, ln in enumerate(lines, 1):
            if ln.startswith("; TYPE:"):
                kind = ln[7:].strip()                   # unflatten keeps Forca's ;TYPE: markers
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
            vals = {k: float(v) for k, v in NUM.findall(code)}
            new = list(pos)
            for i, ax in enumerate("XYZ"):
                if ax in vals:
                    new[i] = vals[ax]
            nb = vals.get("B", b)
            f = vals.get("F", f)
            e = vals.get("E")
            if None in pos or None in new:
                pos, b = new, nb
                continue
            d = math.dist(pos, new)
            dz = abs(new[2] - pos[2])
            if f:
                if d > 1e-9:
                    max_vz = max(max_vz, f / 60.0 * dz / d)
                    seconds += max(d / (f / 60.0), dz / a.max_z_speed if a.max_z_speed > 0 else 0.0,
                                   abs(nb - b) / self.max_b_speed if self.max_b_speed > 0 else 0.0)
                elif abs(nb - b) > 1e-9:
                    seconds += abs(nb - b) / (f / 60.0)
            for i, ax in enumerate("XYZ"):
                lo_, hi_ = m.lims[ax]
                if not lo_ - 1e-6 <= new[i] <= hi_ + 1e-6:
                    self.limit_bad.append(f"line {ln_no}: {ax}{new[i]:.3f} outside {lo_}..{hi_}")
            if abs(nb) > m.max_tilt + 1e-6:
                self.limit_bad.append(f"line {ln_no}: B{nb:.3f} past {m.max_tilt}")
            b_rng = [min(b_rng[0], nb), max(b_rng[1], nb)]
            r = math.radians(nb)
            tip = (new[0] + arm * math.sin(r), new[1], new[2] + arm_z * (1 - math.cos(r)))
            if e is not None and e > 0 and d > 1e-9:
                e_total += e
                if self.grid:
                    self.n_tip += 1
                    dist, fl = self.tip_outside(tip)
                    if first_z is None and fl is not None:
                        first_z = fl[2]
                    if dist == 0.0:
                        printed_z = fl[2] if printed_z is None else max(printed_z, fl[2])
                        al = bend.to_real(*fl)[3]
                        self.worst_b = max(self.worst_b, abs(nb + math.degrees(al)))
                    elif kind in ("Skirt", "Brim") or (fl is not None and first_z is not None and fl[2] <= first_z + 0.05):
                        self.n_brim += 1            # prime line, Forca's skirt (can be 2+ layers tall), brim
                    elif dist > a.tip_tol:
                        self.n_out += 1
                        if dist > self.worst:
                            self.worst, self.worst_line = dist, ln_no
            if self.grid:
                t0 = (pos[0] + arm * math.sin(math.radians(b)), pos[1], pos[2] + arm_z * (1 - math.cos(math.radians(b))))
                n = max(1, math.ceil(math.dist(t0, tip) / a.pose_step), math.ceil(abs(nb - b)))
                for i in range(1, n + 1):
                    s = i / n
                    hits = self.pose_hits(pos[0] + (new[0] - pos[0]) * s, pos[1] + (new[1] - pos[1]) * s,
                                          pos[2] + (new[2] - pos[2]) * s, b + (nb - b) * s, printed_z)
                    self.n_pose += 1
                    for key in hits:
                        ev = self.events.setdefault(key, [])
                        if ev and self.n_pose - ev[-1][3] <= 300:
                            ev[-1][1], ev[-1][3] = ln_no, self.n_pose
                            ev[-1][2] += 1
                        else:
                            ev.append([ln_no, ln_no, 1, self.n_pose])
            pos, b = new, nb
        self.seconds, self.max_vz, self.b_rng, self.e_total = seconds, max_vz, b_rng, e_total

    def report(self):
        a, out, ok = self.a, [], True
        out.append(f"arm {self.m.arm} / arm_z {self.m.arm_z}; B {self.b_rng[0]:+.1f}..{self.b_rng[1]:+.1f}; "
                   f"fastest Z in the file {self.max_vz:.2f} mm/s (cap {a.max_z_speed:g}, Klipper slows faster moves); "
                   f"time ~{self.seconds / 3600:.2f} h with the Z cap, no acceleration")
        out.append(f"extruded {self.e_total:.1f} mm of filament (~{self.e_total * g4.FIL_AREA * 1.24 / 1000:.2f} g PLA)")
        if self.limit_bad:
            ok = False
            out.append(f"MACHINE LIMITS: {len(self.limit_bad)} problems, first: {self.limit_bad[0]}")
        if not self.grid:
            out.append("no --flat model given: tips and head collisions NOT checked")
            return ok, out
        line = (f"{self.n_tip} extrusions: {self.n_out} more than {a.tip_tol:g} mm outside the model; "
                f"{self.n_brim} prime line / skirt / brim points outside it (expected); "
                f"nozzle vs layer normal worst {self.worst_b:.3f} deg")
        if self.n_out:
            ok = False
            line += f" (worst {'> 4' if self.worst > 4 else self.worst} mm, line {self.worst_line})"
        out.append(line)
        if self.events:
            ok = False
            out.append(f"COLLISIONS ({self.n_pose} head poses checked):")
            for (part, what), evs in sorted(self.events.items(), key=lambda kv: kv[1][0][0]):
                for first, last, n, _ in evs[:5]:
                    out.append(f"  {part} <-> {what}: lines {first}..{last} ({n} poses)")
                if len(evs) > 5:
                    out.append(f"  {part} <-> {what}: {len(evs) - 5} more stretches")
        else:
            out.append(f"no collisions ({self.n_pose} head poses checked against the bed and the plastic printed so far)")
        out.append("A clear result is only as good as head_model.json (rough, not measured): air-run before printing.")
        return ok, out


def cmd_check(a):
    with open(a.gcode, encoding="utf-8", errors="replace") as fh:
        lines = fh.read().splitlines()
    chk = BendChecker(a, lines)
    chk.run(lines)
    ok, rep = chk.report()
    print(("CHECK PASSED" if ok else "CHECK FAILED") + f": {os.path.basename(a.gcode)}")
    for r in rep:
        print("  " + r)
    return 0 if ok else 1


def cmd_air(a):
    import chunk4axis as c4
    with open(a.gcode, encoding="utf-8", errors="replace") as fh:
        lines = fh.read().splitlines()
    if rig_from_lines(lines) is None:
        raise ValueError("not a bend4axis unflatten file (no '; bend4axis-rig' line)")
    out = a.output or os.path.splitext(a.gcode)[0] + "_AIR.gcode"
    with open(out, "w", encoding="utf-8", newline="\n") as fh:
        fh.write("\n".join(c4.air_lines(lines)) + "\n")
    print(f"wrote {out}: E removed, nozzle never heated, motion and feed rates as in the source")
    return 0


# ------------------------------------------------------------- curved bar
def bar_spec(a):
    return {"type": "sweep_xz", "origin": [a.x, a.y],
            "segments": [{"line": a.base}, {"arc": {"radius": a.bend_radius, "angle": a.angle}},
                         {"line": a.arm_len}],
            "note": f"square bar {a.side} mm: {a.base} straight, {a.angle} deg bend r{a.bend_radius}, {a.arm_len} arm"}


def flat_box(x0, y0, side, length, dz=0.5):
    """Square bar along flat Z, centred on (x0, y0), side faces split every dz so the real copy bends smoothly."""
    h = side / 2.0
    n = max(1, math.ceil(length / dz))
    zs = [length * i / n for i in range(n + 1)]
    corners = [(x0 - h, y0 - h), (x0 + h, y0 - h), (x0 + h, y0 + h), (x0 - h, y0 + h)]
    tris = []
    for i in range(n):
        for c in range(4):
            (ax, ay), (bx, by) = corners[c], corners[(c + 1) % 4]
            p0, p1 = (ax, ay, zs[i]), (bx, by, zs[i])
            q0, q1 = (ax, ay, zs[i + 1]), (bx, by, zs[i + 1])
            tris += [(p0, p1, q1), (p0, q1, q0)]
    b = [(x, y, 0.0) for x, y in corners]
    t = [(x, y, length) for x, y in corners]
    tris += [(b[0], b[2], b[1]), (b[0], b[3], b[2]), (t[0], t[1], t[2]), (t[0], t[2], t[3])]
    return tris


def cmd_bar(a):
    if a.side / 2.0 >= a.bend_radius:
        raise ValueError(f"side {a.side} needs a bend radius over {a.side / 2:g} (the inside would fold)")
    spec = bar_spec(a)
    bend = SweepXZ(spec)
    flat = flat_box(bend.x0, bend.y0, a.side, bend.length)
    real = [tuple(bend.to_real(*p)[:3] for p in t) for t in flat]
    base = os.path.join(a.out_dir, a.name)
    os.makedirs(a.out_dir, exist_ok=True)
    write_stl(base + ".stl", real, a.name)
    write_stl(base + ".flat.stl", flat, a.name + "_flat")
    with open(base + ".bend.json", "w", encoding="utf-8") as fh:
        json.dump(spec, fh, indent=2)
    k = a.side / 2.0 / a.bend_radius
    print(f"wrote {base}.stl (real, {mesh_volume(real):.0f} mm3), {base}.flat.stl (straight bar {bend.length:.2f} tall), "
          f"{base}.bend.json")
    print(f"  layer stretch J {1 - k:.2f}..{1 + k:.2f}: a flat layer h prints {1 - k:.2f}h on the inside of the bend, "
          f"{1 + k:.2f}h on the outside")
    print(f"  In Forca: put {a.name}.flat.stl centred at X{bend.x0:g} Y{bend.y0:g}, arc fitting off.")


# ------------------------------------------------------------- roof tee
def ear_clip(poly):
    """Triangles (index triples) of a simple CCW polygon."""
    idx = list(range(len(poly)))
    tris = []

    def cross(o, a, b):
        return (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])

    guard = 0
    while len(idx) > 3 and guard < 10000:
        guard += 1
        for k in range(len(idx)):
            i0, i1, i2 = idx[k - 1], idx[k], idx[(k + 1) % len(idx)]
            a, b, c = poly[i0], poly[i1], poly[i2]
            if cross(a, b, c) <= 1e-12:
                continue
            if any(cross(a, b, poly[j]) >= 0 and cross(b, c, poly[j]) >= 0 and cross(c, a, poly[j]) >= 0
                   for j in idx if j not in (i0, i1, i2)):
                continue
            tris.append((i0, i1, i2))
            idx.pop(k)
            break
        else:
            raise ValueError("ear clipping failed (polygon not simple / not CCW)")
    tris.append(tuple(idx))
    return tris


def prism_y(poly, y0, depth):
    """Closed mesh: CCW polygon in (x, z) extruded along Y, centred on y0."""
    ya, yb = y0 - depth / 2.0, y0 + depth / 2.0
    tris = []
    for i0, i1, i2 in ear_clip(poly):
        a, b, c = poly[i0], poly[i1], poly[i2]
        # (x, z) CCW seen from -Y: the -Y cap faces -Y with this order, the +Y cap reversed
        tris.append(((a[0], ya, a[1]), (b[0], ya, b[1]), (c[0], ya, c[1])))
        tris.append(((a[0], yb, a[1]), (c[0], yb, c[1]), (b[0], yb, b[1])))
    n = len(poly)
    for i in range(n):
        p, q = poly[i], poly[(i + 1) % n]
        tris += [((p[0], ya, p[1]), (q[0], yb, q[1]), (q[0], ya, q[1])),
                 ((p[0], ya, p[1]), (p[0], yb, p[1]), (q[0], yb, q[1]))]
    if mesh_volume(tris) < 0:
        tris = [(a_, c_, b_) for a_, b_, c_ in tris]
    return tris


def tee_profile(a):
    """(x, z) outline of the roof test tee, CCW: foot, post, two arms leaving the post faces at
    +rise deg, post top above the arms."""
    x0, hw = a.x, a.post / 2.0
    tr = math.tan(math.radians(a.rise))
    z1 = a.arm_z                       # arm underside at the post face
    z2 = z1 + a.arm_t / math.cos(math.radians(a.rise))
    L = a.arm_len
    right = [(x0 + hw, a.foot_h), (x0 + hw, z1), (x0 + hw + L, z1 + L * tr), (x0 + hw + L, z2 + L * tr),
             (x0 + hw, z2), (x0 + hw, a.top)]
    left = [(2 * x0 - x, z) for x, z in reversed(right)]
    return [(x0 - a.foot / 2, 0.0), (x0 + a.foot / 2, 0.0), (x0 + a.foot / 2, a.foot_h)] + right + left + \
        [(x0 - a.foot / 2, a.foot_h)]


def cmd_roof_tee(a):
    spec = {"type": "roof_x", "origin": [a.x, a.y], "ridge_radius": a.ridge_radius, "slope": math.tan(math.radians(a.roof)),
            "ramp": [a.ramp[0], a.ramp[1]],
            "note": f"roof layers {a.roof} deg, ramp {a.ramp[0]}..{a.ramp[1]} (flat h), ridge r{a.ridge_radius} at X{a.x}"}
    roof = RoofX(spec)
    real = prism_y(tee_profile(a), a.y, a.depth)
    base = os.path.join(a.out_dir, a.name)
    os.makedirs(a.out_dir, exist_ok=True)
    write_stl(base + ".stl", real, a.name)
    with open(base + ".roof.json", "w", encoding="utf-8") as fh:
        json.dump(spec, fh, indent=2)
    main(["flatten", base + ".stl", "--bend", base + ".roof.json", "-o", base + ".flat.stl"])
    print(f"wrote {base}.stl (real tee, {mesh_volume(real):.0f} mm3), {base}.roof.json, {base}.flat.stl")
    # roof-frame overhang of the arm underside right at the post face (the steepest spot)
    u = a.post / 2.0
    up = math.tan(math.radians(a.rise)) + roof.G * roof.drho(u)
    print(f"  arm underside at the post face: {math.degrees(math.atan(up)):.1f} deg above flat horizontal "
          f"(overhang {90 - math.degrees(math.atan(up)):.1f} deg in the flat slice)")
    print(f"  In Forca: put {a.name}.flat.stl centred at X{a.x:g} Y{a.y:g} (it is symmetric), arc fitting off.")


# ---------------------------------------------------------------- selftest
def selftest():
    """Curved-layer pipeline on a fake Forca file: bar -> unflatten -> check / air, with controls
    that must fail. ~1 min."""
    import tempfile
    import chunk4axis as c4
    fails = []

    def check(cond, what):
        print(("  ok   " if cond else "  FAIL ") + what)
        if not cond:
            fails.append(what)

    def run_check(path, flat, **kw):
        ns = argparse.Namespace(gcode=path, flat=flat, bend=None, arm=46.0, head=os.path.join(HERE, "head_model.json"),
                                margin=kw.get("margin", 1.0), pose_step=kw.get("pose_step", 6.0), grid_step=1.0, tip_tol=0.5,
                                max_z_speed=None)
        lines = open(path, encoding="utf-8").read().splitlines()
        chk = BendChecker(ns, lines)
        chk.assume_all_printed = kw.get("all_printed", False)
        chk.run(lines)
        return chk.report()[0], chk, lines

    def make(tmp, name, side=20.0, base=12.0, angle=45.0, R=25.0, arm_len=10.0, shift=0.0, layer=0.3):
        ns = argparse.Namespace(name=name, out_dir=tmp, x=150.0, y=150.0, side=side, base=base, angle=angle,
                                bend_radius=R, arm_len=arm_len)
        cmd_bar(ns)
        bend = load_bend(os.path.join(tmp, name + ".bend.json"))
        fake = os.path.join(tmp, name + "_flat.gcode")
        with open(fake, "w", encoding="utf-8", newline="\n") as fh:
            fh.write(c4.fake_forca(side, side, bend.length, layer=layer, plate=(150.0 + shift, 150.0)))
        out = os.path.join(tmp, name + "_4axis.gcode")
        main(["unflatten", fake, "--bend", os.path.join(tmp, name + ".bend.json"), "-o", out, "--no-svg",
              "--max-layer-h", "0.5"] + (["--no-center-check"] if shift else []))
        return out, os.path.join(tmp, name + ".flat.stl"), bend

    with tempfile.TemporaryDirectory() as tmp:
        print("1. bar model")
        out, flat, bend = make(tmp, "el")
        real = read_stl(os.path.join(tmp, "el.stl"))
        fl = read_stl(flat)
        check(abs(mesh_volume(real) - mesh_volume(fl)) / mesh_volume(fl) < 0.01,
              f"bent volume {mesh_volume(real):.0f} = flat {mesh_volume(fl):.0f} (centroid on the centerline)")
        print("2. unflatten")
        lines = open(out, encoding="utf-8").read().splitlines()
        check(rig_from_lines(lines) is not None, "rig line in the header")
        beds = [ln.split(";")[0].strip() for ln in lines if ln.split(";")[0].split()[:1] in (["M140"], ["M190"])]
        check("M190 S60" in beds and "M140 S55" in beds,
              f"Forca's bed temps kept: first layer 60 (START_PRINT), later layers 55 ({beds[:4]})")
        cold = os.path.join(tmp, "el_cold.gcode")
        main(["unflatten", os.path.join(tmp, "el_flat.gcode"), "--bend", os.path.join(tmp, "el.bend.json"), "-o", cold,
              "--no-svg", "--max-layer-h", "0.5", "--bed-temp", "0"])
        hot = [ln for ln in open(cold, encoding="utf-8") if re.match(r"M1[49]0 S[1-9]", ln)]
        check(not hot, f"--bed-temp 0 forces every bed command cold ({hot[:2]})")
        check(sum(ln.startswith("SET_PRESSURE_ADVANCE ADVANCE=0.04") for ln in lines) == 1,
              "Forca's pressure advance carried over once")
        print("2b. shrink compensation")
        k = 100.0 / 99.725
        fake = os.path.join(tmp, "shr_flat.gcode")
        with open(fake, "w", encoding="utf-8", newline="\n") as fh:
            fh.write(c4.fake_forca(20.0 * k, 20.0 * k, bend.length, layer=0.3, plate=(150.0 * k, 150.0 * k))
                     + "; filament_shrink = 99.725%\n")
        out_s = os.path.join(tmp, "shr_4axis.gcode")
        main(["unflatten", fake, "--bend", os.path.join(tmp, "el.bend.json"), "-o", out_s, "--no-svg",
              "--max-layer-h", "0.5"])
        ok, chk, _ = run_check(out_s, flat)
        hdr = open(out_s, encoding="utf-8").read(3000)
        check(ok and chk.n_out == 0 and "first layer centred X150.00 Y150.00" in hdr,
              "Forca's shrink-scaled plate (X150 -> 150.41) re-centred exactly on the bend origin")
        with open(fake, "w", encoding="utf-8", newline="\n") as fh:   # 12-13: placed after the scaling
            fh.write(c4.fake_forca(20.0 * k, 20.0 * k, bend.length, layer=0.3, plate=(150.0, 150.0))
                     + "; filament_shrink = 99.725%\n")
        main(["unflatten", fake, "--bend", os.path.join(tmp, "el.bend.json"), "-o", out_s, "--no-svg",
              "--max-layer-h", "0.5"])
        ok, chk, _ = run_check(out_s, flat)
        hdr = open(out_s, encoding="utf-8").read(3000)
        check(ok and chk.n_out == 0 and "first layer centred X150.00 Y150.00" in hdr,
              "a shrink-scaled part already on X150 Y150 is left there")
        print("2c. two-layer skirt")
        txt = c4.fake_forca(20.0, 20.0, bend.length, layer=0.3)
        loop = [(137.0, 137.0), (163.0, 137.0), (163.0, 163.0), (137.0, 163.0), (137.0, 137.0)]
        sk = "G1 X137 Y137 F9000\n;TYPE:Skirt\n" + "".join(f"G1 X{x:g} Y{y:g} E1.3 F1800\n" for x, y in loop[1:]) + \
             "G1 X140 Y140 F9000\n;TYPE:Outer wall"
        parts = txt.split(";TYPE:Outer wall")
        skirt_txt = parts[0] + sk + parts[1] + sk + ";TYPE:Outer wall".join(parts[2:])
        for label, body in (("skirt", skirt_txt), ("unmarked", skirt_txt.replace(";TYPE:Skirt", ";TYPE:Outer wall"))):
            fake = os.path.join(tmp, f"sk_{label}.gcode")
            with open(fake, "w", encoding="utf-8", newline="\n") as fh:
                fh.write(body)
            out_k = os.path.join(tmp, f"sk_{label}_4axis.gcode")
            main(["unflatten", fake, "--bend", os.path.join(tmp, "el.bend.json"), "-o", out_k, "--no-svg",
                  "--max-layer-h", "0.5", "--no-center-check"])
            ok, chk, _ = run_check(out_k, flat)
            if label == "skirt":
                check(ok and chk.n_out == 0, f"2-layer skirt counted as skirt ({chk.n_brim} points)")
            else:
                check(not ok and chk.n_out > 0, f"the same loop on layer 2 without the Skirt marker is caught ({chk.n_out})")
        print("3. check")
        ok, chk, _ = run_check(out, flat)
        check(ok and chk.n_out == 0 and not chk.events, f"clean part passes ({chk.n_tip} tips, {chk.n_pose} poses)")
        check(abs(chk.b_rng[0] + 45.0) < 0.01, f"B reaches -45 ({chk.b_rng[0]:.3f})")
        check(chk.worst_b < 0.01, f"nozzle square to the layers ({chk.worst_b:.4f} deg)")
        print("4. controls (must fail)")
        out2, flat2, _ = make(tmp, "sh", shift=2.0)
        ok, chk, _ = run_check(out2, flat2)
        check(not ok and chk.n_out > 0, f"2 mm shifted slice caught ({chk.n_out} tips outside)")
        ok, chk, _ = run_check(out, flat, all_printed=True)
        check(not ok and any(w == "the part" for _, w in chk.events), "head vs plastic machinery reports hits "
              "when every voxel counts as printed")
        ok, chk, _ = run_check(out, flat, margin=20.0)
        check(not ok and any(w == "bed" for _, w in chk.events),
              f"head grown 20 mm hits the bed on the first layer ({sorted(set(p for p, _ in chk.events))[:3]})")
        try:
            make(tmp, "low", base=2.0, angle=90.0, R=12.0)
            check(False, "90 deg bend 14 mm off the bed refused")
        except ValueError as exc:
            check("outside the machine limits" in str(exc), f"90 deg bend 14 mm off the bed refused ({exc})")
        print("5. air")
        air = os.path.join(tmp, "air.gcode")
        main(["air", out, "-o", air])
        al = open(air, encoding="utf-8").read().splitlines()
        e_words = [ln for ln in al if re.match(r"G[01]\b", ln) and re.search(r"\sE-?\d", ln.split(";")[0])]
        heat = [ln for ln in al if re.match(r"M10[49] S[1-9]", ln)]
        check(not e_words and not heat, f"air: no E ({len(e_words)}), no heat ({len(heat)})")
        mv = lambda ls: [re.sub(r"\sE-?[\d.]+", "", ln.split(";")[0]).strip() for ls_ in [ls] for ln in ls_
                         if re.match(r"G[01]\b", ln) and re.search(r"[XYZB]-?\d", ln.split(";")[0])]
        check(mv(lines) == mv(al), "air: every X/Y/Z/B move identical")

        print("6. roof layers (2026-12-13)")
        spec = {"type": "roof_x", "origin": [150.0, 150.0], "ridge_radius": 4.0, "slope": 1.0, "ramp": [3.0, 30.0]}
        with open(os.path.join(tmp, "rf.roof.json"), "w", encoding="utf-8") as fh:
            json.dump(spec, fh)
        roof = make_bend(spec)
        rt = max(abs(roof.to_real(*roof.to_flat(150 + du, 150.0, z))[2] - z)
                 for du in (-20, -3, 0, 2, 17) for z in (0.5, 3.0, 10.0, 29.9, 30.0, 45.0))
        check(rt < 1e-9, f"roof map round trip ({rt:.1e} mm)")
        try:
            make_bend(dict(spec, ramp=[3.0, 8.0])).to_flat(190.0, 150.0, 0.0)
            check(False, "a folding ramp is refused")
        except ValueError as exc:
            check("folded" in str(exc) or "not reached" in str(exc), "a folding ramp is refused")
        side, length = 30.0, 40.0
        write_stl(os.path.join(tmp, "rf.flat.stl"), flat_box(150.0, 150.0, side, length), "rf")
        for name, shift in (("rf", 0.0), ("rfs", 2.0)):
            fake = os.path.join(tmp, name + "_flat.gcode")
            with open(fake, "w", encoding="utf-8", newline="\n") as fh:
                fh.write(c4.fake_forca(side, side, length, layer=0.3, plate=(150.0 + shift, 150.0)))
            out_r = os.path.join(tmp, name + "_4axis.gcode")
            main(["unflatten", fake, "--bend", os.path.join(tmp, "rf.roof.json"), "-o", out_r, "--no-svg",
                  "--max-layer-h", "0.5", "--min-layer-h", "0.05"] + (["--no-center-check"] if shift else []))
            ok, chk, rl = run_check(out_r, os.path.join(tmp, "rf.flat.stl"))
            if not shift:
                bmax = math.degrees(math.atan(roof.drho(15.0)))
                check(ok and chk.n_out == 0 and not chk.events, f"roof box passes ({chk.n_tip} tips, {chk.n_pose} poses)")
                check(abs(chk.b_rng[0] + bmax) < 0.05 and abs(chk.b_rng[1] - bmax) < 0.05,
                      f"B spans -/+{bmax:.2f} across the box ({chk.b_rng[0]:.2f}..{chk.b_rng[1]:.2f})")
                check(chk.worst_b < 0.05, f"nozzle square to the roof ({chk.worst_b:.4f} deg)")
                # tilt rate in the file never above the cap (40 deg/s)
                pos, b, f, worst_rate = None, 0.0, None, 0.0
                for ln in rl:
                    if not ln.startswith("G1"):
                        continue
                    v = {k: float(x) for k, x in NUM.findall(ln.split(";")[0])}
                    f = v.get("F", f)
                    new = [v.get(k, (pos or [None] * 3)[i]) for i, k in enumerate("XYZ")]
                    nb = v.get("B", b)
                    if pos and None not in pos and None not in new and f and abs(nb - b) > 1e-9:
                        d = math.dist(pos, new)
                        if d > 1e-9:
                            worst_rate = max(worst_rate, abs(nb - b) / (d / (f / 60.0)))
                    pos, b = new, nb
                check(worst_rate <= 40.0 + 0.5, f"tilt rate never above 40 deg/s ({worst_rate:.1f})")
            else:
                check(not ok and chk.n_out > 0, f"2 mm shifted roof slice caught ({chk.n_out} tips outside)")
    print("selftest " + ("PASSED" if not fails else f"FAILED ({len(fails)})"))
    return 1 if fails else 0


# --------------------------------------------------------------------- cli
def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = ap.add_subparsers(dest="cmd", required=True)

    p = sub.add_parser("pipe-stl", help="make the S-pipe test model (real shape) and its bend file")
    p.add_argument("--out-stl", default=os.path.join(HERE, "models", "pipe_real.stl"))
    p.add_argument("--out-bend", default=os.path.join(HERE, "models", "pipe.bend.json"))
    p.add_argument("--x", type=float, default=150.0)
    p.add_argument("--y", type=float, default=150.0)
    p.add_argument("--mirror", action="store_true")
    p.add_argument("--radius", type=float, default=10.0)
    p.add_argument("--walls", type=int, default=3)
    p.add_argument("--line-w", type=float, default=0.65)
    p.add_argument("--bend-radius", type=float, default=25.0)
    p.add_argument("--leg1", type=float, default=30.0)
    p.add_argument("--run", type=float, default=20.0)
    p.add_argument("--leg2", type=float, default=15.0)
    p.add_argument("--lip-out", type=float, default=2.5)
    p.add_argument("--lip-h", type=float, default=6.0)
    p.add_argument("--ds", type=float, default=0.5, help="mesh ring spacing along the centerline, mm")
    p.add_argument("--n-theta", type=int, default=96, help="mesh points around each ring")

    p = sub.add_parser("flatten", help="bend a real STL flat")
    p.add_argument("stl")
    p.add_argument("--bend", required=True, help="bend file (.bend.json)")
    p.add_argument("-o", "--out")
    p.add_argument("--max-edge", type=float, default=1.0, help="split longer mesh edges first, mm")

    p = sub.add_parser("unflatten", help="bend a flat slicer file back into 4-axis G-code")
    p.add_argument("gcode")
    p.add_argument("--bend", required=True)
    p.add_argument("-o", "--out")
    p.add_argument("--arm", type=float, default=46.0)
    p.add_argument("--arm-z", type=float, default=None)
    p.add_argument("--max-tilt", type=float, default=90.0)
    p.add_argument("--nozzle-temp", type=int, default=None, help="default: from the flat file")
    p.add_argument("--bed-temp", type=int, default=None,
                   help="default: Forca's bed temperatures. Give one (0 once the turntable is bolted on and the "
                        "bed heater retired) to force every M140/M190 to it")
    p.add_argument("--max-z-speed", type=float, default=15.0,
                   help="written to the file for check's time estimate (printer.cfg max_z_velocity, Z test 12-12)")
    p.add_argument("--fan", type=float, default=0, help="fan before the body (the body has Forca's own fan commands)")
    p.add_argument("--purge", type=float, default=10.0)
    p.add_argument("--retract", type=float, default=4.0)
    p.add_argument("--retract-speed", type=float, default=35.0)
    p.add_argument("--hop", type=float, default=2.0)
    p.add_argument("--travel-speed", type=float, default=80.0)
    p.add_argument("--max-db", type=float, default=1.0)
    p.add_argument("--max-b-speed", type=float, default=40.0,
                   help="tilt rate cap, deg/s: slower feed where B would turn faster (host tilt velocity 60)")
    p.add_argument("--max-dz", type=float, default=0.5, help="split flat-Z moves into pieces this long")
    p.add_argument("--min-layer-h", type=float, default=0.08)
    p.add_argument("--max-layer-h", type=float, default=0.32)
    p.add_argument("--no-center-check", dest="check_center", action="store_false")
    p.add_argument("--center-tol", type=float, default=0.5)
    p.add_argument("--no-svg", action="store_true")

    p = sub.add_parser("check", help="replay a 4-axis file: tips vs the model, limits, head collisions")
    p.add_argument("gcode")
    p.add_argument("--flat", help="the flat STL that was sliced (needed for the tip and collision checks)")
    p.add_argument("--bend", help="default: the bend stored in the file's '; bend4axis-rig' line")
    p.add_argument("--arm", type=float, default=46.0, help="only for files without the rig line")
    p.add_argument("--head", default=os.path.join(HERE, "head_model.json"))
    p.add_argument("--margin", type=float, default=1.0, help="grow the head parts by this, mm")
    p.add_argument("--pose-step", type=float, default=2.0, help="head pose every this many mm of tip travel")
    p.add_argument("--grid-step", type=float, default=0.5, help="voxel size of the printed part, mm")
    p.add_argument("--tip-tol", type=float, default=0.5)
    p.add_argument("--max-z-speed", type=float, default=None, help="default: from the file")

    p = sub.add_parser("air", help="cold, no-extrusion copy of an unflatten file for an air run")
    p.add_argument("gcode")
    p.add_argument("-o", "--output")

    p = sub.add_parser("bar", help="square bar bent along a centerline (curved-layer elbow test part)")
    p.add_argument("--name", default="elbow_curved")
    p.add_argument("--out-dir", default=os.path.join(HERE, "models"))
    p.add_argument("--x", type=float, default=150.0)
    p.add_argument("--y", type=float, default=150.0)
    p.add_argument("--side", type=float, default=20.0)
    p.add_argument("--base", type=float, default=30.0, help="straight part on the bed, mm")
    p.add_argument("--angle", type=float, default=45.0, help="bend, degrees (+ toward +X)")
    p.add_argument("--bend-radius", type=float, default=25.0, help="centerline radius of the bend, mm")
    p.add_argument("--arm-len", type=float, default=25.0, help="straight part after the bend, mm")

    p = sub.add_parser("roof-tee", help="roof-layer test part: post with two arms leaving level-ish both sides")
    p.add_argument("--name", default="roof_tee")
    p.add_argument("--out-dir", default=os.path.join(HERE, "models"))
    p.add_argument("--x", type=float, default=150.0)
    p.add_argument("--y", type=float, default=150.0)
    p.add_argument("--depth", type=float, default=16.0, help="Y thickness of the whole tee, mm")
    p.add_argument("--foot", type=float, default=60.0, help="foot length along X")
    p.add_argument("--foot-h", type=float, default=4.0)
    p.add_argument("--post", type=float, default=14.0, help="post width along X")
    p.add_argument("--top", type=float, default=100.0, help="post top height")
    p.add_argument("--arm-z", type=float, default=75.0, help="arm underside height at the post face")
    p.add_argument("--arm-t", type=float, default=10.0, help="arm thickness")
    p.add_argument("--arm-len", type=float, default=45.0)
    p.add_argument("--rise", type=float, default=10.0, help="arm angle above horizontal, deg")
    p.add_argument("--roof", type=float, default=45.0, help="roof angle once the ramp is done, deg")
    p.add_argument("--ramp", type=float, nargs=2, default=[6.0, 70.0], help="flat heights where the roof starts / is full")
    p.add_argument("--ridge-radius", type=float, default=4.0)

    sub.add_parser("selftest", help="run the built-in tests")

    a = ap.parse_args(argv)
    if a.cmd == "selftest":
        return selftest()
    return {"pipe-stl": cmd_pipe_stl, "flatten": cmd_flatten, "unflatten": cmd_unflatten, "check": cmd_check,
            "air": cmd_air, "bar": cmd_bar, "roof-tee": cmd_roof_tee}[a.cmd](a)


if __name__ == "__main__":
    try:
        sys.exit(main() or 0)
    except ValueError as exc:
        sys.exit(f"error: {exc}")
