//! Direct wire: the wire itself is built up in thin slices, like the S-pipe, without a mandrel.
//!
//! The nozzle leans away from the finished wire by a fixed angle. Each slice is one flat spiral with the
//! table standing still; between slices the table turns a little and the head rises. So the table always
//! turns the same way (belt slack does not show) and pressure advance works as in a normal print.
//! A printed foot with a sloped face carries the first slices, because the leaning head cannot reach the deck.
use crate::gcode::{post_direct, Header};
use crate::kinematics::{limit_error, Joint};
use crate::machine::{HeadPart, MachineProfile};
use crate::sim::{self, lerp, tip_of, PathCheck, SimMove};
use crate::toolpath::{Cmd, Kind, Planned};
use crate::vec3::*;
use crate::{Issue, Severity};
use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;

#[derive(Clone, Debug)]
pub struct CoilTest {
    pub mean_diameter: f64,
    pub wire: f64,
    pub pitch: f64,
    pub turns: f64,
    /// Nozzle angle above horizontal, degrees.
    pub elevation: f64,
    pub layer: f64,
    pub bead: f64,
    pub speed: f64,
    /// Shortest time for one slice, so that it can set.
    pub slice_seconds: f64,
    pub temp: f64,
    pub clearance: f64,
}

/// Layer, speed and the continuous path are those of the horn and the S-pipe, which came out strong; 223 C is the later tuned value.
impl Default for CoilTest {
    fn default() -> Self {
        CoilTest { mean_diameter: 40.0, wire: 6.0, pitch: 14.0, turns: 1.25, elevation: 45.0, layer: 0.24, bead: 0.6,
                   speed: 15.0, slice_seconds: 6.0, temp: 223.0, clearance: 0.8 }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    pub slices: usize,
    pub minutes: f64,
    pub filament_mm: f64,
    /// Printed wire volume against the ideal helical wire.
    pub volume_ratio: f64,
    pub bead_height: [f64; 2],
    pub overhang_deg: f64,
    pub shortest_slice_s: f64,
    pub peak_flow: f64,
    pub peak_table_speed: f64,
    pub min_clearance: f64,
    pub min_clearance_part: String,
    pub min_clearance_line: usize,
    pub deck_clearance: f64,
    pub deck_clearance_part: String,
    pub height: f64,
}

pub struct DirectJob {
    pub text: String,
    pub moves: Vec<SimMove>,
    pub path: PathCheck,
    pub report: Report,
    pub issues: Vec<Issue>,
}

/// One slice in its own plane, machine frame, table standing still.
struct Slice {
    /// (tip, bead width, bead height) - the values belong to the stretch that ends here.
    pts: Vec<(V3, f64, f64)>,
}

/// Geometry of the wire while the slice at height `zc` is under the nozzle. Growth points to +X at Y = -R.
struct Wire {
    r_mean: f64,
    r: f64,
    /// Rise per radian.
    lead: f64,
    d: V3,
    w: V3,
}

impl Wire {
    fn new(t: &CoilTest) -> Self {
        let (s, c) = t.elevation.to_radians().sin_cos();
        Wire { r_mean: t.mean_diameter / 2.0, r: t.wire / 2.0, lead: t.pitch / (2.0 * PI), d: [c, 0.0, s], w: [-s, 0.0, c] }
    }
    fn centre(&self, a: f64) -> V3 {
        [self.r_mean * a.sin(), -self.r_mean * a.cos(), self.lead * a]
    }
    /// Distance of a point to the wire's centre line.
    fn dist(&self, p: V3) -> f64 {
        let (mut lo, mut hi) = (-0.9f64, 0.9f64);
        for _ in 0..40 {
            let (a, b) = (lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0);
            if dist(p, self.centre(a)) < dist(p, self.centre(b)) { hi = b } else { lo = a }
        }
        dist(p, self.centre((lo + hi) / 2.0))
    }
    /// Point of the slice plane at polar angle `th`, `rho` away from the centre line.
    fn point(&self, th: f64, rho: f64) -> V3 {
        let u = add(scale([0.0, 1.0, 0.0], th.cos()), scale(self.w, th.sin()));
        let o = self.centre(0.0);
        let (mut lo, mut hi) = (0.0, 4.0 * self.r + 1.0);
        for _ in 0..40 {
            let k = (lo + hi) / 2.0;
            if self.dist(add(o, scale(u, k))) < rho { lo = k } else { hi = k }
        }
        add(o, scale(u, (lo + hi) / 2.0))
    }
    /// Distance between this slice plane and the next one, `dphi` further, at point `p`.
    fn gap(&self, p: V3, dphi: f64) -> f64 {
        dphi * (self.d[0] * -p[1] + self.d[2] * self.lead)
    }

    fn slice(&self, bead: f64, dphi: f64, start: f64, inward: bool) -> Slice {
        spiral(self.r, bead, start, inward, &|th, rho| self.point(th, rho), &|p| self.gap(p, dphi))
    }
}

/// Once round the rim, then a spiral to the middle. `inward` false = the same path backwards.
/// `point`: place in the slice at an angle and a distance from the centre line; `gap`: distance to the slice below.
fn spiral(r: f64, bead: f64, start: f64, inward: bool, point: &dyn Fn(f64, f64) -> V3, gap: &dyn Fn(V3) -> f64) -> Slice {
    let n = (r / bead).round().max(1.0);
    let b = r / n;
    let rim = r - b / 2.0;
    let mut path = vec![(start, rim, 0.0)];
    let mut th = 0.0;
    let turns = 1.0 + rim / b;
    while th < turns * 2.0 * PI - 1e-9 {
        let rho = |t: f64| if t <= 2.0 * PI { rim } else { (rim - b * (t / (2.0 * PI) - 1.0)).max(0.0) };
        let step = (0.75 / rho(th).max(0.3)).clamp(2.0 * PI / 28.0, 2.0 * PI / 8.0);
        // Hit the end of the rim and the end of the spiral exactly.
        let stop = if th < 2.0 * PI - 1e-9 { 2.0 * PI } else { turns * 2.0 * PI };
        let next = if th + 1.3 * step > stop { stop } else { th + step };
        let mid = (th + next) / 2.0 / (2.0 * PI);
        // The first spiral turn fills the wedge between rim and spiral.
        let share = if mid < 1.0 { 1.0 } else { (mid - 1.0).min(1.0) };
        path.push((start + next, rho(next), share));
        th = next;
    }
    let xyz: Vec<V3> = path.iter().map(|p| point(p.0, p.1)).collect();
    let mut pts = vec![(xyz[0], 0.0, 0.0)];
    for i in 1..path.len() {
        let (p, q) = (path[i - 1], path[i]);
        let m = scale(add(xyz[i - 1], xyz[i]), 0.5);
        // The plane cuts the wire at an angle, so beads lie further apart up and down the slope.
        let (tm, rm) = ((p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0);
        let wide = dist(point(tm, rm + b / 2.0), point(tm, (rm - b / 2.0).max(0.0))) / if rm < b / 2.0 { 0.5 + rm / b } else { 1.0 };
        pts.push((xyz[i], wide * q.2, gap(m)));
    }
    if !inward {
        let v: Vec<_> = (0..pts.len()).rev().map(|i| {
            let a = if i + 1 < pts.len() { (pts[i + 1].1, pts[i + 1].2) } else { (0.0, 0.0) };
            (pts[i].0, a.0, a.1)
        }).collect();
        return Slice { pts: v };
    }
    Slice { pts }
}

struct Writer<'a> {
    m: &'a MachineProfile,
    cur: Joint,
    cmds: Vec<Cmd>,
    pass: usize,
    flow: f64,
}

impl<'a> Writer<'a> {
    fn joint(&self, t: V3, b: f64, c: f64) -> Joint {
        let (s, k) = b.to_radians().sin_cos();
        let q = &self.m.table;
        Joint { x: t[0] + q.centre[0] - self.m.arm_x * s, y: t[1] + q.centre[1], z: t[2] + q.top_z - self.m.arm_z * (1.0 - k), b, c }
    }
    fn go(&mut self, j: Joint, kind: Kind) -> Result<(), String> {
        if let Some(e) = limit_error(self.m, &j) {
            return Err(e);
        }
        let (a, mo) = (self.cur, &self.m.motion);
        let t = ((j.x - a.x).hypot(j.y - a.y) / 60.0).max((j.z - a.z).abs() / (0.8 * mo.max_z_velocity))
            .max((j.b - a.b).abs() / (0.7 * mo.b_velocity)).max((j.c - a.c).abs() / (0.5 * mo.c_velocity));
        if t > 1e-9 {
            self.cmds.push(Cmd::Move { j, e: 0.0, seconds: t, kind, planned: None });
            self.cur = j;
        }
        Ok(())
    }
    fn e(&mut self, e: f64) {
        let seconds = e.abs() / self.m.extruder.retract_speed;
        self.cmds.push(Cmd::Move { j: self.cur, e, seconds, kind: Kind::Retract, planned: None });
    }
    fn group(&mut self, kind: Kind, w: f64, h: f64) {
        self.pass += 1;
        self.cmds.push(Cmd::Group { kind, pass: self.pass, w, h });
    }
    /// Straight bead to `t` (machine frame), table and tilt standing still.
    fn bead(&mut self, from: V3, t: V3, w: f64, h: f64, speed: f64, kind: Kind) -> Result<(), String> {
        let j = self.joint(t, self.cur.b, self.cur.c);
        if let Some(e) = limit_error(self.m, &j) {
            return Err(e);
        }
        let len = dist(from, t);
        if len < 1e-6 {
            return Ok(());
        }
        let turn = |p: V3| {
            let (s, c) = (-self.m.table.c_sign * j.c).to_radians().sin_cos();
            [c * p[0] - s * p[1], s * p[0] + c * p[1], p[2]]
        };
        let (s, c) = j.b.to_radians().sin_cos();
        let planned = Planned { tip: turn(t), mid: turn(scale(add(from, t), 0.5)), dir: turn([-s, 0.0, c]) };
        let e = w * h * len / self.m.filament_area() * self.flow;
        self.cmds.push(Cmd::Move { j, e, seconds: len / speed, kind, planned: Some(planned) });
        self.cur = j;
        Ok(())
    }
}

/// One coil on a foot, to see whether a free coil stays still enough under the nozzle.
pub fn coil_test(m: &MachineProfile, t: &CoilTest) -> Result<DirectJob, String> {
    let g = Wire::new(t);
    let (se, ce) = t.elevation.to_radians().sin_cos();
    let climb = (g.lead / g.r_mean).atan().to_degrees();
    let overhang = t.elevation - climb;
    // Lowest point of the first slice, then the height that keeps the leaning sock off the deck.
    let low = (0..36).map(|i| g.point(i as f64 * PI / 18.0, g.r)[2]).fold(0.0, f64::min);
    let sock = m.head.iter().filter(|p| p.tilt && !p.cylinder).map(|p| {
        // Lowest corner relative to the tip with the head leaning to +X.
        (p.min[2] + m.arm_z) * se - p.max[0] * ce
    }).fold(0.0, f64::min);
    // Leaning lowers the carriage; keep it at Z0 or higher, where the head is known to be safe.
    let z0 = (t.clearance + 0.4 - sock).max(m.arm_z * (1.0 - se) - m.table.top_z + 0.2) - low;
    let dphi = t.layer / (ce * g.r_mean + se * g.lead);
    let count = (t.turns * 2.0 * PI / dphi).round() as usize;
    let b = -(90.0 - t.elevation);
    let home = Joint { x: m.home[0], y: m.home[1], z: m.home[2], b: 0.0, c: 0.0 };
    let mut o = Writer { m, cur: home, cmds: Vec::new(), pass: 0, flow: m.extruder.flow };
    let fade = |z: f64| (1.0 - (z - 0.3) / 4.0).clamp(0.0, 1.0);
    // Table at C0 while anything touches the deck, so the measured height can be used directly.
    let deck = |x: f64, y: f64, z: f64| -> V3 { [x, y, z + m.table.deck.as_ref().map_or(0.0, |d| fade(z) * d.height([x, y], [x, y]))] };
    let r = m.extruder.retract;

    // ---------------------------------------------------------------- prime, then the foot
    prime(&mut o, -g.r_mean - 40.0, &deck)?;

    // Sloped face: the plane of the first slice. The foot is the block behind it.
    let top = z0 + (0..36).map(|i| g.point(i as f64 * PI / 18.0, g.r)[2]).fold(0.0, f64::max) + 0.6;
    let half = g.r + 2.0;
    let face = |z: f64| (z0 - z) * se / ce;
    let back = face(top) - 6.0;
    const FOOT: f64 = 0.3;
    let layers = (top / FOOT).ceil() as usize;
    let mut first = true;
    for k in 0..layers {
        let z = (k + 1) as f64 * FOOT;
        // Middle of the layer decides how far it reaches.
        let (x0, x1) = (back, face(z - FOOT / 2.0));
        let short = (x1 - x0).min(2.0 * half);
        let n = (short / 2.0 / 0.65).round().max(1.0);
        let w = short / 2.0 / n;
        let brim = if k == 0 { 9 } else { 0 };
        // Brim from the outside in, then the block.
        for i in -brim..n as i64 {
            let ins = (i as f64 + 0.5) * w;
            let (a, c, l, h) = (x0 + ins, x1 - ins, -g.r_mean - half + ins, -g.r_mean + half - ins);
            let c4 = [[a, l], [c, l], [c, h], [a, h], [a, l]];
            let mut v = vec![deck(a, l, z)];
            for s in 1..5 {
                let (p, q) = (c4[s - 1], c4[s]);
                let parts = ((p[0] - q[0]).hypot(p[1] - q[1]) / 6.0).ceil().max(1.0) as usize;
                v.extend((1..=parts).map(|f| {
                    let f = f as f64 / parts as f64;
                    deck(p[0] + (q[0] - p[0]) * f, p[1] + (q[1] - p[1]) * f, z)
                }));
            }
            let to = o.joint(v[0], 0.0, 0.0);
            if first {
                let hop = Joint { z: o.cur.z + 2.0, ..o.cur };
                o.go(hop, Kind::Travel)?;
                o.go(Joint { z: hop.z, ..to }, Kind::Travel)?;
                o.go(to, Kind::Travel)?;
                o.cmds.push(Cmd::Comment("foot with a brim: carries the wire, breaks or cuts off afterwards".into()));
            } else {
                o.go(to, Kind::Step)?;
            }
            if i == -brim {
                o.group(if k == 0 { Kind::Brim } else { Kind::Mandrel }, w, FOOT);
            }
            if first {
                o.e(r);
                first = false;
            }
            for s in 1..v.len() {
                o.bead(v[s - 1], v[s], w, FOOT, if k == 0 { 15.0 } else { 20.0 }, if k == 0 { Kind::Brim } else { Kind::Mandrel })?;
            }
        }
        if k == 0 {
            o.cmds.push(Cmd::Raw("M106 S255".into()));
        }
    }
    o.e(-r);

    // ---------------------------------------------------------------- the wire
    let up = |p: V3, k: f64| add(p, scale(g.d, k));
    let mut start = PI / 2.0;
    let lifted = |p: V3, k: usize| [p[0], p[1], p[2] + z0 + k as f64 * dphi * g.lead];
    let s0 = lifted(g.slice(t.bead, dphi, start, true).pts[0].0, 0);
    o.cmds.push(Cmd::Comment("stand clear, lean the head, come back along the nozzle".into()));
    let far = o.joint(up(s0, 30.0), b, 0.0);
    let clear = Joint { z: far.z.max(o.cur.z) + 40.0, ..o.cur };
    o.go(clear, Kind::Travel)?;
    o.go(Joint { x: far.x, y: far.y, ..clear }, Kind::Travel)?;
    o.go(Joint { z: clear.z, ..far }, Kind::Travel)?;
    o.go(far, Kind::Travel)?;
    o.go(o.joint(up(s0, 1.0), b, 0.0), Kind::Travel)?;
    o.e(r);
    let (mut bh, mut wire_e) = ([f64::MAX, f64::MIN], 0.0);
    for k in 0..count {
        // The slice between plane k and plane k+1: the tip runs on its upper side, plane k+1.
        let inward = k % 2 == 0;
        let s = g.slice(t.bead, dphi, start, inward);
        if !inward {
            start += 100f64.to_radians();
        }
        let c = -m.table.c_sign * ((k + 1) as f64 * dphi).to_degrees();
        let pts: Vec<(V3, f64, f64)> = s.pts.iter().map(|p| (lifted(p.0, k + 1), p.1, p.2)).collect();
        o.go(o.joint(pts[0].0, b, c), Kind::Step)?;
        o.group(Kind::Wind, t.bead, t.layer);
        let len: f64 = (1..pts.len()).map(|i| dist(pts[i - 1].0, pts[i].0)).sum();
        let v = t.speed.min(len / t.slice_seconds);
        for i in 1..pts.len() {
            let h = pts[i].2;
            bh = [bh[0].min(h), bh[1].max(h)];
            wire_e += pts[i].1 * h * dist(pts[i - 1].0, pts[i].0);
            o.bead(pts[i - 1].0, pts[i].0, pts[i].1, h, v, Kind::Wind)?;
        }
    }
    leave(&mut o)?;

    let ideal = PI * g.r * g.r * g.r_mean.hypot(g.lead) * count as f64 * dphi;
    let rep = Report { slices: count, volume_ratio: wire_e / ideal, bead_height: bh, overhang_deg: overhang,
        height: z0 + t.turns * t.pitch + g.r, ..Default::default() };
    let what = vec![
        ("coil", format!("mean diameter {} mm, wire {} mm, pitch {} mm, {} turns, right hand", t.mean_diameter, t.wire, t.pitch, t.turns)),
        ("method", format!("direct wire, nozzle {} deg above horizontal, slices of {} mm, no mandrel", t.elevation, t.layer)),
    ];
    Ok(finish(o.cmds, m, t, "DIRECT WIRE TEST: one coil, no mandrel", what, rep))
}

/// A whole direct wire spring: a flat ring on the deck, a stem that grows out of it, then the free coil.
///
/// The ring is the flat end turn, like the seat of a car spring. The free coil cannot lie on it: the leaning head
/// needs air below the wire. So the wire leaves the ring upright and bends over in fan-shaped slices, like the
/// S-pipe. There is no sloped face to glue on to, which is where the first test coil broke off.
#[derive(Clone, Debug)]
pub struct Spring {
    /// Coil diameter, wire, pitch, nozzle angle, slices. `turns` is not used: the height decides.
    pub coil: CoilTest,
    /// Overall height, from the deck to the top of the wire.
    pub height: f64,
    /// Height of the flat ring; it is as wide as the wire.
    pub ring: f64,
    /// Upright part of the stem, and the radius of its bend.
    pub stem: f64,
    pub bend: f64,
    /// Length of the stem's root along the ring, in wire diameters.
    pub root: f64,
}

impl Default for Spring {
    fn default() -> Self {
        Spring { coil: CoilTest { pitch: 17.0, elevation: 30.0, ..Default::default() }, height: 152.4, ring: 6.0, stem: 10.0, bend: 10.0, root: 2.2 }
    }
}

/// Centre line on the cylinder of the coil: `s` runs along the wire and is 0 where the bend starts.
struct Path {
    r_mean: f64,
    r: f64,
    base: f64,
    stem: f64,
    bend: f64,
    root: f64,
    /// Climb of the coil and lean of the nozzle, radians above horizontal.
    climb: f64,
    nozzle: f64,
}

impl Path {
    fn new(t: &Spring) -> Self {
        let c = &t.coil;
        Path { r_mean: c.mean_diameter / 2.0, r: c.wire / 2.0, base: t.ring + t.stem, stem: t.stem, bend: t.bend, root: t.root,
            climb: (c.pitch / (PI * c.mean_diameter)).atan(), nozzle: c.elevation.to_radians() }
    }
    /// Length of the bend.
    fn arc(&self) -> f64 {
        self.bend * (PI / 2.0 - self.climb)
    }
    /// Way round the cylinder and height.
    fn flat(&self, s: f64) -> [f64; 2] {
        if s <= 0.0 {
            return [0.0, self.base + s];
        }
        let a = s.min(self.arc()) / self.bend;
        let more = (s - self.arc()).max(0.0);
        [self.bend * (1.0 - a.cos()) + more * self.climb.cos(), self.base + self.bend * a.sin() + more * self.climb.sin()]
    }
    fn part(&self, s: f64) -> f64 {
        (s / self.arc()).clamp(0.0, 1.0)
    }
    /// Direction of the wire and of the nozzle, radians above horizontal.
    fn slope(&self, s: f64) -> f64 {
        PI / 2.0 - self.part(s) * (PI / 2.0 - self.climb)
    }
    fn lean(&self, s: f64) -> f64 {
        PI / 2.0 - self.part(s) * (PI / 2.0 - self.nozzle)
    }
    fn angle(&self, s: f64) -> f64 {
        self.flat(s)[0] / self.r_mean
    }
    /// Centre line at `s`, with the table turned so that `at` is under the nozzle (X 0, Y -R).
    fn centre(&self, s: f64, at: f64) -> V3 {
        let a = self.angle(s) - self.angle(at);
        [self.r_mean * a.sin(), -self.r_mean * a.cos(), self.flat(s)[1]]
    }
    fn dist(&self, p: V3, at: f64) -> f64 {
        let (mut lo, mut hi) = (at - 2.5 * self.r, at + 2.5 * self.r);
        for _ in 0..40 {
            let (a, b) = (lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0);
            if dist(p, self.centre(a, at)) < dist(p, self.centre(b, at)) { hi = b } else { lo = a }
        }
        dist(p, self.centre((lo + hi) / 2.0, at))
    }
    fn point(&self, at: f64, th: f64, rho: f64) -> V3 {
        let (s, c) = self.lean(at).sin_cos();
        // The root is drawn out along the ring.
        let long = 1.0 + (self.root - 1.0) * (-at / self.stem).clamp(0.0, 1.0);
        let u = add(scale([0.0, 1.0, 0.0], th.cos()), scale([-s, 0.0, c], th.sin()));
        let o = self.centre(at, at);
        let (mut lo, mut hi) = (0.0, 4.0 * self.r + 1.0);
        for _ in 0..40 {
            let k = (lo + hi) / 2.0;
            if self.dist(add(o, scale(u, k)), at) < rho { lo = k } else { hi = k }
        }
        let k = (lo + hi) / 2.0;
        add(o, add(scale([0.0, 1.0, 0.0], th.cos() * k), scale([-s, 0.0, c], th.sin() * k * long)))
    }
    /// From a point of slice `to` down to the plane of slice `from`.
    fn gap(&self, p: V3, from: f64, to: f64) -> f64 {
        let (s, c) = (self.angle(to) - self.angle(from)).sin_cos();
        let q = sub([c * p[0] - s * p[1], s * p[0] + c * p[1], p[2]], self.centre(from, from));
        let (se, ce) = self.lean(from).sin_cos();
        q[0] * ce + q[2] * se
    }
}

pub fn spring(m: &MachineProfile, t: &Spring) -> Result<DirectJob, String> {
    let (c, g) = (&t.coil, Path::new(t));
    let r = m.extruder.retract;
    if t.bend < 2.0 * g.r || t.ring < 2.0 || t.stem < 2.0 {
        return Err("The bend must be at least one wire diameter, the ring and the stem at least 2 mm.".into());
    }
    let end = g.arc() + (t.height - g.r / g.climb.cos() - g.flat(g.arc())[1]) / g.climb.sin();
    if end <= g.arc() {
        return Err("Too low for a ring, a stem and a coil.".into());
    }
    let home = Joint { x: m.home[0], y: m.home[1], z: m.home[2], b: 0.0, c: 0.0 };
    let mut o = Writer { m, cur: home, cmds: Vec::new(), pass: 0, flow: m.extruder.flow };
    let fade = |z: f64| (1.0 - (z - 0.3) / 4.0).clamp(0.0, 1.0);
    // Table at C0 while anything touches the deck, so the measured height can be used directly.
    let deck = |x: f64, y: f64, z: f64| -> V3 { [x, y, z + m.table.deck.as_ref().map_or(0.0, |d| fade(z) * d.height([x, y], [x, y]))] };
    const BRIM: usize = 4;
    prime(&mut o, -(g.r_mean + g.r + BRIM as f64 * 0.65 + 25.0), &deck)?;

    // ---------------------------------------------------------------- the flat ring
    let layers = (t.ring / 0.3).round().max(1.0) as usize;
    let lh = t.ring / layers as f64;
    let n = (2.0 * g.r / 0.65).round().max(1.0) as usize;
    let w = 2.0 * g.r / n as f64;
    let first_r = g.r_mean - g.r + w / 2.0;
    o.cmds.push(Cmd::Comment("flat end turn: a full ring with a brim".into()));
    for k in 0..layers {
        let z = (k + 1) as f64 * lh;
        let extra = if k == 0 { BRIM as i64 } else { 0 };
        let mut radii: Vec<f64> = (-extra..n as i64 + extra).map(|i| first_r + i as f64 * w).collect();
        if k % 2 == 1 { radii.reverse(); }
        let (kind, v) = if k == 0 { (Kind::Brim, 15.0) } else { (Kind::Mandrel, 25.0) };
        // Every layer starts elsewhere, away from the stem.
        let from = 0.5 * PI + (k as f64 * 137.5).to_radians() % PI;
        for (i, &rad) in radii.iter().enumerate() {
            let parts = (2.0 * PI * rad / 1.5).ceil() as usize;
            let v3: Vec<V3> = (0..=parts).map(|q| {
                let a = from + 2.0 * PI * q as f64 / parts as f64;
                deck(rad * a.sin(), -rad * a.cos(), z)
            }).collect();
            let to = o.joint(v3[0], 0.0, 0.0);
            if k == 0 && i == 0 {
                let hop = Joint { z: o.cur.z + 2.0, ..o.cur };
                o.go(hop, Kind::Travel)?;
                o.go(Joint { z: hop.z, ..to }, Kind::Travel)?;
                o.go(to, Kind::Travel)?;
                o.e(r);
            } else {
                o.go(to, Kind::Step)?;
            }
            if i == 0 { o.group(kind, w, lh); }
            for q in 1..v3.len() {
                o.bead(v3[q - 1], v3[q], w, lh, v, kind)?;
            }
        }
        if k == 0 {
            o.cmds.push(Cmd::Raw("M106 S255".into()));
        }
    }

    // ---------------------------------------------------------------- stem, bend and coil in one piece
    let next = |s: f64| s + c.layer / (g.lean(s) - g.slope(s)).cos();
    let mut marks = vec![-t.stem];
    while *marks.last().unwrap() < end - 1e-9 {
        marks.push(next(*marks.last().unwrap()).min(end));
    }
    // A last sliver would be too thin to print.
    if marks.len() > 2 && marks[marks.len() - 1] - marks[marks.len() - 2] < 0.5 * c.layer {
        marks.pop();
    }
    let mut start = PI / 2.0;
    let (mut bh, mut wire_e, mut ideal, mut overhang) = ([f64::MAX, f64::MIN], 0.0, 0.0, 0.0f64);
    o.e(-r);
    o.cmds.push(Cmd::Comment("the wire: up from the ring, over into the coil, in one piece".into()));
    const REPEAT: usize = 36;
    let mut seen: HashMap<usize, (f64, Slice)> = HashMap::new();
    for (k, p) in marks.windows(2).enumerate() {
        let (from, to) = (p[0], p[1]);
        let inward = k % 2 == 0;
        // In the free coil every slice looks the same but for its start, and the starts repeat after 36 slices.
        let same = from - 2.5 * g.r >= g.arc() && k + 2 < marks.len();
        let z = g.flat(to)[1];
        let s = match seen.get(&(k % REPEAT)) {
            Some((z0, s)) if same => Slice { pts: s.pts.iter().map(|q| ([q.0[0], q.0[1], q.0[2] + z - z0], q.1, q.2)).collect() },
            _ => spiral(g.r, c.bead, start, inward, &|th, rho| g.point(to, th, rho), &|q| g.gap(q, from, to)),
        };
        if !inward {
            start += 100f64.to_radians();
        }
        let (b, turn) = (g.lean(to).to_degrees() - 90.0, -m.table.c_sign * g.angle(to).to_degrees());
        let at = o.joint(s.pts[0].0, b, turn);
        if k == 0 {
            let hop = Joint { z: o.cur.z + 2.0, ..o.cur };
            o.go(hop, Kind::Travel)?;
            o.go(Joint { z: hop.z, ..at }, Kind::Travel)?;
            o.go(at, Kind::Travel)?;
            o.e(r);
        } else {
            o.go(at, Kind::Step)?;
        }
        o.group(Kind::Wind, c.bead, c.layer);
        let len: f64 = s.pts.windows(2).map(|q| dist(q[0].0, q[1].0)).sum();
        let v = c.speed.min(len / c.slice_seconds);
        for i in 1..s.pts.len() {
            let (q, w, h) = s.pts[i];
            bh = [bh[0].min(h), bh[1].max(h)];
            if from >= g.arc() { wire_e += w * h * dist(s.pts[i - 1].0, q); }
            o.bead(s.pts[i - 1].0, q, w, h, v, Kind::Wind)?;
        }
        if from >= g.arc() { ideal += PI * g.r * g.r * (to - from); }
        if same { seen.entry(k % REPEAT).or_insert((z, s)); }
        overhang = overhang.max((g.lean(to) - g.slope(to)).to_degrees());
    }
    leave(&mut o)?;

    let last = *marks.last().unwrap();
    let turns = (g.angle(last) - g.angle(g.arc())) / (2.0 * PI);
    let rep = Report { slices: marks.len() - 1, volume_ratio: wire_e / ideal, bead_height: bh, overhang_deg: overhang,
        height: g.flat(last)[1] + g.r / g.climb.cos(), ..Default::default() };
    let what = vec![
        ("spring", format!("{:.1} mm tall, mean diameter {} mm, wire {} mm, right hand", rep.height, c.mean_diameter, c.wire)),
        ("shape", format!("flat ring {} mm high, then {turns:.2} free turns at a pitch of {} mm", t.ring, c.pitch)),
        ("method", format!("direct wire, nozzle {} deg above horizontal, slices of {} mm, no mandrel", c.elevation, c.layer)),
        ("not proven", "a tall free coil gives way more and more under the nozzle: watch the upper turns".to_string()),
    ];
    Ok(finish(o.cmds, m, c, "DIRECT WIRE SPRING: flat end turn, no mandrel", what, rep))
}

/// Stand clear of the print along the nozzle, then upright.
fn leave(o: &mut Writer) -> Result<(), String> {
    o.e(-o.m.extruder.retract);
    o.cmds.push(Cmd::Comment("back away along the nozzle, then stand the head up".into()));
    let (sb, cb) = o.cur.b.to_radians().sin_cos();
    let away = Joint { x: o.cur.x - 25.0 * sb, z: o.cur.z + 25.0 * cb, ..o.cur };
    o.go(away, Kind::Travel)?;
    // As high as there is room for.
    let away = Joint { z: (away.z + 40.0).min(o.m.z[1] - 1.0).max(away.z), ..away };
    o.go(away, Kind::Travel)?;
    o.go(Joint { b: 0.0, ..away }, Kind::Travel)?;
    o.go(Joint { x: o.m.x[1] - 5.0, b: 0.0, ..away }, Kind::Travel)
}

/// Lift, take up the belt slack and prime. Ends with the filament pulled back.
fn prime(o: &mut Writer, py: f64, deck: &dyn Fn(f64, f64, f64) -> V3) -> Result<(), String> {
    o.cmds.push(Cmd::Comment("take up the table's belt slack: it turns only one way from here on".into()));
    let lift = Joint { z: 30.0, ..o.cur };
    o.go(lift, Kind::Travel)?;
    o.go(Joint { c: 5.0, ..lift }, Kind::Travel)?;
    o.go(lift, Kind::Travel)?;
    o.cmds.push(Cmd::Comment("prime: two lines in front of the print".into()));
    let px = 35.0;
    let line = |x0: f64, x1: f64, y: f64| -> Vec<V3> { (0..=7).map(|i| deck(x0 + (x1 - x0) * i as f64 / 7.0, y, 0.3)).collect() };
    let mut p = line(-px, px, py);
    p.extend(line(px, -px, py - 0.9));
    let over = |o: &Writer, q: V3, up: f64| Joint { z: q[2] + up + o.m.table.top_z, ..o.joint(q, 0.0, 0.0) };
    let q = over(o, p[0], 5.0);
    o.go(Joint { z: 30.0, ..q }, Kind::Travel)?;
    o.go(q, Kind::Travel)?;
    o.go(over(o, p[0], 0.0), Kind::Travel)?;
    o.group(Kind::Prime, 0.85, 0.45);
    o.cmds.push(Cmd::Move { j: o.cur, e: 10.0, seconds: 4.0, kind: Kind::Retract, planned: None });
    for i in 1..p.len() {
        o.bead(p[i - 1], p[i], 0.85, 0.45, 15.0, Kind::Prime)?;
    }
    o.e(-o.m.extruder.retract);
    Ok(())
}

/// G-code, then every check on that finished text.
fn finish(cmds: Vec<Cmd>, m: &MachineProfile, t: &CoilTest, title: &str, what: Vec<(&str, String)>, mut rep: Report) -> DirectJob {
    let r = m.extruder.retract;
    let build = |min: Option<(f64, f64)>| {
        let mut l = what.clone();
        l.extend([
            ("material", format!("PLA, {} C", t.temp)),
            ("machine profile", m.name.clone()),
            ("generated", crate::job::today()),
        ]);
        if let Some((min, e)) = min {
            l.push(("estimated motion time", format!("{min:.0} min (without homing and heating)")));
            l.push(("estimated filament", format!("{:.2} m", e / 1000.0)));
        }
        let h = Header { lines: l.into_iter().map(|(a, b)| (a.to_string(), b)).collect() };
        post_direct(&cmds, m, title, &h, t.temp)
    };
    let (mut mv, _) = sim::parse(&build(None).text, m);
    sim::time_moves(&mut mv, m);
    let fil: f64 = mv.iter().map(|s| s.e).filter(|e| *e > 0.0).sum::<f64>() - 2.0 * r; // both retractions
    let post = build(Some((mv.last().map_or(0.0, |s| s.t1) / 60.0, fil)));
    let (mut moves, mut issues) = sim::parse(&post.text, m);
    issues.extend(sim::time_moves(&mut moves, m));
    let path = sim::compare(&cmds, 0.0, &post.map, &moves, m, &mut issues);

    rep.minutes = moves.last().map_or(0.0, |s| s.t1) / 60.0;
    rep.filament_mm = fil;
    rep.shortest_slice_s = f64::MAX;
    let mut slice = (0, 0.0);
    for s in &moves {
        rep.peak_table_speed = rep.peak_table_speed.max(s.v_c);
        if s.kind != Kind::Retract && s.e > 0.0 {
            rep.peak_flow = rep.peak_flow.max(s.v_e * m.filament_area());
        }
        if s.kind == Kind::Wind {
            if s.pass != slice.0 {
                if slice.0 > 0 { rep.shortest_slice_s = rep.shortest_slice_s.min(slice.1); }
                slice = (s.pass, 0.0);
            }
            slice.1 += s.t1 - s.t0;
        }
    }
    clearance(&moves, m, t.clearance, &mut rep, &mut issues);
    if rep.overhang_deg > 50.0 {
        issues.push(Issue::new(Severity::Critical, "overhang", format!("Slices would overhang by {:.0} deg.", rep.overhang_deg)));
    }
    DirectJob { text: post.text, moves, path, report: rep, issues }
}

/// Head against everything printed so far and against the deck. Works for hollow shapes: the print is kept as points.
fn clearance(mv: &[SimMove], m: &MachineProfile, need: f64, rep: &mut Report, issues: &mut Vec<Issue>) {
    const CELL: f64 = 0.7;
    let mut seen: HashSet<[i32; 3]> = HashSet::new();
    let mut done = Printed::default();
    rep.min_clearance = f64::MAX;
    rep.deck_clearance = f64::MAX;
    let mut hit: HashSet<String> = HashSet::new();
    let mut skipped = 0;
    for s in mv {
        let printing = s.kind != Kind::Retract && s.e > 0.0;
        // Within a slice the head moves a few mm: every fourth bead is enough. All other moves are followed closely.
        skipped += 1;
        if !printing || skipped >= 4 {
            skipped = 0;
            let len = (s.to.x - s.from.x).hypot(s.to.y - s.from.y).hypot(s.to.z - s.from.z).max((s.to.b - s.from.b).abs()).max((s.to.c - s.from.c).abs());
            let n = if printing { 1 } else { (len / 2.0).ceil().max(1.0) as usize };
            for i in 1..=n {
                let j = lerp(&s.from, &s.to, i as f64 / n as f64);
                pose(&j, &done, m, need, s.line, rep, issues, &mut hit);
            }
        }
        if printing {
            let n = (dist(tip_of(m, &s.from).0, tip_of(m, &s.to).0) / 0.5).ceil().max(1.0) as usize;
            for i in 0..=n {
                let t = tip_of(m, &lerp(&s.from, &s.to, i as f64 / n as f64)).0;
                if seen.insert(t.map(|v| (v / CELL).floor() as i32)) {
                    done.push(t);
                }
            }
        }
    }
}

/// Printed points in blocks, so that blocks far from the head can be skipped as a whole.
#[derive(Default)]
struct Printed {
    index: HashMap<[i32; 3], usize>,
    blocks: Vec<(V3, Vec<V3>)>,
}

impl Printed {
    const SIZE: f64 = 6.0;
    /// Half the diagonal of a block.
    const REACH: f64 = 5.2;
    fn push(&mut self, p: V3) {
        let k = p.map(|v| (v / Self::SIZE).floor() as i32);
        let i = *self.index.entry(k).or_insert_with(|| {
            self.blocks.push((k.map(|v| (v as f64 + 0.5) * Self::SIZE), Vec::new()));
            self.blocks.len() - 1
        });
        self.blocks[i].1.push(p);
    }
}

#[allow(clippy::too_many_arguments)]
fn pose(j: &Joint, done: &Printed, m: &MachineProfile, need: f64, line: usize, rep: &mut Report, issues: &mut Vec<Issue>, hit: &mut HashSet<String>) {
    /// Half a bead plus half a grid cell: printed material reaches this far around each point.
    const FAT: f64 = 0.45;
    let (sb, cb) = j.b.to_radians().sin_cos();
    let (st, ct) = (m.table.c_sign * j.c).to_radians().sin_cos();
    let pivot = [j.x - m.table.centre[0], j.y - m.table.centre[1], j.z + m.arm_z - m.table.top_z];
    for p in &m.head {
        // Lowest point over the deck.
        let low = if p.cylinder { -p.max[2] } else if p.tilt {
            [p.min[0], p.max[0]].iter().flat_map(|u| [p.min[2], p.max[2]].map(|w| u * sb + w * cb)).fold(f64::MAX, f64::min)
        } else { p.min[2] } + pivot[2];
        if low < rep.deck_clearance {
            rep.deck_clearance = low;
            rep.deck_clearance_part = p.name.clone();
        }
        if low < need && hit.insert(format!("deck {}", p.name)) {
            issues.push(Issue::new(Severity::Critical, "collision", format!("The {} comes within {low:.1} mm of the deck.", p.name)).at(line));
        }
    }
    // Part -> machine -> relative to the pivot -> head.
    let place = |q: &V3| {
        let w = [ct * q[0] - st * q[1], st * q[0] + ct * q[1], q[2]];
        let v = sub(w, pivot);
        (w, v, [v[0] * cb + v[2] * sb, v[1], -v[0] * sb + v[2] * cb])
    };
    // Signed distance to a head part, axis by axis.
    let apart = |p: &HeadPart, w: V3, v: V3, h: V3| {
        let e = if let Some(x) = p.x_world {
            [x[0] - m.table.centre[0] - w[0], w[0] - x[1] + m.table.centre[0], p.min[1] - v[1], v[1] - p.max[1], p.min[2] - v[2], v[2] - p.max[2]]
        } else {
            let k = if p.tilt { h } else { v };
            if p.cylinder {
                let g = k[0].hypot(k[2]) - p.max[0];
                [g, g, p.min[1] - k[1], k[1] - p.max[1], g, g]
            } else {
                [p.min[0] - k[0], k[0] - p.max[0], p.min[1] - k[1], k[1] - p.max[1], p.min[2] - k[2], k[2] - p.max[2]]
            }
        };
        [e[0].max(e[1]), e[2].max(e[3]), if p.cylinder { f64::MIN } else { e[4].max(e[5]) }]
    };
    let largest = |a: [f64; 3]| a[0].max(a[1]).max(a[2]);
    for (mid, points) in &done.blocks {
        let (w, v, h) = place(mid);
        // No point of the block can come nearer than its middle does, less the block's reach.
        if h[0].hypot(h[1]).hypot(h[2] + m.arm_z) > 6.0 + Printed::REACH
            && m.head.iter().all(|p| largest(apart(p, w, v, h)) > rep.min_clearance.max(need) + FAT + Printed::REACH) {
            continue;
        }
        for q in points {
            let (w, v, h) = place(q);
            // Nozzle cone, 45 deg, from just above the tip up to the sock.
            let up = h[2] + m.arm_z;
            if up > 0.5 && up < 2.5 && h[0].hypot(h[1]) < 0.5 + up - 0.4 && hit.insert("nozzle".into()) {
                issues.push(Issue::new(Severity::Critical, "collision", "The nozzle would touch the print beside its tip.").at(line));
            }
            for p in &m.head {
                let a = apart(p, w, v, h);
                let big = largest(a);
                if big > rep.min_clearance + FAT && big > need + FAT {
                    continue;
                }
                let g = if big > 0.0 { a.iter().map(|x| x.max(0.0).powi(2)).sum::<f64>().sqrt() } else { big } - FAT;
                if g < rep.min_clearance {
                    rep.min_clearance = g;
                    rep.min_clearance_part = p.name.clone();
                    rep.min_clearance_line = line;
                }
                if g < need && hit.insert(p.name.clone()) {
                    issues.push(Issue::new(Severity::Critical, "collision", format!("The {} comes within {g:.1} mm of the print (needs {need:.1}).", p.name)).at(line));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coil_test_is_clean_and_has_the_right_shape() {
        let (m, t) = (MachineProfile::frankenprinter(), CoilTest::default());
        let j = coil_test(&m, &t).unwrap();
        assert!(j.issues.is_empty(), "{:?}", j.issues);
        assert!(j.path.ok, "{:?}", j.path);
        let r = &j.report;
        assert!((r.volume_ratio - 1.0).abs() < 0.03, "{r:?}");
        assert!(r.min_clearance >= t.clearance && r.deck_clearance >= t.clearance, "{r:?}");
        assert!(r.shortest_slice_s >= t.slice_seconds && r.peak_flow < 6.0, "{r:?}");
        // Every bead of the wire, taken from the finished G-code, lies inside a plain helical tube, and the rim reaches its skin.
        let lead = t.pitch / (2.0 * PI);
        let (mut z0, mut far, mut n) = (f64::NAN, 0.0f64, 0);
        let mut last_c = 1.0;
        for s in j.moves.iter().filter(|s| s.kind == Kind::Wind && s.e > 0.0) {
            assert_eq!((s.from.c, s.from.b, s.to.b), (s.to.c, -45.0, -45.0), "the table stands still within a slice");
            assert!(s.to.c <= last_c, "the table turns one way only");
            last_c = s.to.c;
            let p = tip_of(&m, &s.to).0;
            // Part angle under the nozzle, from the table angle; the tip is within a fifth of a turn of it.
            let a0 = -s.to.c.to_radians();
            if z0.is_nan() {
                z0 = j.report.height - t.turns * t.pitch - t.wire / 2.0;
            }
            let d = (-400..=400).map(|i| {
                let a = a0 + i as f64 * 0.001;
                dist(p, [t.mean_diameter / 2.0 * a.sin(), -t.mean_diameter / 2.0 * a.cos(), z0 + lead * a])
            }).fold(f64::MAX, f64::min);
            assert!(d < t.wire / 2.0 - 0.25, "bead {d} from the wire centre, line {}", s.line);
            far = far.max(d);
            n += 1;
        }
        assert!(j.moves.iter().all(|s| s.to.z >= 0.0));
        assert!(n > 5000 && far > t.wire / 2.0 - 0.35, "{n} {far}");
    }

    #[test]
    fn coils_that_are_too_close_are_refused() {
        let m = MachineProfile::frankenprinter();
        let j = coil_test(&m, &CoilTest { pitch: 8.0, layer: 0.3, ..Default::default() }).unwrap();
        assert!(j.issues.iter().any(|i| i.code == "collision"), "{:?}", j.report);
    }

    #[test]
    fn spring_stands_on_a_flat_ring_and_is_one_piece() {
        let (m, t) = (MachineProfile::frankenprinter(), Spring { height: 60.0, ..Default::default() });
        let j = spring(&m, &t).unwrap();
        assert!(j.issues.is_empty(), "{:?}", j.issues);
        assert!(j.path.ok, "{:?}", j.path);
        let (r, c, g) = (&j.report, &t.coil, Path::new(&t));
        assert!((r.volume_ratio - 1.0).abs() < 0.03 && r.overhang_deg < 25.0, "{r:?}");
        assert!(r.min_clearance >= c.clearance && r.deck_clearance >= c.clearance && r.shortest_slice_s >= c.slice_seconds, "{r:?}");
        assert!(r.bead_height[0] > 0.15 && r.bead_height[1] < 0.31, "{r:?}");
        assert!(j.moves.iter().all(|s| s.to.z >= -0.5), "the carriage stays up");

        // The ring goes all the way round, and its top is where the stem starts.
        let printed = |k: Kind| j.moves.iter().filter(move |s| s.kind == k && s.e > 0.0);
        let mut round = [false; 72];
        let mut top = 0.0f64;
        for s in printed(Kind::Mandrel) {
            let p = tip_of(&m, &s.to).0;
            assert!((p[0].hypot(p[1]) - 20.0).abs() < 3.0);
            top = top.max(p[2]);
            if p[2] > t.ring - 0.01 { round[(p[1].atan2(p[0]).to_degrees().rem_euclid(360.0) / 5.0) as usize % 72] = true; }
        }
        assert!((top - t.ring).abs() < 0.01 && round.iter().all(|x| *x), "{top} {round:?}");

        // Taken from the finished G-code: every bead of the wire lies in the wire, and the table turns one way only.
        let (mut last_c, mut low, mut high, mut root) = (0.0, f64::MAX, 0.0f64, 0.0f64);
        for s in printed(Kind::Wind) {
            assert_eq!((s.from.c, s.from.b), (s.to.c, s.to.b), "table and tilt stand still within a slice");
            assert!(s.to.c <= last_c);
            last_c = s.to.c;
            let p = tip_of(&m, &s.to).0;
            (low, high) = (low.min(p[2]), high.max(p[2]));
            let near = (0..=(140.0 + 10.0) as usize * 10).map(|i| {
                let s = -t.stem + i as f64 * 0.2;
                let ([_, z], a) = (g.flat(s), g.angle(s));
                dist(p, [20.0 * a.sin(), -20.0 * a.cos(), z])
            }).fold(f64::MAX, f64::min);
            if p[2] < t.ring + t.stem { root = root.max(near) } else { assert!(near < 2.76, "bead {near} from the wire centre, line {}", s.line); }
        }
        assert!(low - t.ring < 0.3 && low > t.ring, "first slice lies on the ring: {low}");
        assert!((high - t.height).abs() < 0.8, "{high}");
        assert!(root > 5.5 && root < 6.4, "drawn out root: {root}");
    }

    #[test]
    fn springs_that_cannot_be_printed_are_refused() {
        let m = MachineProfile::frankenprinter();
        assert!(spring(&m, &Spring { height: 20.0, ..Default::default() }).is_err());
        assert!(spring(&m, &Spring { bend: 4.0, ..Default::default() }).is_err());
        let tight = Spring { height: 50.0, coil: CoilTest { pitch: 8.0, elevation: 30.0, ..Default::default() }, ..Default::default() };
        assert!(spring(&m, &tight).unwrap().issues.iter().any(|i| i.code == "collision"));
    }
}
