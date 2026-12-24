//! Independent check of finished G-code: parse the text, rebuild the motion with a separate
//! forward model, and time it with a port of Klipper's look-ahead planner.
use crate::kinematics::Joint;
use crate::machine::MachineProfile;
use crate::toolpath::{Cmd, Kind};
use crate::vec3::*;
use crate::{Issue, Severity};
use serde::Serialize;

#[derive(Clone, Debug)]
pub struct SimMove {
    pub line: usize,
    pub from: Joint,
    pub to: Joint,
    pub e: f64,
    /// mm/min as written.
    pub f: f64,
    pub kind: Kind,
    pub pass: usize,
    pub w: f64,
    pub h: f64,
    /// Motion stops before this move (temperature wait, pause, macro).
    pub stop_before: bool,
    // Filled by `time_moves`.
    pub t0: f64,
    pub t1: f64,
    /// Peak axis speeds.
    pub v_c: f64,
    pub v_b: f64,
    pub v_e: f64,
    pub a_c: f64,
    pub a_b: f64,
}

/// Macros of this printer that take part in a job, and what they do to the simulated state.
const PASSIVE: [&str; 11] = ["M104", "M106", "M107", "_CHECK_TILT_READY", "BED_MESH_CLEAR", "MANUAL_STEPPER", "SET_IDLE_TIMEOUT",
                             "M109", "M400", "G4", "COLOR_CHANGE"];

pub fn parse(text: &str, m: &MachineProfile) -> (Vec<SimMove>, Vec<Issue>) {
    let mut out = Vec::new();
    let mut issues = Vec::new();
    let mut pos: Option<Joint> = None;
    let (mut z_off, mut f) = (0.0, 0.0);
    let (mut abs, mut e_rel) = (true, false);
    let (mut kind, mut pass, mut w, mut h) = (Kind::Travel, 0, 0.0, 0.0);
    let mut stop = true;
    let mut limits = [false; 2];
    let bad = |issues: &mut Vec<Issue>, n: usize, msg: String| issues.push(Issue::new(Severity::Critical, "gcode", msg).at(n));
    for (i, raw) in text.lines().enumerate() {
        let n = i + 1;
        if let Some(t) = raw.strip_prefix(";TYPE:") {
            let mut it = t.split_whitespace();
            let tag = it.next().unwrap_or("");
            kind = Kind::ALL.into_iter().find(|k| k.tag() == tag).unwrap_or(Kind::Travel);
            for p in it {
                if let Some((k, v)) = p.split_once(':') {
                    let v: f64 = v.parse().unwrap_or(0.0);
                    match k { "PASS" => pass = v as usize, "W" => w = v, "H" => h = v, _ => {} }
                }
            }
            continue;
        }
        let is_travel = raw.ends_with("; travel");
        let code = raw.split(';').next().unwrap_or("").trim();
        if code.is_empty() {
            continue;
        }
        let mut words = code.split_whitespace();
        let cmd = words.next().unwrap();
        let rest: Vec<&str> = words.collect();
        match cmd {
            "G90" => abs = true,
            "G91" => abs = false,
            "M83" => e_rel = true,
            "M82" => e_rel = false,
            "G92" => {
                if rest != ["E0"] {
                    bad(&mut issues, n, format!("G92 {} is not supported by the simulator.", rest.join(" ")));
                }
            }
            "G28" => {
                pos = Some(Joint { x: m.home[0], y: m.home[1], z: m.home[2], b: 0.0, c: 0.0 });
                stop = true;
            }
            "SET_GCODE_OFFSET" => {
                for p in &rest {
                    if let Some(v) = p.strip_prefix("Z=") {
                        z_off = v.parse().unwrap_or(f64::NAN);
                    } else if !matches!(*p, "MOVE=0" | "X=0" | "Y=0") {
                        bad(&mut issues, n, format!("SET_GCODE_OFFSET {p} is not supported."));
                    }
                }
            }
            "G0" | "G1" => {
                let Some(from) = pos else {
                    bad(&mut issues, n, "Move before homing.".into());
                    return (out, issues);
                };
                if !abs || !e_rel {
                    bad(&mut issues, n, "Moves need absolute axes (G90) and relative extrusion (M83).".into());
                    return (out, issues);
                }
                let (mut to, mut e) = (from, 0.0);
                for p in &rest {
                    let (a, v) = p.split_at(1);
                    let Some(v) = v.parse::<f64>().ok().filter(|v| v.is_finite()) else {
                        bad(&mut issues, n, format!("Cannot read \"{p}\"."));
                        continue;
                    };
                    match a {
                        "X" => to.x = v,
                        "Y" => to.y = v,
                        "Z" => to.z = v + z_off,
                        "B" => to.b = v,
                        "C" => to.c = v,
                        "E" => e = v,
                        "F" => f = v,
                        _ => bad(&mut issues, n, format!("Unknown axis word \"{p}\".")),
                    }
                }
                if !(f > 0.0) {
                    bad(&mut issues, n, "Move without a feed rate.".into());
                    return (out, issues);
                }
                if let Some(x) = crate::kinematics::limit_error(m, &to) {
                    bad(&mut issues, n, x);
                }
                let xyz = from.x != to.x || from.y != to.y || from.z != to.z || from.b != to.b || from.c != to.c;
                let k = if !xyz { Kind::Retract } else if e > 0.0 || (!is_travel && kind != Kind::Travel && moved_far(&from, &to)) { kind }
                        else if is_travel { Kind::Travel } else { Kind::Step };
                out.push(SimMove { line: n, from, to, e, f, kind: k, pass, w, h, stop_before: stop, t0: 0.0, t1: 0.0,
                                   v_c: 0.0, v_b: 0.0, v_e: 0.0, a_c: 0.0, a_b: 0.0 });
                pos = Some(to);
                stop = false;
            }
            _ if PASSIVE.contains(&cmd) => {
                if cmd == "MANUAL_STEPPER" && code.contains("LIMIT_VELOCITY=") && code.contains("LIMIT_ACCEL=") {
                    if code.contains("GCODE_AXIS=B") { limits[0] = true }
                    if code.contains("GCODE_AXIS=C") { limits[1] = true }
                }
                if !matches!(cmd, "M106" | "M107" | "M104" | "SET_IDLE_TIMEOUT") {
                    stop = true;
                }
            }
            _ => bad(&mut issues, n, format!("Command \"{cmd}\" is not known to work on this printer.")),
        }
    }
    if !out.is_empty() && limits != [true, true] {
        issues.push(Issue::new(Severity::Critical, "rotary-limits", "B and C are not registered with speed and acceleration limits; the table motor would stall."));
    }
    (out, issues)
}

/// Dry runs carry no E, so extruding moves are recognised by turning the table.
fn moved_far(a: &Joint, b: &Joint) -> bool {
    (a.c - b.c).abs() > 1e-3
}

struct Km {
    d: f64,
    kinematic: bool,
    r: [f64; 6],
    accel: f64,
    start2: f64,
    cruise2: f64,
    delta2: f64,
    mcr_start2: f64,
    mcr_delta2: f64,
}

/// Port of klippy `toolhead.py` Move / LookAheadQueue, `extruder.py` and `manual_stepper.py` checks.
pub fn time_moves(mv: &mut [SimMove], m: &MachineProfile) -> Vec<Issue> {
    let mo = &m.motion;
    let ex = &m.extruder;
    let mut issues = Vec::new();
    let jd = mo.square_corner_velocity.powi(2) * (2f64.sqrt() - 1.0) / mo.max_accel;
    let mcr = mo.max_accel * (1.0 - mo.min_cruise_ratio);
    let area = m.filament_area();
    let ratio = ex.max_cross_section / area;
    let def_ratio = 4.0 * ex.nozzle_diameter.powi(2) / area;
    let (ev, ea) = (mo.max_velocity * def_ratio, mo.max_accel * def_ratio);
    let mut q: Vec<Km> = Vec::with_capacity(mv.len());
    for s in mv.iter() {
        let ax = [s.to.x - s.from.x, s.to.y - s.from.y, s.to.z - s.from.z, s.e, s.to.b - s.from.b, s.to.c - s.from.c];
        let mut d = (ax[0] * ax[0] + ax[1] * ax[1] + ax[2] * ax[2]).sqrt();
        let kinematic = d >= 1e-9;
        let mut v = s.f / 60.0;
        let mut accel = mo.max_accel;
        if kinematic {
            v = v.min(mo.max_velocity);
        } else {
            d = ax[3].abs().max(ax[4].abs()).max(ax[5].abs());
            accel = 99_999_999.9;
        }
        let r = ax.map(|a| a / d);
        let mut lim = |vv: f64, aa: f64| {
            v = v.min(vv);
            accel = accel.min(aa);
        };
        if kinematic && ax[2] != 0.0 {
            let z = d / ax[2].abs();
            lim(mo.max_z_velocity * z, mo.max_z_accel * z);
        }
        if ax[3] != 0.0 {
            if (ax[0] == 0.0 && ax[1] == 0.0) || r[3] < 0.0 {
                if ax[3].abs() > ex.max_extrude_only_distance {
                    issues.push(Issue::new(Severity::Critical, "extrude-only", format!(
                        "Klipper refuses {:.0} mm of filament in one move without X/Y travel.", ax[3])).at(s.line));
                }
                lim(ev / r[3].abs(), ea / r[3].abs());
            } else if r[3] > ratio && ax[3] > ex.nozzle_diameter * ratio {
                issues.push(Issue::new(Severity::Critical, "max-extrusion", format!(
                    "Klipper would stop here: \"Move exceeds maximum extrusion ({:.2} mm^2 vs {:.2} mm^2)\".", r[3] * area, ex.max_cross_section)).at(s.line));
            }
        }
        for (k, vv, aa) in [(4, mo.b_velocity, mo.b_accel), (5, mo.c_velocity, mo.c_accel)] {
            if ax[k] != 0.0 {
                lim(vv / r[k].abs(), aa / r[k].abs());
            }
        }
        q.push(Km { d, kinematic, r, accel, start2: 0.0, cruise2: v * v, delta2: 2.0 * d * accel, mcr_start2: 0.0,
                    mcr_delta2: (2.0 * d * mcr).min(2.0 * d * accel) });
    }
    for i in 1..q.len() {
        if mv[i].stop_before || !q[i].kinematic || !q[i - 1].kinematic {
            continue;
        }
        let (p, c) = (&q[i - 1], &q[i]);
        let mut v2 = c.cruise2.min(p.cruise2).min(p.start2 + p.delta2);
        for (k, icv) in [(3, ex.corner_velocity), (4, mo.rotary_corner_velocity), (5, mo.rotary_corner_velocity)] {
            let dr = c.r[k] - p.r[k];
            if dr != 0.0 {
                v2 = v2.min((icv / dr.abs()).powi(2));
            }
        }
        let cos = -(c.r[0] * p.r[0] + c.r[1] * p.r[1] + c.r[2] * p.r[2]);
        let (sh, ch) = ((0.5 * (1.0 - cos)).max(0.0).sqrt(), (0.5 * (1.0 + cos)).max(0.0).sqrt());
        if 1.0 - sh > 0.0 && ch > 0.0 {
            let rjd = sh / (1.0 - sh);
            let qt = 0.25 * sh / ch;
            v2 = v2.min(rjd * jd * c.accel).min(rjd * jd * p.accel).min(c.delta2 * qt).min(p.delta2 * qt);
        }
        let ms = v2.min(p.mcr_start2 + p.mcr_delta2);
        q[i].start2 = v2;
        q[i].mcr_start2 = ms;
    }
    // Backward pass, then forward, one queue at a time.
    let mut t = 0.0;
    let mut a = 0;
    while a < q.len() {
        let mut b = a + 1;
        while b < q.len() && !mv[b].stop_before {
            b += 1;
        }
        let n = b - a;
        let mut info = vec![(0.0, None::<f64>, 0.0); n];
        let (mut nx, mut nm, mut peak, mut pending) = (0.0f64, 0.0f64, 0.0f64, 0);
        for i in (0..n).rev() {
            let k = &q[a + i];
            let reach = nx + k.delta2;
            let st = k.start2.min(reach);
            let mut cruise = None;
            pending += 1;
            let mreach = nm + k.mcr_delta2;
            let mst = k.mcr_start2.min(mreach);
            if mst < mreach {
                if mst + k.mcr_delta2 > nm || pending > 1 {
                    peak = (mst + mreach) * 0.5;
                }
                cruise = Some(((st + reach) * 0.5).min(k.cruise2).min(peak));
                pending = 0;
            }
            info[i] = (st, cruise, nx);
            nx = st;
            nm = mst;
        }
        let mut prev = 0.0f64;
        for i in 0..n {
            let (st, c, next) = info[i];
            let c2 = c.unwrap_or(prev.min(st));
            prev = c2;
            let (s2, e2) = (st.min(c2), next.min(c2));
            let k = &q[a + i];
            let (vs, vc, ve) = (s2.sqrt(), c2.sqrt(), e2.sqrt());
            let (da, dd) = ((c2 - s2) * 0.5 / k.accel, (c2 - e2) * 0.5 / k.accel);
            let time = if vc > 0.0 {
                (if da > 0.0 { da / ((vs + vc) * 0.5) } else { 0.0 }) + (k.d - da - dd).max(0.0) / vc
                    + if dd > 0.0 { dd / ((ve + vc) * 0.5) } else { 0.0 }
            } else { 0.0 };
            let s = &mut mv[a + i];
            s.t0 = t;
            t += time;
            s.t1 = t;
            s.v_e = vc * k.r[3].abs();
            s.v_b = vc * k.r[4].abs();
            s.v_c = vc * k.r[5].abs();
            let moving = da > 1e-12 || dd > 1e-12;
            s.a_b = if moving { k.accel * k.r[4].abs() } else { 0.0 };
            s.a_c = if moving { k.accel * k.r[5].abs() } else { 0.0 };
        }
        a = b;
    }
    issues
}

/// Forward model written separately from `kinematics.rs` (matrix chain: table, carriage, tilt).
pub fn tip_of(m: &MachineProfile, j: &Joint) -> (V3, V3) {
    type M3 = [[f64; 3]; 3];
    let mul = |a: &M3, v: V3| -> V3 { [dot(a[0], v), dot(a[1], v), dot(a[2], v)] };
    let (tb, tc) = (j.b * std::f64::consts::PI / 180.0, j.c * std::f64::consts::PI / 180.0 * m.table.c_sign);
    // Tilt: positive B carries the tip (hanging below the pivot) toward +X.
    let tilt: M3 = [[tb.cos(), 0.0, -tb.sin()], [0.0, 1.0, 0.0], [tb.sin(), 0.0, tb.cos()]];
    let unturn: M3 = [[tc.cos(), tc.sin(), 0.0], [-tc.sin(), tc.cos(), 0.0], [0.0, 0.0, 1.0]];
    let hang = mul(&tilt, [0.0, 0.0, -1.0]);
    let pivot = [j.x, j.y, j.z + m.arm_z];
    let tip = [pivot[0] + m.arm_x * hang[0], pivot[1], pivot[2] + m.arm_z * hang[2]];
    let local = sub(tip, [m.table.centre[0], m.table.centre[1], m.table.top_z]);
    (mul(&unturn, local), mul(&unturn, scale(hang, -1.0)))
}

pub fn lerp(a: &Joint, b: &Joint, f: f64) -> Joint {
    let l = |x: f64, y: f64| x + (y - x) * f;
    Joint { x: l(a.x, b.x), y: l(a.y, b.y), z: l(a.z, b.z), b: l(a.b, b.b), c: l(a.c, b.c) }
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct PathCheck {
    pub moves: usize,
    pub extruding_moves: usize,
    pub max_position_error: f64,
    pub max_midpoint_error: f64,
    pub max_direction_error_deg: f64,
    pub extrusion_error_percent: f64,
    pub ok: bool,
}

/// Compare the parsed G-code with the plan it was written from.
pub fn compare(cmds: &[Cmd], z_offset: f64, map: &[(usize, usize)], mv: &[SimMove], m: &MachineProfile, issues: &mut Vec<Issue>) -> PathCheck {
    let mut r = PathCheck { moves: mv.len(), ..Default::default() };
    if map.len() != mv.len() {
        issues.push(Issue::new(Severity::Critical, "path-check", format!("{} moves were written but {} were read back.", map.len(), mv.len())));
        return r;
    }
    let (mut e0, mut e1) = (0.0, 0.0);
    let lift = [0.0, 0.0, z_offset];
    let mut worst_line = 0;
    for ((line, ci), s) in map.iter().zip(mv) {
        let Cmd::Move { e, planned, .. } = &cmds[*ci] else { continue };
        if *line != s.line {
            issues.push(Issue::new(Severity::Critical, "path-check", "Line numbers do not match.").at(s.line));
            return r;
        }
        e0 += e;
        e1 += s.e;
        if let Some(p) = planned {
            r.extruding_moves += 1;
            let (tip, dir) = tip_of(m, &s.to);
            let err = dist(tip, add(p.tip, lift));
            if err > r.max_position_error {
                r.max_position_error = err;
                worst_line = s.line;
            }
            r.max_direction_error_deg = r.max_direction_error_deg.max(angle_deg(dir, p.dir));
            r.max_midpoint_error = r.max_midpoint_error.max(dist(tip_of(m, &lerp(&s.from, &s.to, 0.5)).0, add(p.mid, lift)));
        }
    }
    r.extrusion_error_percent = if e0.abs() > 1e-9 { (e1 / e0 - 1.0).abs() * 100.0 } else { 0.0 };
    r.ok = r.max_position_error < 0.01 && r.max_midpoint_error < 0.03 && r.max_direction_error_deg < 0.05 && r.extrusion_error_percent < 0.1;
    if !r.ok {
        issues.push(Issue::new(Severity::Critical, "path-check", format!("The G-code does not follow the planned path: {r:?}")).at(worst_line));
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "G28\nMANUAL_STEPPER STEPPER=tilt GCODE_AXIS=B LIMIT_VELOCITY=60 LIMIT_ACCEL=300\nMANUAL_STEPPER STEPPER=turntable GCODE_AXIS=C LIMIT_VELOCITY=90 LIMIT_ACCEL=300\nG90\nM83\n";

    fn run(body: &str) -> (Vec<SimMove>, Vec<Issue>) {
        let m = MachineProfile::frankenprinter();
        let (mut v, mut i) = parse(&format!("{HEAD}{body}"), &m);
        i.extend(time_moves(&mut v, &m));
        (v, i)
    }

    #[test]
    fn two_forward_models_agree() {
        let m = MachineProfile::frankenprinter();
        for i in 0..500 {
            let k = i as f64;
            let j = Joint { x: k * 0.3 - 80., y: 40. - k * 0.2, z: k * 0.3, b: (k * 7.3) % 180. - 90., c: k * 31. - 7000. };
            let (a, b) = (crate::kinematics::forward(&m, &j), tip_of(&m, &j));
            assert!(dist(a.0, b.0) < 1e-9 && dist(a.1, b.1) < 1e-9);
        }
    }

    #[test]
    fn only_a_cleared_sideways_offset_is_accepted() {
        assert!(run("SET_GCODE_OFFSET X=0 Y=0 MOVE=0\nG1 X-15.15 F3000\n").1.is_empty());
        assert!(!run("SET_GCODE_OFFSET X=0.1 MOVE=0\nG1 X-15.15 F3000\n").1.is_empty());
    }

    #[test]
    fn single_move_has_trapezoid_time() {
        // 100 mm at 50 mm/s, 1000 mm/s2: 2 s + 0.05 s.
        let (v, i) = run("G1 X-15.15 F3000\n");
        assert!(i.is_empty(), "{i:?}");
        assert!((v[0].t1 - 2.05).abs() < 1e-6, "{}", v[0].t1);
    }

    #[test]
    fn table_only_move_obeys_its_acceleration() {
        // 900 deg at 90 deg/s, 300 deg/s2: 10 s + 0.3 s.
        let (v, _) = run("G1 C900 F5400\n");
        assert!((v[0].t1 - 10.3).abs() < 1e-6, "{}", v[0].t1);
        assert!(v[0].a_c <= 300.0 + 1e-6);
    }

    #[test]
    fn slow_z_with_fast_table_stays_in_limits() {
        let (v, i) = run("G1 Z26 C360 F15\nG1 Z27 C720\nG1 Z28 C1080\n");
        assert!(i.is_empty());
        assert!(v.iter().all(|s| s.v_c <= 90.0 + 1e-6 && s.a_c <= 300.0 + 1e-6));
        // Flying joins: only one start and one stop.
        assert!((v[2].t1 - 12.3).abs() < 0.01, "{}", v[2].t1);
    }

    #[test]
    fn klipper_over_extrusion_stop_is_predicted() {
        let (_, i) = run("G1 X-115.2 C90 E3 F60\n");
        assert!(i.iter().any(|i| i.code == "max-extrusion" && i.line == Some(6)));
    }

    #[test]
    fn unknown_or_unsafe_gcode_is_refused() {
        assert!(run("G5 X1\n").1.iter().any(|i| i.message.contains("not known")));
        assert!(run("G1 X500 F100\n").1.iter().any(|i| i.message.contains("outside")));
        assert!(run("G1 X0\n").1.iter().any(|i| i.message.contains("feed")));
        let m = MachineProfile::frankenprinter();
        assert!(parse("G90\nM83\nG1 X0 F100\n", &m).1[0].message.contains("homing"));
        assert!(parse("G28\nG90\nM83\nG1 C10 F100\n", &m).1.iter().any(|i| i.code == "rotary-limits"));
    }
}
