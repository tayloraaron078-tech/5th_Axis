#!/usr/bin/env python3
"""
bend4axis.py - slice real models for the tilt head by bending them flat, slicing the flat
model in an ordinary slicer (Forca), and bending the G-code back.

    python bend4axis.py pipe-stl                     -> models/pipe_real.stl + models/pipe.bend.json
    python bend4axis.py flatten models/pipe_real.stl -> models/pipe_real.flat.stl
    (slice the .flat.stl in Forca with the object centred on the bend origin, export G-code)
    python bend4axis.py unflatten flat.gcode --bend models/pipe.bend.json -> flat_4axis.gcode
    python bend4axis.py check flat_4axis.gcode --bend models/pipe.bend.json --stl models/pipe_real.stl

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


def load_bend(path):
    with open(path, encoding="utf-8") as fh:
        spec = json.load(fh)
    if spec.get("type") != "sweep_xz":
        raise ValueError(f"{path}: only type 'sweep_xz' is supported")
    return SweepXZ(spec)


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
        bed_temp=int(a.bed_temp or temps.get("M190") or temps.get("M140") or temps.get("BED_TEMP") or 60),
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


def cmd_unflatten(a):
    bend = load_bend(a.bend)
    fg = FlatGcode(a.gcode)
    ga = make_g4_args(a, fg.temps)
    m = g4.Machine(ga.arm, ga.max_tilt, arm_z=ga.arm_z)
    w = g4.Writer(m, ga)

    # ---- first pass: flat moves, first-layer extents (placement check), E mode
    moves, fx = parse_flat(fg)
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
    start_prime = (bend.x0 - 30.0, bend.y0 - 30.0)
    g4.write_start(w, ga, start_prime, (bend.x0 + 30.0, bend.y0 - 30.0),
                   f"bend4axis unflatten {os.path.basename(a.gcode)}")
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
        n = 1
        if dz > 1e-9:
            a0 = bend.station(p_from[2])[2]
            a1 = bend.station(p_to[2])[2]
            n = max(1, math.ceil(math.degrees(abs(a1 - a0)) / ga.max_db - 1e-9), math.ceil(dz / a.max_dz - 1e-9))
        last = p_from
        for i in range(1, n + 1):
            t = i / n
            q = tuple(p_from[j] + (p_to[j] - p_from[j]) * t for j in range(3))
            mid = tuple((last[j] + q[j]) / 2 for j in range(3))
            rx, ry, rz, al, _ = bend.to_real(*q)
            b = -math.degrees(al)
            ee = None
            if e is not None:
                J = bend.to_real(*mid)[4]
                ee = e / n * J
                if e > 0:
                    stats["j_min"] = min(stats["j_min"], J)
                    stats["j_max"] = max(stats["j_max"], J)
                    if layer_h:
                        stats["h_min"] = min(stats["h_min"], layer_h * J)
                        stats["h_max"] = max(stats["h_max"], layer_h * J)
                    stats["n"] += 1
                    w.e_total += ee
            w._g1((rx, ry, rz, b), e=ee, f=cur_f if i == 1 else None)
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
    g4.write_end(w, ga)

    if stats["h_min"] < a.min_layer_h or stats["h_max"] > a.max_layer_h:
        raise ValueError(f"real layers run {stats['h_min']:.3f}..{stats['h_max']:.3f} mm, outside "
                         f"{a.min_layer_h}..{a.max_layer_h}: change the flat layer height in Forca")
    out = a.out or os.path.splitext(a.gcode)[0] + "_4axis.gcode"
    header = [
        f"; bend4axis unflatten: {os.path.basename(a.gcode)} through {os.path.basename(a.bend)}",
        f"; real layers {stats['h_min']:.3f}..{stats['h_max']:.3f} mm (stretch J {stats['j_min']:.3f}.."
        f"{stats['j_max']:.3f}), first layer centred X{cx:.2f} Y{cy:.2f}",
        f"; filament {w.e_total:.1f} mm (~{w.e_total * g4.FIL_AREA * 1.24 / 1000:.2f} g PLA), "
        f"max |B| {w.max_b:.2f} deg, {len(w.out)} lines",
        f"; arm {ga.arm} mm, nozzle {ga.nozzle_temp} C, bed {ga.bed_temp} C; extrusion = Forca's E x J (no extra flow factor)",
    ]
    with open(out, "w", encoding="utf-8", newline="\n") as fh:
        fh.write("\n".join(header + w.out) + "\n")
    if not a.no_svg:
        g4.write_svg(os.path.splitext(out)[0] + ".svg", w, ga.arm, 1.0)
    print(f"wrote {out}")
    for h in header[1:]:
        print("  " + h[2:])


# ------------------------------------------------------------------- check
def cmd_check(a):
    """Replay a 4-axis file: tip by forward kinematics, back to flat space through the bend.
    Reports how far the extruded tip strays from the model's walls and from the layer normal."""
    bend = load_bend(a.bend)
    tris = read_stl(a.stl) if a.stl else None
    pos = {"X": 0.0, "Y": 0.0, "Z": 0.0, "B": 0.0}
    worst_b = 0.0
    e_tot = 0.0
    n = 0
    radii = []
    for ln in open(a.gcode, encoding="utf-8"):
        if not ln.startswith("G1"):
            continue
        vals = {k: float(v) for k, v in NUM.findall(ln.split(";")[0])}
        for k in "XYZB":
            if k in vals:
                pos[k] = vals[k]
        e = vals.get("E", 0.0)
        if e <= 0 or not any(k in vals for k in "XYZ"):
            continue
        r = math.radians(pos["B"])
        xt = pos["X"] + a.arm * math.sin(r)
        zt = pos["Z"] + a.arm * (1 - math.cos(r))
        if zt < 1.0 and abs(pos["B"]) < 1e-6 and pos["Y"] < bend.y0 - 20:
            continue                       # prime line
        xf, yf, zf = bend.to_flat(xt, pos["Y"], zt)
        al = bend.station(zf)[2]
        worst_b = max(worst_b, abs(pos["B"] + math.degrees(al)))
        radii.append(math.hypot(xf - bend.x0, yf - bend.y0))
        e_tot += e
        n += 1
    print(f"{n} extruding moves checked")
    print(f"  nozzle vs layer normal: worst {worst_b:.4f} deg")
    radii.sort()
    print(f"  distance of the tip from the centerline (flat radius): min {radii[0]:.3f}, "
          f"1% {radii[len(radii) // 100]:.3f}, 99% {radii[len(radii) * 99 // 100]:.3f}, max {radii[-1]:.3f}")
    vol = e_tot * g4.FIL_AREA
    print(f"  extruded {e_tot:.1f} mm = {vol:.0f} mm3 of filament")
    if tris:
        mv = mesh_volume(tris)
        print(f"  model volume {mv:.0f} mm3 -> ratio {vol / mv:.3f} (brim/skirt included in the extruded total)")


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
    p.add_argument("--bed-temp", type=int, default=None, help="default: from the flat file")
    p.add_argument("--fan", type=float, default=0, help="fan before the body (the body has Forca's own fan commands)")
    p.add_argument("--purge", type=float, default=10.0)
    p.add_argument("--retract", type=float, default=4.0)
    p.add_argument("--retract-speed", type=float, default=35.0)
    p.add_argument("--hop", type=float, default=2.0)
    p.add_argument("--travel-speed", type=float, default=80.0)
    p.add_argument("--max-db", type=float, default=1.0)
    p.add_argument("--max-dz", type=float, default=0.5, help="split flat-Z moves into pieces this long")
    p.add_argument("--min-layer-h", type=float, default=0.08)
    p.add_argument("--max-layer-h", type=float, default=0.32)
    p.add_argument("--no-center-check", dest="check_center", action="store_false")
    p.add_argument("--center-tol", type=float, default=0.5)
    p.add_argument("--no-svg", action="store_true")

    p = sub.add_parser("check", help="replay a 4-axis file against the bend (and the model)")
    p.add_argument("gcode")
    p.add_argument("--bend", required=True)
    p.add_argument("--stl")
    p.add_argument("--arm", type=float, default=46.0)

    a = ap.parse_args(argv)
    {"pipe-stl": cmd_pipe_stl, "flatten": cmd_flatten, "unflatten": cmd_unflatten, "check": cmd_check}[a.cmd](a)


if __name__ == "__main__":
    try:
        main()
    except ValueError as exc:
        sys.exit(f"error: {exc}")
