//! STEP AP214 export with real B-spline faces (no triangles).
//!
//! The wire surface is a sweep: every control point of the 2D outline traces a curve through
//! space, stored as a C1 cubic B-spline (Hermite form, double interior knots).
use crate::spring::{Curve, Frame};
use crate::vec3::*;
use std::fmt::Write;

const PER_TURN: usize = 36;

struct W {
    s: String,
    n: usize,
}
impl W {
    fn add(&mut self, t: &str) -> usize {
        self.n += 1;
        let _ = writeln!(self.s, "#{}={};", self.n, t);
        self.n
    }
    fn pt(&mut self, p: V3) -> usize {
        self.add(&format!("CARTESIAN_POINT('',({:.9},{:.9},{:.9}))", p[0], p[1], p[2]).replace("-0.000000000", "0.000000000"))
    }
    fn dir(&mut self, p: V3) -> usize {
        self.add(&format!("DIRECTION('',({:.12},{:.12},{:.12}))", p[0], p[1], p[2]))
    }
}

fn refs(v: &[usize]) -> String {
    v.iter().map(|i| format!("#{i}")).collect::<Vec<_>>().join(",")
}

pub fn write(c: &Curve, name: &str) -> String {
    let mut w = W { s: String::new(), n: 0 };
    let patches = c.spec.section.patches();
    let mut solids = Vec::new();
    for start in 0..c.spec.starts {
        solids.push(solid(&mut w, c, start, &patches));
    }
    let clean: String = name.chars().map(|ch| if ch.is_ascii_alphanumeric() || "_- .".contains(ch) { ch } else { '_' }).collect();
    let app = w.add("APPLICATION_CONTEXT('automotive design')");
    w.add(&format!("APPLICATION_PROTOCOL_DEFINITION('international standard','automotive_design',2000,#{app})"));
    let pc = w.add(&format!("PRODUCT_CONTEXT('',#{app},'mechanical')"));
    let pr = w.add(&format!("PRODUCT('{clean}','{clean}','',(#{pc}))"));
    w.add(&format!("PRODUCT_RELATED_PRODUCT_CATEGORY('part','',(#{pr}))"));
    let pf = w.add(&format!("PRODUCT_DEFINITION_FORMATION('','',#{pr})"));
    let dc = w.add(&format!("PRODUCT_DEFINITION_CONTEXT('part definition',#{app},'design')"));
    let pd = w.add(&format!("PRODUCT_DEFINITION('design','',#{pf},#{dc})"));
    let ps = w.add(&format!("PRODUCT_DEFINITION_SHAPE('','',#{pd})"));
    let mm = w.add("(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.))");
    let rad = w.add("(NAMED_UNIT(*)PLANE_ANGLE_UNIT()SI_UNIT($,.RADIAN.))");
    let sr = w.add("(NAMED_UNIT(*)SI_UNIT($,.STERADIAN.)SOLID_ANGLE_UNIT())");
    let unc = w.add(&format!("UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.E-5),#{mm},'distance_accuracy_value','')"));
    let ctx = w.add(&format!("(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#{unc}))GLOBAL_UNIT_ASSIGNED_CONTEXT((#{mm},#{rad},#{sr}))REPRESENTATION_CONTEXT('',''))"));
    let o = w.pt([0.0; 3]);
    let z = w.dir([0.0, 0.0, 1.0]);
    let x = w.dir([1.0, 0.0, 0.0]);
    let ax = w.add(&format!("AXIS2_PLACEMENT_3D('',#{o},#{z},#{x})"));
    let rep = w.add(&format!("ADVANCED_BREP_SHAPE_REPRESENTATION('',(#{ax},{}),#{ctx})", refs(&solids)));
    w.add(&format!("SHAPE_DEFINITION_REPRESENTATION(#{ps},#{rep})"));
    format!("ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('HelixForge spring'),'2;1');\nFILE_NAME('{clean}.step','',(''),(''),'HelixForge {}','HelixForge','');\nFILE_SCHEMA(('AUTOMOTIVE_DESIGN {{ 1 0 10303 214 1 1 1 1 }}'));\nENDSEC;\nDATA;\n{}ENDSEC;\nEND-ISO-10303-21;\n",
        crate::APP_VERSION, w.s)
}

fn solid(w: &mut W, c: &Curve, start: u32, patches: &[Vec<[f64; 2]>]) -> usize {
    let f = c.frames(start, PER_TURN, None);
    let n = f.len() - 1;
    let h = c.turns() / n as f64;
    // Side faces point outward if the outline runs counter-clockwise about the tangent.
    let flip = dot(cross(f[0].n, f[0].a), f[0].t) < 0.0;
    let patches: Vec<Vec<[f64; 2]>> = if flip {
        patches.iter().rev().map(|p| p.iter().rev().cloned().collect()).collect()
    } else {
        patches.to_vec()
    };
    let place = |f: &Frame, q: [f64; 2]| add(f.p, add(scale(f.n, q[0]), scale(f.a, q[1])));
    let eps = 1e-4;
    let end = c.turns();
    let (near, far): (Vec<_>, Vec<_>) = (0..=n).map(|i| {
        let t = i as f64 * h;
        ((c.frame((t - eps).max(0.0), start), (t - eps).max(0.0)), (c.frame((t + eps).min(end), start), (t + eps).min(end)))
    }).unzip();
    let column = |q: [f64; 2]| -> Vec<V3> {
        let mut v = Vec::with_capacity(2 * n + 2);
        for i in 0..=n {
            let p = place(&f[i], q);
            let d = scale(sub(place(&far[i].0, q), place(&near[i].0, q)), h / 3.0 / (far[i].1 - near[i].1));
            if i == 0 { v.push(p); } else { v.push(sub(p, d)); }
            if i == n { v.push(p); } else { v.push(add(p, d)); }
        }
        v
    };
    let knots: String = (0..=n).map(|i| i.to_string() + ".").collect::<Vec<_>>().join(",");
    let mults: String = (0..=n).map(|i| if i == 0 || i == n { "4" } else { "2" }).collect::<Vec<_>>().join(",");
    let m = patches.len();

    // Control columns; the last column of a patch is the first of the next.
    let mut cols: Vec<Vec<Vec<usize>>> = Vec::new();
    for p in &patches {
        let mut v = Vec::new();
        for q in &p[..p.len() - 1] {
            v.push(column(*q).into_iter().map(|p| w.pt(p)).collect::<Vec<_>>());
        }
        cols.push(v);
    }
    for i in 0..m {
        let first = cols[(i + 1) % m][0].clone();
        cols[i].push(first);
    }
    let ends = 2 * n + 1;
    let (mut v0, mut v1, mut rails) = (Vec::new(), Vec::new(), Vec::new());
    for col in &cols {
        v0.push(w.add(&format!("VERTEX_POINT('',#{})", col[0][0])));
        v1.push(w.add(&format!("VERTEX_POINT('',#{})", col[0][ends])));
    }
    for (i, col) in cols.iter().enumerate() {
        let k = w.add(&format!("B_SPLINE_CURVE_WITH_KNOTS('',3,({}),.UNSPECIFIED.,.F.,.F.,({mults}),({knots}),.UNSPECIFIED.)", refs(&col[0])));
        rails.push(w.add(&format!("EDGE_CURVE('',#{},#{},#{k},.T.)", v0[i], v1[i])));
    }
    let cap_edge = |w: &mut W, i: usize, at: usize, v: &[usize]| {
        let ctrl: Vec<usize> = cols[i].iter().map(|c| c[at]).collect();
        let d = ctrl.len() - 1;
        let k = w.add(&format!("B_SPLINE_CURVE_WITH_KNOTS('',{d},({}),.UNSPECIFIED.,.F.,.F.,({},{}),(0.,1.),.UNSPECIFIED.)", refs(&ctrl), d + 1, d + 1));
        w.add(&format!("EDGE_CURVE('',#{},#{},#{k},.T.)", v[i], v[(i + 1) % m]))
    };
    let e0: Vec<usize> = (0..m).map(|i| cap_edge(w, i, 0, &v0)).collect();
    let e1: Vec<usize> = (0..m).map(|i| cap_edge(w, i, ends, &v1)).collect();
    let mut faces = Vec::new();
    let oe = |w: &mut W, e: usize, fwd: bool| w.add(&format!("ORIENTED_EDGE('',*,*,#{e},{})", if fwd { ".T." } else { ".F." }));
    let face = |w: &mut W, l: Vec<usize>, surf: usize| {
        let lp = w.add(&format!("EDGE_LOOP('',({}))", refs(&l)));
        let b = w.add(&format!("FACE_OUTER_BOUND('',#{lp},.T.)"));
        w.add(&format!("ADVANCED_FACE('',(#{b}),#{surf},.T.)"))
    };
    for i in 0..m {
        // u runs around the wire, v along it: du x dv points outward.
        let d = cols[i].len() - 1;
        let rows: Vec<String> = cols[i].iter().map(|c| format!("({})", refs(c))).collect();
        let surf = w.add(&format!("B_SPLINE_SURFACE_WITH_KNOTS('',{d},3,({}),.UNSPECIFIED.,.F.,.F.,.F.,({},{}),({mults}),(0.,1.),({knots}),.UNSPECIFIED.)",
            rows.join(","), d + 1, d + 1));
        let l = vec![oe(w, e0[i], true), oe(w, rails[(i + 1) % m], true), oe(w, e1[i], false), oe(w, rails[i], false)];
        faces.push(face(w, l, surf));
    }
    for (at_end, fr, edges) in [(false, &f[0], &e0), (true, &f[n], &e1)] {
        let o = w.pt(fr.p);
        let z = w.dir(if at_end { fr.t } else { scale(fr.t, -1.0) });
        let x = w.dir(fr.n);
        let ax = w.add(&format!("AXIS2_PLACEMENT_3D('',#{o},#{z},#{x})"));
        let pl = w.add(&format!("PLANE('',#{ax})"));
        let l: Vec<usize> = if at_end { (0..m).map(|i| oe(w, edges[i], true)).collect() }
            else { (0..m).rev().map(|i| oe(w, edges[i], false)).collect() };
        faces.push(face(w, l, pl));
    }
    let sh = w.add(&format!("CLOSED_SHELL('',({}))", refs(&faces)));
    w.add(&format!("MANIFOLD_SOLID_BREP('',#{sh})"))
}

#[cfg(test)]
mod tests {
    use crate::section::*;
    use crate::spring::*;

    #[test]
    fn every_reference_exists_and_edges_are_used_twice() {
        for sec in [Section::circle(4.0), Section::rect(3.0, 4.0, 0.0), Section::rect(3.0, 4.0, 0.8)] {
            let s = SpringSpec { section: sec, starts: 2, free_length: 90.0, total_coils: 6.0, ..Default::default() };
            let t = super::write(&s.build().unwrap(), "test (1)");
            let mut defined = std::collections::HashSet::new();
            for l in t.lines().filter(|l| l.starts_with('#')) {
                let (id, body) = l[1..].split_once('=').unwrap();
                for r in body.split('#').skip(1) {
                    let r: String = r.chars().take_while(|c| c.is_ascii_digit()).collect();
                    assert!(defined.contains(&r), "#{r} used before it exists");
                }
                defined.insert(id.to_string());
            }
            for l in t.lines().filter(|l| l.contains("=EDGE_CURVE")) {
                let id = l[1..].split('=').next().unwrap();
                for sense in [".T.", ".F."] {
                    assert_eq!(t.matches(&format!("ORIENTED_EDGE('',*,*,#{id},{sense})")).count(), 1);
                }
            }
            assert_eq!(t.matches("=MANIFOLD_SOLID_BREP").count(), 2);
        }
    }
}
