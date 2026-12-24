//! Machine <-> part coordinates.
//!
//! X and Z carry the head, Y carries the turntable, B tilts the head about an axis parallel to
//! Y, C turns the part. Klipper moves the *carriage*; the nozzle tip swings with B:
//!     tip_x = X + Lx sin B        tip_z = Z + Lz (1 - cos B)
//! The compensation is done here and only here: the firmware has none.
use crate::machine::MachineProfile;
use crate::vec3::V3;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Joint {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub b: f64,
    pub c: f64,
}

/// Machine position of the tip and the direction from the tip up the nozzle, machine frame.
pub fn tip_machine(m: &MachineProfile, j: &Joint) -> (V3, V3) {
    let (s, c) = j.b.to_radians().sin_cos();
    ([j.x + m.arm_x * s, j.y, j.z + m.arm_z * (1.0 - c)], [-s, 0.0, c])
}

fn rot_z(p: V3, deg: f64) -> V3 {
    let (s, c) = deg.to_radians().sin_cos();
    [c * p[0] - s * p[1], s * p[0] + c * p[1], p[2]]
}

/// Forward: joint -> (tip, nozzle direction) in part coordinates (origin on the C axis at the deck).
pub fn forward(m: &MachineProfile, j: &Joint) -> (V3, V3) {
    let (t, a) = tip_machine(m, j);
    let q = [t[0] - m.table.centre[0], t[1] - m.table.centre[1], t[2] - m.table.top_z];
    let turn = -m.table.c_sign * j.c;
    (rot_z(q, turn), rot_z(a, turn))
}

pub fn limit_error(m: &MachineProfile, j: &Joint) -> Option<String> {
    for (n, v, r) in [("X", j.x, m.x), ("Y", j.y, m.y), ("Z", j.z, m.z), ("B", j.b, m.b)] {
        if !(v >= r[0] - 1e-6 && v <= r[1] + 1e-6) {
            return Some(format!("{n}{v:.2} is outside the machine range {} to {}", r[0], r[1]));
        }
    }
    None
}

/// Inverse: part-frame tip and nozzle direction -> joint. `c_near` picks the turn count and,
/// for an upright nozzle (where C is free), the table angle itself.
pub fn inverse(m: &MachineProfile, p: V3, dir: V3, c_near: f64) -> Result<Joint, String> {
    let tilt = dir[0].hypot(dir[1]).atan2(dir[2]).to_degrees();
    let mut sols = Vec::new();
    if tilt < 1e-7 {
        sols.push((0.0, c_near));
    } else {
        let az = dir[1].atan2(dir[0]).to_degrees();
        for side in [-1.0, 1.0] {
            // B < 0 leans the nozzle body to +X (azimuth 0), B > 0 to -X (azimuth 180).
            let want = if side < 0.0 { 0.0 } else { 180.0 };
            let c = m.table.c_sign * (want - az);
            sols.push((side * tilt, c + 360.0 * ((c_near - c) / 360.0).round()));
        }
    }
    let mut best: Option<(f64, Joint)> = None;
    let mut why = String::new();
    for (b, c) in sols {
        let q = rot_z(p, m.table.c_sign * c);
        let (s, cb) = b.to_radians().sin_cos();
        let j = Joint {
            x: q[0] + m.table.centre[0] - m.arm_x * s,
            y: q[1] + m.table.centre[1],
            z: q[2] + m.table.top_z - m.arm_z * (1.0 - cb),
            b, c,
        };
        if let Some(e) = limit_error(m, &j) {
            why = e;
            continue;
        }
        let cost = (c - c_near).abs() + if b * m.b_side < 0.0 { 1e6 } else { 0.0 };
        if best.as_ref().map_or(true, |(k, _)| cost < *k) {
            best = Some((cost, j));
        }
    }
    best.map(|b| b.1).ok_or_else(|| format!("Out of reach at part position X{:.1} Y{:.1} Z{:.1}: {why}", p[0], p[1], p[2]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vec3::*;

    /// Small deterministic generator, so failures repeat.
    pub fn rng(seed: u64) -> impl FnMut(f64, f64) -> f64 {
        let mut s = seed;
        move |lo, hi| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            lo + (hi - lo) * (s % 1_000_000) as f64 / 1e6
        }
    }

    #[test]
    fn random_round_trips() {
        let mut m = MachineProfile::frankenprinter();
        m.table.centre = [0.3, -0.2];
        m.arm_z = 45.7;
        for sign in [1.0, -1.0] {
            m.table.c_sign = sign;
            let mut r = rng(42);
            for _ in 0..20_000 {
                let j = Joint { x: r(-100., 100.), y: r(-100., 100.), z: r(0., 200.), b: r(-90., 90.), c: r(-2000., 2000.) };
                let (p, d) = forward(&m, &j);
                let k = inverse(&m, p, d, j.c).unwrap();
                let (p2, d2) = forward(&m, &k);
                assert!(dist(p, p2) < 1e-9 && angle_deg(d, d2) < 1e-6, "{j:?} {k:?}");
                assert!((k.c - j.c).abs() <= 180.0 + 1e-6);
            }
        }
    }

    #[test]
    fn matches_the_existing_generator() {
        // gen4axis.py: X = xt - L sin B, Z = zt - L (1 - cos B); +B swings the tip toward +X.
        let m = MachineProfile::frankenprinter();
        let (t, a) = tip_machine(&m, &Joint { x: 10., y: 0., z: 50., b: 30., c: 0. });
        assert!((t[0] - 33.0).abs() < 1e-9 && (t[2] - (50.0 + 46.0 * (1.0 - 30f64.to_radians().cos()))).abs() < 1e-9);
        assert!(a[0] < 0.0);
    }

    #[test]
    fn horizontal_nozzle_points_at_the_axis_from_plus_x() {
        let m = MachineProfile::frankenprinter();
        for az in [0.0f64, 37.0, 200.0] {
            let d = [az.to_radians().cos(), az.to_radians().sin(), 0.0];
            let j = inverse(&m, [d[0] * 10.0, d[1] * 10.0, 60.0], d, 0.0).unwrap();
            assert!((j.b + 90.0).abs() < 1e-9 && (j.x - 56.0).abs() < 1e-9 && j.y.abs() < 1e-9 && (j.z - 14.0).abs() < 1e-9, "{j:?}");
        }
    }

    #[test]
    fn unreachable_is_an_error() {
        let m = MachineProfile::frankenprinter();
        assert!(inverse(&m, [10., 0., 20.], [1., 0., 0.], 0.0).unwrap_err().contains('Z')); // carriage below the deck
        assert!(inverse(&m, [10., 0., 60.], [1., 0., -0.2], 0.0).unwrap_err().contains('B'));
    }

    #[test]
    fn small_steps_never_jump() {
        let m = MachineProfile::frankenprinter();
        let mut c = 0.0;
        for i in 0..2000 {
            let a = (i as f64 * 3.0).to_radians();
            let d = unit([a.cos(), a.sin(), 0.1]);
            let j = inverse(&m, [a.cos() * 9.0, a.sin() * 9.0, 60.0], d, c).unwrap();
            assert!((j.c - c).abs() < 3.001);
            c = j.c;
        }
        assert!(c < -5900.0);
    }
}
