//! Wire cross-sections. Local coordinates are `[n, a]`: n = outward from the spring axis,
//! a = along the spring axis. Origin = centre of the wire.
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

pub type P2 = [f64; 2];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "shape", rename_all = "snake_case")]
pub enum Shape {
    Circle,
    /// Ellipse; also covers "oval".
    Ellipse,
    Rectangle { corner_radius: f64 },
    Triangle,
    Hexagon,
    /// Flat toward the spring axis, round outside.
    DShape,
    /// Points in units of the wire size: -0.5..0.5 in both directions.
    Polygon { points: Vec<P2> },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Section {
    #[serde(flatten)]
    pub shape: Shape,
    /// Size along the spring axis (the wire diameter for a circle).
    pub width: f64,
    /// Size across the coil radius. Ignored for a circle.
    pub thickness: f64,
    #[serde(default)]
    pub rotation_deg: f64,
}

/// One smooth piece of the outline: a straight line (2 control points) or a cubic Bezier (4).
pub type Patch = Vec<P2>;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Torsion {
    /// Torsion constant, mm^4 (twist per length = torque / (G J)).
    pub j: f64,
    /// Peak shear stress per unit torque in a straight bar, mm^-3.
    pub tau_per_torque: f64,
    /// True for closed-form results, false for the numerical solver (about 2 %).
    pub exact: bool,
}

impl Section {
    pub fn circle(d: f64) -> Self {
        Section { shape: Shape::Circle, width: d, thickness: d, rotation_deg: 0.0 }
    }
    pub fn rect(width: f64, thickness: f64, corner_radius: f64) -> Self {
        Section { shape: Shape::Rectangle { corner_radius }, width, thickness, rotation_deg: 0.0 }
    }

    pub fn is_round(&self) -> bool {
        self.shape == Shape::Circle
    }

    pub fn validate(&self) -> Result<(), String> {
        if !(self.width.is_finite() && self.width > 0.0) {
            return Err("Wire width must be greater than zero.".into());
        }
        if !self.is_round() && !(self.thickness.is_finite() && self.thickness > 0.0) {
            return Err("Wire thickness must be greater than zero.".into());
        }
        if let Shape::Rectangle { corner_radius } = self.shape {
            if corner_radius < 0.0 || corner_radius > 0.5 * self.width.min(self.thickness) + 1e-9 {
                return Err("Corner radius must be between 0 and half the smaller wire side.".into());
            }
        }
        if let Shape::Polygon { points } = &self.shape {
            if points.len() < 3 {
                return Err("A custom cross-section needs at least 3 points.".into());
            }
            if points.iter().flatten().any(|v| !v.is_finite()) {
                return Err("The custom cross-section has a point that is not a number.".into());
            }
            if polygon_self_intersects(points) {
                return Err("The custom cross-section crosses itself.".into());
            }
            if polygon_area(points).abs() < 1e-6 {
                return Err("The custom cross-section has no area.".into());
            }
        }
        Ok(())
    }

    /// Outline as smooth patches, counter-clockwise, rotation applied.
    pub fn patches(&self) -> Vec<Patch> {
        let (hn, ha) = if self.is_round() {
            (self.width / 2.0, self.width / 2.0)
        } else {
            (self.thickness / 2.0, self.width / 2.0)
        };
        let poly = |pts: &[P2]| -> Vec<Patch> {
            (0..pts.len()).map(|i| vec![pts[i], pts[(i + 1) % pts.len()]]).collect()
        };
        const K: f64 = 0.552_284_749_830_793_4;
        let arc = |c: P2, rn: f64, ra: f64, q: usize| -> Patch {
            let (s, e) = ([[1., 0.], [0., 1.], [-1., 0.], [0., -1.]][q], [[0., 1.], [-1., 0.], [0., -1.], [1., 0.]][q]);
            let at = |x: f64, y: f64| [c[0] + rn * x, c[1] + ra * y];
            vec![
                at(s[0], s[1]),
                at(s[0] + K * e[0], s[1] + K * e[1]),
                at(e[0] + K * s[0], e[1] + K * s[1]),
                at(e[0], e[1]),
            ]
        };
        let mut out: Vec<Patch> = match &self.shape {
            Shape::Circle | Shape::Ellipse => (0..4).map(|q| arc([0., 0.], hn, ha, q)).collect(),
            Shape::Rectangle { corner_radius } => {
                let r = corner_radius.clamp(0.0, hn.min(ha));
                if r < 1e-6 {
                    poly(&[[hn, -ha], [hn, ha], [-hn, ha], [-hn, -ha]])
                } else {
                    let (n, a) = (hn - r, ha - r);
                    let mut v = Vec::new();
                    let corners = [[n, a], [-n, a], [-n, -a], [n, -a]];
                    let lines = [[[hn, -a], [hn, a]], [[n, ha], [-n, ha]], [[-hn, a], [-hn, -a]], [[-n, -ha], [n, -ha]]];
                    for q in 0..4 {
                        let l = lines[q];
                        if (l[0][0] - l[1][0]).hypot(l[0][1] - l[1][1]) > 1e-9 {
                            v.push(l.to_vec());
                        }
                        v.push(arc(corners[q], r, r, q));
                    }
                    v
                }
            }
            Shape::Triangle => poly(&[[-hn, -ha], [hn, 0.], [-hn, ha]]),
            Shape::Hexagon => poly(&[
                [hn, -ha / 2.], [hn, ha / 2.], [0., ha], [-hn, ha / 2.], [-hn, -ha / 2.], [0., -ha],
            ]),
            Shape::DShape => {
                let mut v = vec![vec![[-hn, ha], [-hn, -ha]]];
                v.push(arc([-hn, 0.], 2. * hn, ha, 3));
                v.push(arc([-hn, 0.], 2. * hn, ha, 0));
                v
            }
            Shape::Polygon { points } => {
                let mut p: Vec<P2> = points.iter().map(|q| [q[0] * 2. * hn, q[1] * 2. * ha]).collect();
                if polygon_area(&p) < 0.0 {
                    p.reverse();
                }
                poly(&p)
            }
        };
        let (s, c) = self.rotation_deg.to_radians().sin_cos();
        for p in out.iter_mut().flatten() {
            *p = [c * p[0] - s * p[1], s * p[0] + c * p[1]];
        }
        out
    }

    /// Outline as a polygon, counter-clockwise. `res` = points per quarter arc.
    pub fn polygon(&self, res: usize) -> Vec<P2> {
        let mut v = Vec::new();
        for p in self.patches() {
            if p.len() == 2 {
                v.push(p[0]);
            } else {
                for i in 0..res.max(2) {
                    v.push(bezier(&p, i as f64 / res.max(2) as f64));
                }
            }
        }
        if self.is_round() {
            // Bezier arcs are 0.03 % off a true circle; meshes and areas use the true one.
            let r = self.width / 2.0;
            for p in v.iter_mut() {
                let l = p[0].hypot(p[1]);
                *p = [p[0] / l * r, p[1] / l * r];
            }
        }
        v
    }

    pub fn area(&self) -> f64 {
        match self.shape {
            Shape::Circle => PI * self.width * self.width / 4.0,
            Shape::Ellipse => PI * self.width * self.thickness / 4.0,
            _ => polygon_area(&self.polygon(24)),
        }
    }

    /// (n_min, n_max, a_min, a_max)
    pub fn bounds(&self) -> (f64, f64, f64, f64) {
        bounds(&self.polygon(16))
    }

    pub fn torsion(&self) -> Torsion {
        let (a, b) = (self.width.max(self.thickness) / 2.0, self.width.min(self.thickness) / 2.0);
        match self.shape {
            Shape::Circle => {
                let d = self.width;
                Torsion { j: PI * d.powi(4) / 32.0, tau_per_torque: 16.0 / (PI * d.powi(3)), exact: true }
            }
            Shape::Ellipse => Torsion {
                j: PI * a.powi(3) * b.powi(3) / (a * a + b * b),
                tau_per_torque: 2.0 / (PI * a * b * b),
                exact: true,
            },
            Shape::Rectangle { corner_radius } if corner_radius < 1e-6 => rect_torsion(2.0 * a, 2.0 * b),
            _ => polygon_torsion(&self.polygon(12)),
        }
    }
}

pub fn bezier(p: &[P2], t: f64) -> P2 {
    let u = 1.0 - t;
    let w = [u * u * u, 3. * u * u * t, 3. * u * t * t, t * t * t];
    [(0..4).map(|i| w[i] * p[i][0]).sum(), (0..4).map(|i| w[i] * p[i][1]).sum()]
}

pub fn bounds(p: &[P2]) -> (f64, f64, f64, f64) {
    p.iter().fold((f64::MAX, f64::MIN, f64::MAX, f64::MIN), |b, q| {
        (b.0.min(q[0]), b.1.max(q[0]), b.2.min(q[1]), b.3.max(q[1]))
    })
}

pub fn polygon_area(p: &[P2]) -> f64 {
    (0..p.len())
        .map(|i| {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        / 2.0
}

fn polygon_self_intersects(p: &[P2]) -> bool {
    let n = p.len();
    let orient = |a: P2, b: P2, c: P2| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    for i in 0..n {
        for j in i + 1..n {
            if j == i + 1 || (i == 0 && j == n - 1) {
                continue;
            }
            let (a, b, c, d) = (p[i], p[(i + 1) % n], p[j], p[(j + 1) % n]);
            if orient(a, b, c) * orient(a, b, d) < 0.0 && orient(c, d, a) * orient(c, d, b) < 0.0 {
                return true;
            }
        }
    }
    false
}

/// Saint-Venant series for a sharp rectangle, a >= b.
fn rect_torsion(a: f64, b: f64) -> Torsion {
    let (mut sj, mut st) = (0.0, 0.0);
    for k in 0..40 {
        let n = (2 * k + 1) as f64;
        let x = n * PI * a / (2.0 * b);
        sj += x.tanh() / n.powi(5);
        st += 1.0 / (n * n * x.min(700.0).cosh());
    }
    let j = a * b.powi(3) * (1.0 / 3.0 - 64.0 / PI.powi(5) * (b / a) * sj);
    let tau = b * (1.0 - 8.0 / (PI * PI) * st) / j;
    Torsion { j, tau_per_torque: tau, exact: true }
}

/// Prandtl stress function (laplacian = -2, zero on the outline) on a grid with exact
/// boundary distances (Shortley-Weller), solved by SOR.
pub fn polygon_torsion(poly: &[P2]) -> Torsion {
    const N: usize = 72;
    let (x0, x1, y0, y1) = bounds(poly);
    let h = (x1 - x0).max(y1 - y0) / N as f64;
    let (nx, ny) = (((x1 - x0) / h).ceil() as usize + 1, ((y1 - y0) / h).ceil() as usize + 1);
    // Off-centre start so grid lines do not coincide with straight edges.
    let at = |i: usize, j: usize| [x0 + (i as f64 + 0.37) * h, y0 + (j as f64 + 0.41) * h];
    let edges: Vec<(P2, P2)> = (0..poly.len()).map(|i| (poly[i], poly[(i + 1) % poly.len()])).collect();
    let inside = |p: P2| {
        edges.iter().filter(|(a, b)| {
            (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        }).count() % 2 == 1
    };
    let id = |i: usize, j: usize| j * nx + i;
    let mask: Vec<bool> = (0..nx * ny).map(|k| inside(at(k % nx, k / nx))).collect();
    // Distance to the outline along an axis direction, and |edge normal . direction|.
    let hit = |p: P2, d: P2| -> (f64, f64) {
        let mut best = (h, 1.0);
        for (a, b) in &edges {
            let e = [b[0] - a[0], b[1] - a[1]];
            let den = d[0] * e[1] - d[1] * e[0];
            if den.abs() < 1e-14 {
                continue;
            }
            let w = [a[0] - p[0], a[1] - p[1]];
            let t = (w[0] * e[1] - w[1] * e[0]) / den;
            let s = (w[0] * d[1] - w[1] * d[0]) / den;
            if t > 0.0 && t <= best.0 && (-1e-9..=1.0 + 1e-9).contains(&s) {
                best = (t.max(h * 1e-3), den.abs() / e[0].hypot(e[1]));
            }
        }
        best
    };
    struct Node { k: usize, nb: [Option<usize>; 4], d: [f64; 4], c: [f64; 4] }
    let dirs: [(i64, i64); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    let mut nodes = Vec::new();
    for j in 0..ny {
        for i in 0..nx {
            if !mask[id(i, j)] {
                continue;
            }
            let (mut nb, mut d, mut c) = ([None; 4], [h; 4], [1.0; 4]);
            for (q, (dx, dy)) in dirs.iter().enumerate() {
                let (ii, jj) = (i as i64 + dx, j as i64 + dy);
                let ok = ii >= 0 && jj >= 0 && (ii as usize) < nx && (jj as usize) < ny;
                if ok && mask[id(ii as usize, jj as usize)] {
                    nb[q] = Some(id(ii as usize, jj as usize));
                } else {
                    let r = hit(at(i, j), [*dx as f64, *dy as f64]);
                    d[q] = r.0;
                    c[q] = r.1;
                }
            }
            nodes.push(Node { k: id(i, j), nb, d, c });
        }
    }
    let mut phi = vec![0.0; nx * ny];
    let omega = 2.0 / (1.0 + (PI / N as f64).sin());
    for _ in 0..2000 {
        let mut change: f64 = 0.0;
        for n in &nodes {
            let v = |q: usize| n.nb[q].map_or(0.0, |k| phi[k]);
            let (e, w, u, s) = (n.d[0], n.d[1], n.d[2], n.d[3]);
            let num = 2.0 + 2.0 / (e + w) * (v(0) / e + v(1) / w) + 2.0 / (u + s) * (v(2) / u + v(3) / s);
            let den = 2.0 / (e * w) + 2.0 / (u * s);
            let delta = omega * (num / den - phi[n.k]);
            phi[n.k] += delta;
            change = change.max(delta.abs());
        }
        if change < 1e-9 * h * h * (N * N) as f64 {
            break;
        }
    }
    let mut j = 0.0;
    let mut slope: f64 = 0.0;
    for n in &nodes {
        // Cell size shrinks/grows to reach the outline.
        let cell = |q: usize| if n.nb[q].is_some() { h / 2.0 } else { n.d[q] };
        let f = |q: usize| if n.nb[q].is_some() { 1.0 } else { 0.5 }; // phi falls to 0 across an edge cell
        let sx = cell(0) * f(0) + cell(1) * f(1);
        let sy = cell(2) * f(2) + cell(3) * f(3);
        j += 2.0 * phi[n.k] * sx * sy;
        for q in 0..4 {
            if n.nb[q].is_some() || n.c[q] < 0.6 {
                continue;
            }
            if let Some(k2) = n.nb[q ^ 1] {
                let (s1, s2) = (n.d[q], n.d[q] + h);
                let g = (phi[n.k] * s2 * s2 - phi[k2] * s1 * s1) / (s1 * s2 * (s2 - s1));
                slope = slope.max(g / n.c[q]);
            }
        }
    }
    Torsion { j, tau_per_torque: slope / j, exact: false }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn close(a: f64, b: f64, tol: f64) {
        assert!((a / b - 1.0).abs() < tol, "{a} vs {b}");
    }

    #[test]
    fn numeric_torsion_matches_closed_forms() {
        let c = Section::circle(4.0);
        let n = polygon_torsion(&c.polygon(24));
        close(n.j, c.torsion().j, 0.02);
        close(n.tau_per_torque, c.torsion().tau_per_torque, 0.03);
        for (w, t) in [(4.0, 4.0), (6.0, 2.0), (2.0, 5.0)] {
            let r = Section::rect(w, t, 0.0);
            let n = polygon_torsion(&r.polygon(1));
            close(n.j, r.torsion().j, 0.02);
            close(n.tau_per_torque, r.torsion().tau_per_torque, 0.03);
        }
    }

    #[test]
    fn square_matches_textbook_constants() {
        let t = Section::rect(1.0, 1.0, 0.0).torsion();
        close(t.j, 0.1406, 0.001);
        close(t.tau_per_torque, 4.81, 0.002);
    }

    #[test]
    fn outlines_are_ccw_and_sized() {
        for shape in [Shape::Circle, Shape::Ellipse, Shape::Rectangle { corner_radius: 0.5 }, Shape::Triangle,
                      Shape::Hexagon, Shape::DShape,
                      Shape::Polygon { points: vec![[-0.5, 0.5], [0.5, 0.0], [-0.5, -0.5]] }] {
            let s = Section { shape: shape.clone(), width: 4.0, thickness: 3.0, rotation_deg: 0.0 };
            assert!(polygon_area(&s.polygon(8)) > 0.0, "{shape:?}");
            let b = s.bounds();
            close(b.3 - b.2, 4.0, 0.01);
            let ps = s.patches();
            for i in 0..ps.len() {
                let (e, n) = (*ps[i].last().unwrap(), ps[(i + 1) % ps.len()][0]);
                assert!((e[0] - n[0]).hypot(e[1] - n[1]) < 1e-9, "{shape:?} outline has a gap");
            }
        }
    }

    #[test]
    fn bad_sections_are_refused() {
        assert!(Section::circle(0.0).validate().is_err());
        assert!(Section::circle(f64::NAN).validate().is_err());
        assert!(Section::rect(2.0, 2.0, 1.5).validate().is_err());
        let bow = Shape::Polygon { points: vec![[-0.5, -0.5], [0.5, 0.5], [0.5, -0.5], [-0.5, 0.5]] };
        assert!(Section { shape: bow, width: 2.0, thickness: 2.0, rotation_deg: 0.0 }.validate().is_err());
    }
}
