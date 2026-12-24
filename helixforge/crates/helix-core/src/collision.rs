//! Head against deck, mandrel and wound beads, along the whole parsed motion.
//!
//! Everything printed is round about the C axis, so it is stored as the outer radius per height
//! and direction. Hollow insides count as solid, which errs on the safe side.
use crate::machine::MachineProfile;
use crate::sim::{lerp, tip_of, SimMove};
use crate::toolpath::Kind;
use crate::{Issue, Severity};
use serde::Serialize;

const NPHI: usize = 120;
const DZ: f64 = 0.1;
/// Share of a bead's width that must rest on something. Planned edge beads overlap by about half.
pub const MIN_SUPPORT: f64 = 1.0 / 3.0;

#[derive(Clone)]
struct Field {
    r: Vec<f32>,
    nz: usize,
    max_r: f64,
    max_z: f64,
    /// Bead just laid in the current direction bin. It must not count as its own support.
    fresh: Vec<(usize, f64, f64, f64)>,
}

impl Field {
    fn new(h: f64) -> Self {
        let nz = (h / DZ).ceil() as usize + 5;
        Field { r: vec![0.0; nz * NPHI], nz, max_r: 0.0, max_z: 0.0, fresh: Vec::new() }
    }
    fn iphi(phi: f64) -> usize {
        ((phi / 360.0).rem_euclid(1.0) * NPHI as f64) as usize % NPHI
    }
    fn at(&self, phi: f64, z: f64) -> f64 {
        if z < 0.0 { return 0.0; }
        let i = (z / DZ) as usize;
        if i >= self.nz { 0.0 } else { self.r[i * NPHI + Self::iphi(phi)] as f64 }
    }
    /// The nozzle is now at `phi`: beads laid in other bins become part of the printed body.
    fn settle(&mut self, phi: f64) {
        let k = Self::iphi(phi);
        for (b, z0, z1, r) in std::mem::take(&mut self.fresh) {
            if b == k { self.fresh.push((b, z0, z1, r)); } else { self.write(b, z0, z1, r); }
        }
    }
    fn fill(&mut self, phi: f64, z0: f64, z1: f64, r: f64) {
        self.fresh.push((Self::iphi(phi), z0, z1, r));
    }
    fn write(&mut self, k: usize, z0: f64, z1: f64, r: f64) {
        let a = (z0.max(0.0) / DZ).round() as usize;
        let b = ((z1 / DZ).round() as usize).max(a + 1);
        for i in a..b.min(self.nz) {
            let v = &mut self.r[i * NPHI + k];
            *v = v.max(r as f32);
        }
        self.max_r = self.max_r.max(r);
        self.max_z = self.max_z.max(z1);
    }
}

struct Part {
    name: String,
    tilt: bool,
    x_world: Option<[f64; 2]>,
    centre: [f64; 3],
    radius: f64,
    nozzle: bool,
    /// Surface points in small groups, each with a ball around it: (centre, radius, points).
    groups: Vec<([f64; 3], f64, Vec<[f64; 3]>)>,
}

fn group(pts: Vec<[f64; 3]>) -> Vec<([f64; 3], f64, Vec<[f64; 3]>)> {
    let mut cells: std::collections::BTreeMap<[i64; 3], Vec<[f64; 3]>> = Default::default();
    for p in pts {
        cells.entry(p.map(|x| (x / 14.0).floor() as i64)).or_default().push(p);
    }
    cells.into_values().map(|v| {
        let c = [0, 1, 2].map(|i| {
            let (a, b) = v.iter().fold((f64::MAX, f64::MIN), |m, p| (m.0.min(p[i]), m.1.max(p[i])));
            (a + b) / 2.0
        });
        let r = v.iter().map(|p| crate::vec3::dist(*p, c)).fold(0.0, f64::max);
        (c, r, v)
    }).collect()
}

fn parts(m: &MachineProfile) -> Vec<Part> {
    let grid = |a: f64, b: f64| -> Vec<f64> {
        let n = ((b - a) / 3.0).ceil().max(1.0) as usize;
        (0..=n).map(|i| a + (b - a) * i as f64 / n as f64).collect()
    };
    let mut v: Vec<Part> = m.head.iter().map(|h| {
        let (mut lo, mut hi) = (h.min, h.max);
        if let Some(x) = h.x_world {
            // Only the stretch near the table matters.
            lo[0] = x[0].max(-m.table.radius - 20.0);
            hi[0] = x[1].min(m.table.radius + 20.0);
        }
        let mut pts = Vec::new();
        let (gu, gy, gw) = (grid(lo[0], hi[0]), grid(lo[1], hi[1]), grid(lo[2], hi[2]));
        let (cu, cw, r) = ((lo[0] + hi[0]) / 2.0, (lo[2] + hi[2]) / 2.0, (hi[0] - lo[0]) / 2.0);
        for (i, u) in gu.iter().enumerate() {
            for (j, y) in gy.iter().enumerate() {
                for (k, w) in gw.iter().enumerate() {
                    let face = i == 0 || j == 0 || k == 0 || i == gu.len() - 1 || j == gy.len() - 1 || k == gw.len() - 1;
                    if !h.cylinder && face {
                        pts.push([*u, *y, *w]);
                    }
                }
            }
        }
        if h.cylinder {
            for y in &gy {
                for a in 0..72 {
                    let (s, c) = (a as f64 * 5f64.to_radians()).sin_cos();
                    pts.push([cu + r * c, *y, cw + r * s]);
                }
            }
        }
        let centre = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
        let radius = (0..3).map(|i| ((hi[i] - lo[i]) / 2.0).powi(2)).sum::<f64>().sqrt();
        Part { name: h.name.clone(), tilt: h.tilt, x_world: h.x_world, groups: group(pts), centre, radius, nozzle: false }
    }).collect();
    // Nozzle cone up to the sock, 45 deg assumed. The tip itself is meant to touch.
    let mut pts = Vec::new();
    for w in [0.6, 1.2, 1.8, 2.4] {
        for a in 0..16 {
            let (s, c) = (a as f64 * 22.5f64.to_radians()).sin_cos();
            pts.push([(0.5 + w) * c, (0.5 + w) * s, -m.arm_z + w]);
        }
    }
    v.push(Part { name: "nozzle".into(), tilt: true, x_world: None, groups: group(pts), centre: [0.0, 0.0, -m.arm_z + 1.5], radius: 3.5, nozzle: true });
    v
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct CollisionReport {
    pub poses: usize,
    pub collisions: usize,
    /// Smallest distance between the head (without the nozzle cone) and anything printed.
    pub min_clearance: f64,
    pub min_clearance_part: String,
    /// Smallest share of a bead's width that rests on something.
    pub min_support: f64,
    /// mm of bead with less than `MIN_SUPPORT` of its width on something.
    pub unsupported_mm: f64,
    pub longest_unsupported_mm: f64,
}

/// Lay the bead of one move into the field. `seen` gets (length, share of the width that rests on something).
fn deposit(field: &mut Field, m: &MachineProfile, s: &SimMove, mut seen: impl FnMut(f64, f64)) {
    if !matches!(s.kind, Kind::Prime | Kind::Brim | Kind::Mandrel | Kind::Wind) || s.w <= 0.0 {
        return;
    }
    // Finer than the 3 deg bins, so rounding at a bin edge can never skip one.
    let n = ((s.to.c - s.from.c).abs() / 2.0).ceil().max(1.0) as usize;
    let mut prev = tip_of(m, &s.from).0;
    for i in 1..=n {
        let j = lerp(&s.from, &s.to, i as f64 / n as f64);
        let (t, _) = tip_of(m, &j);
        let phi = t[1].atan2(t[0]).to_degrees();
        let r = t[0].hypot(t[1]);
        field.settle(phi);
        let step = crate::vec3::dist(prev, t);
        prev = t;
        let flat = j.b.abs() < 45.0;
        const N: usize = 12;
        let across = |hit: &dyn Fn(f64) -> bool| {
            (0..N).filter(|k| hit(((*k as f64 + 0.5) / N as f64 - 0.5) * s.w)).count() as f64 / N as f64
        };
        let held = if flat {
            // First layer rests on the deck; later ones on the middle of the layer below.
            if t[2] <= s.h + 0.35 { 1.0 } else {
                let below = field.at(phi, t[2] - 1.5 * s.h);
                across(&|o| below >= r + o)
            }
        } else {
            // The bead lies on its side: its width runs along Z, its underside faces the axis.
            across(&|o| field.at(phi, t[2] + o) > r - s.h - 0.15)
        };
        seen(step, held);
        if flat {
            field.fill(phi, t[2] - s.h, t[2], r + s.w / 2.0);
        } else {
            field.fill(phi, t[2] - s.w / 2.0, t[2] + s.w / 2.0, r);
        }
    }
}

struct Hit {
    part: usize,
    gap: f64,
    deck: bool,
    line: usize,
}

#[derive(Default)]
struct Swept {
    poses: usize,
    collisions: usize,
    best: Option<(f64, usize)>,
    hits: Vec<Hit>,
    clear: Vec<f32>,
}

/// Check the head along `mv`, starting from what is already printed in `field`.
fn sweep<const FAST: bool>(mv: &[SimMove], m: &MachineProfile, ps: &[Part], margin: f64, dry: bool, mut field: Field) -> Swept {
    let mut o = Swept::default();
    let deck2 = m.table.radius.powi(2);
    for s in mv {
        let dc = (s.to.c - s.from.c).abs();
        let dl = (s.to.x - s.from.x).hypot(s.to.y - s.from.y).hypot(s.to.z - s.from.z);
        let n = (dc / 12.0).max(dl / 2.0).max((s.to.b - s.from.b).abs() / 2.0).ceil().max(1.0) as usize;
        let mut local = 99.0f64;
        for i in 1..=n {
            let j = lerp(&s.from, &s.to, i as f64 / n as f64);
            o.poses += 1;
            let (sb, cb) = j.b.to_radians().sin_cos();
            let turn = (-m.table.c_sign * j.c).to_radians();
            let pivot = [j.x - m.table.centre[0], j.y - m.table.centre[1], j.z + m.arm_z - m.table.top_z];
            for (pi, p) in ps.iter().enumerate() {
                let world = |q: &[f64; 3]| -> [f64; 3] {
                    if p.tilt {
                        [pivot[0] + q[0] * cb - q[2] * sb, pivot[1] + q[1], pivot[2] + q[0] * sb + q[2] * cb]
                    } else if p.x_world.is_some() {
                        [q[0] - m.table.centre[0], pivot[1] + q[1], pivot[2] + q[2]]
                    } else {
                        [pivot[0] + q[0], pivot[1] + q[1], pivot[2] + q[2]]
                    }
                };
                let need = if p.nozzle { 0.0 } else { margin };
                // Nothing within the ball can be closer than this. Skipping is exact: it only
                // drops points that can neither collide nor lower the smallest clearance.
                let floor = |c: [f64; 3], rad: f64| (c[2] - rad).min(c[0].hypot(c[1]) - rad - field.max_r);
                let skip = |c: &[f64; 3], rad: f64, local: f64| {
                    let f = floor(world(c), rad);
                    f >= need && (p.nozzle || f >= local)
                };
                if FAST && skip(&p.centre, p.radius, local) {
                    continue;
                }
                for (gc, gr, pts) in &p.groups {
                  if FAST && skip(gc, *gr, local) {
                      continue;
                  }
                  for q in pts {
                    let w = world(q);
                    let r2 = w[0] * w[0] + w[1] * w[1];
                    let mut gap = f64::MAX;
                    let mut deck = false;
                    if !p.nozzle && r2 < deck2 {
                        gap = w[2];
                        deck = true;
                    }
                    if w[2] < field.max_z + need {
                        let phi = (w[1].atan2(w[0]) + turn).to_degrees();
                        // Look a margin up and down, so clearance above and below counts too.
                        let r = field.at(phi, w[2]).max(field.at(phi, w[2] - need)).max(field.at(phi, w[2] + need));
                        if r > 0.0 && r2.sqrt() - r < gap {
                            gap = r2.sqrt() - r;
                            deck = false;
                        }
                    }
                    if gap < need - 1e-6 {
                        o.collisions += 1;
                        if !o.hits.iter().any(|h| h.part == pi) {
                            o.hits.push(Hit { part: pi, gap, deck, line: s.line });
                        }
                    }
                    if !p.nozzle && gap < local {
                        local = gap;
                        if o.best.map_or(true, |b| gap < b.0) {
                            o.best = Some((gap, pi));
                        }
                    }
                  }
                }
            }
        }
        o.clear.push(local.min(99.0) as f32);
        if !dry {
            deposit(&mut field, m, s, |_, _| {});
        }
    }
    o
}

/// `clear` receives the smallest clearance for each move.
pub fn check(mv: &[SimMove], m: &MachineProfile, margin: f64, dry_lift: f64, clear: &mut Vec<f32>, issues: &mut Vec<Issue>) -> CollisionReport {
    run_check(mv, m, margin, dry_lift, clear, issues, false)
}

/// `exact` = test every point without skipping; only used to prove that skipping changes nothing.
fn run_check(mv: &[SimMove], m: &MachineProfile, margin: f64, dry_lift: f64, clear: &mut Vec<f32>, issues: &mut Vec<Issue>, exact: bool) -> CollisionReport {
    let ps = parts(m);
    let top = mv.iter().filter(|s| s.kind != Kind::Travel).map(|s| tip_of(m, &s.to).0[2]).fold(0.0, f64::max);
    let mut field = Field::new(top + 2.0);
    let mut rep = CollisionReport { min_clearance: f64::MAX, min_support: 1.0, ..Default::default() };
    let dry = dry_lift > 0.0;

    // First lay all beads in order, keeping a copy of the part at the start of every block.
    // The blocks can then be checked side by side.
    let blocks = std::thread::available_parallelism().map_or(4, |n| n.get()).saturating_sub(1).clamp(1, 12) * 4;
    let size = mv.len().div_ceil(blocks).max(200);
    let mut starts = Vec::new();
    let (mut run, mut first_gap) = (0.0, None);
    for (i, s) in mv.iter().enumerate() {
        if i % size == 0 {
            starts.push(std::sync::Mutex::new(Some(field.clone())));
        }
        if !dry {
            deposit(&mut field, m, s, |len, held| {
                rep.min_support = rep.min_support.min(held);
                if held >= MIN_SUPPORT {
                    run = 0.0;
                } else {
                    run += len;
                    rep.unsupported_mm += len;
                    rep.longest_unsupported_mm = rep.longest_unsupported_mm.max(run);
                    first_gap.get_or_insert(s.line);
                }
            });
        }
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done: std::sync::Mutex<Vec<(usize, Swept)>> = Default::default();
    std::thread::scope(|t| {
        for _ in 0..(blocks / 4).min(starts.len()) {
            t.spawn(|| loop {
                let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(f) = starts.get(k) else { return };
                let f = f.lock().unwrap().take().expect("each block is taken once");
                let part = &mv[k * size..((k + 1) * size).min(mv.len())];
                let r = if exact { sweep::<false>(part, m, &ps, margin, dry, f) } else { sweep::<true>(part, m, &ps, margin, dry, f) };
                done.lock().unwrap().push((k, r));
            });
        }
    });
    let mut done = done.into_inner().unwrap();
    done.sort_by_key(|d| d.0);
    let mut seen: Vec<usize> = Vec::new();
    clear.clear();
    for (_, r) in done {
        rep.poses += r.poses;
        rep.collisions += r.collisions;
        clear.extend(r.clear);
        if let Some((g, p)) = r.best.filter(|b| b.0 < rep.min_clearance) {
            rep.min_clearance = g;
            rep.min_clearance_part = ps[p].name.clone();
        }
        for h in r.hits {
            if !seen.contains(&h.part) {
                seen.push(h.part);
                issues.push(Issue::new(Severity::Critical, "collision", format!("The {} comes within {:.1} mm of {} (needs {:.1}).",
                    ps[h.part].name, h.gap, if h.deck { "the deck" } else { "the part" }, if ps[h.part].nozzle { 0.0 } else { margin })).at(h.line));
            }
        }
    }
    if rep.longest_unsupported_mm > 2.0 {
        issues.push(Issue::new(Severity::Critical, "unsupported", format!(
            "{:.0} mm of bead would have less than a third of its width resting on something (longest stretch {:.1} mm).", rep.unsupported_mm, rep.longest_unsupported_mm))
            .at(first_gap.unwrap_or(0)));
    }
    if rep.min_clearance == f64::MAX {
        rep.min_clearance = 99.0;
    }
    rep
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::parse;

    const HEAD: &str = "G28\nMANUAL_STEPPER STEPPER=tilt GCODE_AXIS=B LIMIT_VELOCITY=60 LIMIT_ACCEL=300\nMANUAL_STEPPER STEPPER=turntable GCODE_AXIS=C LIMIT_VELOCITY=90 LIMIT_ACCEL=300\nG90\nM83\n";
    fn run(body: &str) -> (CollisionReport, Vec<Issue>) {
        let m = MachineProfile::frankenprinter();
        let (v, mut i) = parse(&format!("{HEAD}{body}"), &m);
        assert!(i.is_empty(), "{i:?}");
        let r = check(&v, &m, 0.8, 0.0, &mut Vec::new(), &mut i);
        (r, i)
    }

    #[test]
    fn tilting_low_over_the_deck_is_caught() {
        assert!(run("G1 X0 Y0 F3000\nG1 B-85 F600\n").1.is_empty(), "Z25 is known to be safe on the printer");
        // The sock corner sits 44 mm from the pivot, which is only 43 mm up here.
        assert!(run("G1 X0 Y0 F3000\nG1 Z-2.9 F600\nG1 B-20 F600\n").1.iter().any(|i| i.code == "collision"));
    }

    #[test]
    fn driving_the_head_into_a_mandrel_is_caught() {
        // A 20 mm tall ring of radius 10, then the upright head at Z5 moves through it.
        let mut g = String::from("G1 X10 Y0 F3000\n;TYPE:MANDREL PASS:1 W:0.6 H:0.3\n");
        for i in 1..=60 {
            g += &format!("G1 Z{} F600 ; travel\nG1 C{} E1 F3000\n", 0.3 * i as f64, 360 * i);
        }
        let (r, i) = run(&format!("{g}G1 Z30 F600 ; travel\n"));
        assert!(i.is_empty(), "{i:?}");
        assert_eq!(r.unsupported_mm, 0.0);
        let (_, i) = run(&format!("{g}G1 Z30 F600 ; travel\nG1 X60 F3000 ; travel\nG1 Z8 F600 ; travel\nG1 X15 F3000 ; travel\n"));
        assert!(i.iter().any(|i| i.code == "collision" && i.message.contains("part")), "{i:?}");
    }

    #[test]
    fn skipping_far_points_changes_nothing() {
        let mut p = crate::project::Project::default();
        p.spec.total_coils = 4.0;
        p.spec.free_length = 25.0;
        for clearance in [0.8, 2.5] {
            // 2.5 mm is more than this head has, so real collisions are compared too.
            let c = p.spec.build().unwrap();
            let j = crate::job::run(&p, &c, crate::toolpath::Scope::Full).unwrap();
            let part = &j.moves[j.moves.len() - 4000..];
            let run = |exact| {
                let (mut cl, mut is) = (Vec::new(), Vec::new());
                let r = run_check(part, &p.machine, clearance, 0.0, &mut cl, &mut is, exact);
                (format!("{r:?} {is:?}"), cl)
            };
            let (a, b) = (run(true), run(false));
            assert_eq!(a, b);
            assert_eq!(a.0.contains("collisions: 0,"), clearance < 1.0, "{}", a.0);
        }
    }

    #[test]
    fn wound_bead_needs_something_under_it() {
        // Mandrel of radius 10 up to Z60, then one lying bead at different radii and heights.
        let m = MachineProfile::frankenprinter();
        let mut g = String::from(";TYPE:MANDREL PASS:1 W:0.6 H:0.3\nG1 X9.7 Y0 F3000 ; travel\n");
        for i in 1..=200 {
            g += &format!("G1 Z{:.1} F600 ; travel\nG1 C{} E1 F3000\n", 0.3 * i as f64, 360 * i);
        }
        g += "G1 X60 F3000 ; travel\n";
        let wind = |r: f64, z: f64| {
            let j = crate::kinematics::inverse(&m, [r, 0.0, z], [85f64.to_radians().sin(), 0.0, 85f64.to_radians().cos()], 72000.0).unwrap();
            let body = format!("{g}G1 Z{:.4} F600 ; travel\nG1 B{:.4} F600 ; travel\nG1 X{:.4} F600 ; travel\n;TYPE:WIND PASS:2 W:0.6 H:0.25\nG1 C{:.4} E1 F600\n",
                j.z, j.b, j.x, j.c + 360.0);
            run(&body).0
        };
        let on = wind(10.25, 50.0);
        assert!(on.min_support > 0.99 && on.unsupported_mm == 0.0, "{on:?}");
        let off = wind(11.25, 50.0); // 1 mm of air below
        assert!(off.min_support == 0.0 && off.longest_unsupported_mm > 60.0, "{off:?}");
        let edge = wind(10.25, 60.0); // half over the end of the mandrel
        assert!((edge.min_support - 0.5).abs() < 0.2, "{edge:?}");
        let past = wind(10.25, 60.25);
        assert!(past.unsupported_mm > 60.0, "{past:?}");
    }

    #[test]
    fn printing_in_mid_air_is_caught() {
        let (r, i) = run(";TYPE:MANDREL PASS:1 W:0.6 H:0.3\nG1 X10 Y0 F3000 ; travel\nG1 Z20 F600 ; travel\nG1 C360 E1 F3000\n");
        assert!(r.longest_unsupported_mm > 60.0);
        assert!(i.iter().any(|i| i.code == "unsupported"));
    }
}

