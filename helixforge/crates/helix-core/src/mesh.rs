//! Triangle meshes from swept wires.
use crate::spring::{Curve, Frame};
use crate::vec3::*;
use std::collections::HashMap;

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub v: Vec<V3>,
    pub t: Vec<[u32; 3]>,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct MeshCheck {
    pub triangles: usize,
    pub watertight: bool,
    pub open_edges: usize,
    pub volume_mm3: f64,
}

impl Mesh {
    pub fn bounds(&self) -> (V3, V3) {
        let mut lo = [f64::MAX; 3];
        let mut hi = [f64::MIN; 3];
        for p in &self.v {
            for i in 0..3 {
                lo[i] = lo[i].min(p[i]);
                hi[i] = hi[i].max(p[i]);
            }
        }
        (lo, hi)
    }
    pub fn volume(&self) -> f64 {
        self.t.iter().map(|t| {
            let [a, b, c] = t.map(|i| self.v[i as usize]);
            dot(a, cross(b, c)) / 6.0
        }).sum()
    }
    /// Closed two-manifold: every directed edge is matched by exactly one opposite edge.
    pub fn check(&self) -> MeshCheck {
        let mut e: HashMap<(u32, u32), i32> = HashMap::new();
        for t in &self.t {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *e.entry((a, b)).or_default() += 1;
            }
        }
        let open = e.iter().filter(|((a, b), n)| **n != 1 || e.get(&(*b, *a)) != Some(&1)).count();
        MeshCheck { triangles: self.t.len(), watertight: open == 0 && !self.t.is_empty(), open_edges: open,
                    volume_mm3: self.volume() }
    }
    pub fn append(&mut self, o: Mesh) {
        let k = self.v.len() as u32;
        self.v.extend(o.v);
        self.t.extend(o.t.iter().map(|t| t.map(|i| i + k)));
    }
}

/// Ear clipping: cap triangles for any simple counter-clockwise outline.
fn triangulate(p: &[[f64; 2]]) -> Vec<[usize; 3]> {
    let cr = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let mut idx: Vec<usize> = (0..p.len()).collect();
    let mut out = Vec::new();
    while idx.len() > 3 {
        let n = idx.len();
        let ear = (0..n).find(|&i| {
            let (a, b, c) = (p[idx[(i + n - 1) % n]], p[idx[i]], p[idx[(i + 1) % n]]);
            cr(a, b, c) > 0.0 && !(0..n).any(|j| {
                let q = p[idx[j]];
                j != i && j != (i + 1) % n && j != (i + n - 1) % n
                    && cr(a, b, q) >= 0.0 && cr(b, c, q) >= 0.0 && cr(c, a, q) >= 0.0
            })
        }).unwrap_or(0);
        out.push([idx[(ear + n - 1) % n], idx[ear], idx[(ear + 1) % n]]);
        idx.remove(ear);
    }
    out.push([idx[0], idx[1], idx[2]]);
    out
}

/// Sweep a closed outline along frames. Vertices are clamped to `z_lo..z_hi`, which is exactly
/// what grinding the end flat does to the wire.
pub fn sweep(frames: &[Frame], outline: &[[f64; 2]], z_lo: f64, z_hi: f64) -> Mesh {
    let k = outline.len();
    let mut m = Mesh::default();
    for f in frames {
        for q in outline {
            let mut p = add(f.p, add(scale(f.n, q[0]), scale(f.a, q[1])));
            p[2] = p[2].clamp(z_lo, z_hi);
            m.v.push(p);
        }
    }
    for i in 0..frames.len() - 1 {
        for j in 0..k {
            let (a, b) = ((i * k + j) as u32, (i * k + (j + 1) % k) as u32);
            let (c, d) = (a + k as u32, b + k as u32);
            m.t.push([a, b, d]);
            m.t.push([a, d, c]);
        }
    }
    let last = ((frames.len() - 1) * k) as u32;
    for t in triangulate(outline) {
        let t = t.map(|i| i as u32);
        m.t.push([t[0], t[2], t[1]]);
        m.t.push([last + t[0], last + t[1], last + t[2]]);
    }
    if m.volume() < 0.0 {
        for t in m.t.iter_mut() {
            t.swap(1, 2);
        }
    }
    m
}

pub fn spring_mesh(c: &Curve, per_turn: usize, arc_res: usize) -> Mesh {
    spring_mesh_loaded(c, per_turn, arc_res, None)
}

pub fn spring_mesh_loaded(c: &Curve, per_turn: usize, arc_res: usize, squeeze: Option<&dyn Fn(f64) -> f64>) -> Mesh {
    let outline = c.spec.section.polygon(arc_res);
    let lost = squeeze.map_or(0.0, |q| q(c.turns()));
    let lo = if c.spec.bottom.style.ground() { 0.0 } else { f64::MIN };
    let hi = if c.spec.top.style.ground() { c.spec.free_length - lost } else { f64::MAX };
    let mut m = Mesh::default();
    for s in 0..c.spec.starts {
        m.append(sweep(&c.frames(s, per_turn, squeeze), &outline, lo, hi));
    }
    m
}

/// Export mesh: ground ends are cut off by a plane and capped, so nothing overlaps. The quick
/// preview above only presses them flat.
pub fn spring_solid(c: &Curve, per_turn: usize, arc_res: usize) -> Result<Mesh, String> {
    let outline = c.spec.section.polygon(arc_res);
    let mut m = Mesh::default();
    for s in 0..c.spec.starts {
        let mut w = sweep(&c.frames(s, per_turn, None), &outline, f64::MIN, f64::MAX);
        if c.spec.bottom.style.ground() { w = clip(&w, 0.0, 1.0)?; }
        if c.spec.top.style.ground() { w = clip(&w, c.spec.free_length, -1.0)?; }
        m.append(w);
    }
    Ok(m)
}

/// Keep the side of the plane z = `at` that `side` (+1 up, -1 down) points to, and close the cut.
fn clip(m: &Mesh, at: f64, side: f64) -> Result<Mesh, String> {
    use std::collections::HashMap;
    // Points on the plane count as inside, so no cut runs exactly through a vertex.
    let d: Vec<f64> = m.v.iter().map(|p| { let d = side * (p[2] - at); if d.abs() < 1e-6 { 1e-6 } else { d } }).collect();
    let mut o = Mesh::default();
    let mut kept: HashMap<u32, u32> = HashMap::new();
    let mut cut: HashMap<(u32, u32), u32> = HashMap::new();
    let mut next: HashMap<u32, u32> = HashMap::new();
    for t in &m.t {
        let n = t.iter().filter(|i| d[**i as usize] > 0.0).count();
        if n == 0 { continue; }
        let mut poly = Vec::with_capacity(4);
        let mut on_plane = Vec::with_capacity(2);
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            let (da, db) = (d[a as usize], d[b as usize]);
            if da > 0.0 {
                poly.push(*kept.entry(a).or_insert_with(|| { o.v.push(m.v[a as usize]); o.v.len() as u32 - 1 }));
            }
            if (da > 0.0) != (db > 0.0) {
                let id = *cut.entry((a.min(b), a.max(b))).or_insert_with(|| {
                    let (p, q, f) = (m.v[a as usize], m.v[b as usize], da / (da - db));
                    o.v.push([p[0] + (q[0] - p[0]) * f, p[1] + (q[1] - p[1]) * f, at]);
                    o.v.len() as u32 - 1
                });
                poly.push(id);
                on_plane.push((id, da > 0.0));
            }
        }
        for k in 1..poly.len() - 1 {
            o.t.push([poly[0], poly[k], poly[k + 1]]);
        }
        if let [(p, leaving), (q, _)] = on_plane[..] {
            // The triangle runs from the point where it leaves to the point where it returns.
            let (from, to) = if leaving { (p, q) } else { (q, p) };
            if next.insert(to, from).is_some() {
                return Err("The ground end cannot be cut cleanly.".into());
            }
        }
    }
    while let Some(first) = next.keys().min().copied() {
        let mut ring = vec![first];
        while let Some(n) = next.remove(ring.last().unwrap()) {
            if n == first { break; }
            ring.push(n);
        }
        cap(&mut o, ring, -side)?;
    }
    Ok(o)
}

/// Fill a ring lying in a horizontal plane by cutting off ears. `up` is the side it must face.
fn cap(m: &mut Mesh, mut ring: Vec<u32>, up: f64) -> Result<(), String> {
    let p = |m: &Mesh, i: u32| [m.v[i as usize][0], m.v[i as usize][1]];
    let turn = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])) * up;
    let area: f64 = (0..ring.len()).map(|i| turn([0.0; 2], p(m, ring[i]), p(m, ring[(i + 1) % ring.len()]))).sum();
    if area <= 0.0 {
        return Err("The ground end has a hole; this shape cannot be cut flat.".into());
    }
    while ring.len() > 3 {
        let n = ring.len();
        // Best-shaped free ear first: avoids slivers along the long curved edges.
        let mut best: Option<(f64, usize)> = None;
        for i in 0..n {
            let (a, b, c) = (p(m, ring[(i + n - 1) % n]), p(m, ring[i]), p(m, ring[(i + 1) % n]));
            let t = turn(a, b, c);
            if t <= 0.0 { continue; }
            let q = t / (0..2).map(|k| (a[k] - b[k]).powi(2) + (b[k] - c[k]).powi(2) + (c[k] - a[k]).powi(2)).sum::<f64>();
            if best.map_or(false, |x| q <= x.0) { continue; }
            let inside = |j: usize| {
                let r = p(m, ring[j]);
                r != a && r != b && r != c && turn(a, b, r) >= 0.0 && turn(b, c, r) >= 0.0 && turn(c, a, r) >= 0.0
            };
            if (0..n).any(|j| j != i && j != (i + 1) % n && j != (i + n - 1) % n && inside(j)) { continue; }
            best = Some((q, i));
        }
        // Only straight or doubled points are left: any of them can go.
        let i = best.map_or(0, |b| b.1);
        m.t.push([ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]]);
        ring.remove(i);
    }
    m.t.push([ring[0], ring[1], ring[2]]);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::section::{Section, Shape};
    use crate::spring::*;

    #[test]
    fn every_family_and_section_is_watertight() {
        let shapes = [Shape::Circle, Shape::Ellipse, Shape::Rectangle { corner_radius: 0.6 }, Shape::Triangle,
                      Shape::Hexagon, Shape::DShape,
                      Shape::Polygon { points: vec![[-0.5, -0.5], [0.5, -0.5], [0.0, 0.0], [0.5, 0.5], [-0.5, 0.5]] }];
        for family in [Family::Cylindrical, Family::Conical, Family::Barrel, Family::Hourglass, Family::Beehive, Family::CustomProfile] {
            for shape in &shapes {
                for style in [EndStyle::Open, EndStyle::ClosedGround] {
                    let mut s = SpringSpec { family, ..Default::default() };
                    if family == Family::Hourglass { s.mid_diameter = 24.0; }
                    s.section = Section { shape: shape.clone(), width: 3.0, thickness: 3.0, rotation_deg: 0.0 };
                    s.bottom.style = style;
                    let c = s.build().unwrap().check_mesh();
                    assert!(c.watertight, "{family:?} {shape:?} {style:?}: {c:?}");
                    assert!(c.volume_mm3 > 0.0);
                    let e = spring_solid(&s.build().unwrap(), 36, 6).unwrap();
                    let k = e.check();
                    assert!(k.watertight, "solid {family:?} {shape:?} {style:?}: {k:?}");
                    let fine = spring_solid(&s.build().unwrap(), 108, 6).unwrap().check().volume_mm3;
                    assert!((k.volume_mm3 / fine - 1.0).abs() < 0.006, "{family:?} {shape:?} {style:?} {} {fine}", k.volume_mm3);
                    // The preview only presses the ends flat, which trims sharp corners.
                    assert!((c.volume_mm3 / fine - 1.0).abs() < 0.03, "{family:?} {shape:?} {style:?} {} {fine}", c.volume_mm3);
                    let b = e.v.iter().fold((f64::MAX, f64::MIN), |b, p| (b.0.min(p[2]), b.1.max(p[2])));
                    if style == EndStyle::ClosedGround { assert!(b.0 == 0.0 && b.1 == s.free_length, "{b:?}"); }
                }
            }
        }
    }

    impl Curve {
        fn check_mesh(&self) -> MeshCheck {
            spring_mesh(self, 36, 6).check()
        }
    }

    #[test]
    fn volume_is_area_times_length() {
        let mut s = SpringSpec::default();
        s.bottom.style = EndStyle::Closed;
        s.top.style = EndStyle::Closed;
        let c = s.build().unwrap();
        let v = spring_mesh(&c, 120, 16).volume();
        let expect = s.section.area() * c.wire_length();
        assert!((v / expect - 1.0).abs() < 0.005, "{v} vs {expect}");
    }
}
