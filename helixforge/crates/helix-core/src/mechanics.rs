//! Spring mechanics. Every formula, its assumptions and limits are in docs/ENGINEERING_FORMULAS.md.
//!
//! The wire is cut into short elements. Each element twists under the torque F*r and adds
//! F r^3 dtheta / (G J) of deflection until its coil touches the next one. For a round,
//! constant-pitch spring this reduces exactly to k = G d^4 / (8 D^3 Na).
use crate::materials::{Basis, Material};
use crate::section::Torsion;
use crate::spring::{Curve, SpringSpec};
use crate::{Issue, Severity};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

const PER_TURN: usize = 120;

#[derive(Clone, Copy, Debug)]
struct Element {
    t: f64,
    r: f64,
    dtheta: f64,
    /// Height this element can still lose before coil contact.
    room: f64,
}

/// Load model with G and J factored out.
pub struct Elements {
    e: Vec<Element>,
    starts: f64,
    dt: f64,
}

impl Elements {
    pub fn new(c: &Curve) -> Self {
        let s = &c.spec;
        let m = (c.turns() * PER_TURN as f64).ceil() as usize;
        let dt = c.turns() / m as f64;
        let lb = SpringSpec::inactive_turns(&s.bottom);
        let lt = SpringSpec::inactive_turns(&s.top);
        let e = (0..m).filter_map(|i| {
            let t = (i as f64 + 0.5) * dt;
            if t < lb || t > c.turns() - lt {
                return None;
            }
            let solid = c.contact_spacing(t) * s.starts as f64;
            Some(Element { t, r: c.r(t), dtheta: 2.0 * PI * dt, room: (c.lead(t) - solid).max(0.0) * dt })
        }).collect();
        Elements { e, starts: s.starts as f64, dt }
    }
    fn unit(&self, e: &Element) -> f64 {
        e.r.powi(3) * e.dtheta / self.starts
    }
    /// Deflection for x = force / (G J).
    pub fn deflection(&self, x: f64) -> f64 {
        self.e.iter().map(|e| (x * self.unit(e)).min(e.room)).sum()
    }
    /// Initial rate divided by G J.
    pub fn rate(&self) -> f64 {
        1.0 / self.e.iter().filter(|e| e.room > 0.0).map(|e| self.unit(e)).sum::<f64>()
    }
    pub fn travel(&self) -> f64 {
        self.e.iter().map(|e| e.room).sum()
    }
    fn x_solid(&self) -> f64 {
        self.e.iter().map(|e| e.room / self.unit(e)).fold(0.0, f64::max)
    }
    /// force / (G J) that produces a deflection.
    pub fn load_for(&self, defl: f64) -> f64 {
        let (mut lo, mut hi) = (0.0, self.x_solid());
        if defl >= self.travel() {
            return hi;
        }
        for _ in 0..70 {
            let mid = (lo + hi) / 2.0;
            if self.deflection(mid) < defl { lo = mid } else { hi = mid }
        }
        hi
    }
    fn closed_turns(&self, x: f64) -> f64 {
        self.e.iter().filter(|e| x * self.unit(e) >= e.room).count() as f64 * self.dt
    }
    /// Largest radius still carrying free (not bottomed-out) torsion.
    fn max_free_radius(&self, x: f64) -> f64 {
        let free = self.e.iter().filter(|e| x * self.unit(e) <= e.room * (1.0 + 1e-9)).map(|e| e.r).fold(0.0, f64::max);
        if free > 0.0 { free } else { self.e.iter().map(|e| e.r).fold(0.0, f64::max) }
    }
    /// Height lost between the bottom and turn t, for load x.
    pub fn squeeze(&self, x: f64) -> impl Fn(f64) -> f64 + '_ {
        let mut cum = vec![(0.0, 0.0)];
        let mut sum = 0.0;
        for e in &self.e {
            cum.push((e.t - self.dt / 2.0, sum));
            sum += (x * self.unit(e)).min(e.room);
            cum.push((e.t + self.dt / 2.0, sum));
        }
        move |t| {
            let i = cum.partition_point(|c| c.0 < t);
            if i == 0 { return 0.0; }
            if i >= cum.len() { return sum; }
            let (a, b) = (cum[i - 1], cum[i]);
            a.1 + (b.1 - a.1) * if b.0 > a.0 { (t - a.0) / (b.0 - a.0) } else { 1.0 }
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Value {
    pub key: String,
    pub label: String,
    /// None = cannot be calculated from what is known.
    pub value: Option<f64>,
    pub low: Option<f64>,
    pub high: Option<f64>,
    /// "mm", "N", "N/mm", "MPa", "g", "J", "" ...
    pub unit: String,
    pub basis: Basis,
    pub note: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CurvePoint {
    pub displacement: f64,
    pub force: f64,
    pub rate: f64,
    pub stress: f64,
    pub closed_turns: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Mechanics {
    pub values: Vec<Value>,
    pub curve: Vec<CurvePoint>,
    pub curve_basis: Basis,
    pub issues: Vec<Issue>,
}

impl Mechanics {
    pub fn get(&self, key: &str) -> Option<f64> {
        self.values.iter().find(|v| v.key == key).and_then(|v| v.value)
    }
}

/// Length of full wire that is cut away at flat ends, mm.
fn ground_off(c: &Curve) -> f64 {
    let s = &c.spec;
    let (lo, hi) = (s.bottom.style.ground(), s.top.style.ground());
    if !lo && !hi {
        return 0.0;
    }
    let outline = s.section.polygon(8);
    let twice = |p: &[[f64; 2]]| (0..p.len()).map(|i| { let (a, b) = (p[i], p[(i + 1) % p.len()]); a[0] * b[1] - b[0] * a[1] }).sum::<f64>().abs();
    let full = twice(&outline);
    let f = c.frames(0, 72, None);
    let kept: Vec<f64> = f.iter().map(|f| {
        let mut p = outline.clone();
        for (on, at, side) in [(lo, 0.0, 1.0), (hi, s.free_length, -1.0)] {
            if !on || p.is_empty() { continue; }
            let d: Vec<f64> = p.iter().map(|q| side * (f.p[2] + f.n[2] * q[0] + f.a[2] * q[1] - at)).collect();
            if d.iter().all(|d| *d >= 0.0) { continue; }
            let mut o = Vec::new();
            for i in 0..p.len() {
                let j = (i + 1) % p.len();
                if d[i] >= 0.0 { o.push(p[i]); }
                if (d[i] >= 0.0) != (d[j] >= 0.0) {
                    let k = d[i] / (d[i] - d[j]);
                    o.push([p[i][0] + (p[j][0] - p[i][0]) * k, p[i][1] + (p[j][1] - p[i][1]) * k]);
                }
            }
            p = o;
        }
        twice(&p) / full
    }).collect();
    f.windows(2).zip(kept.windows(2)).map(|(f, k)| crate::vec3::dist(f[0].p, f[1].p) * (1.0 - (k[0] + k[1]) / 2.0)).sum::<f64>() * s.starts as f64
}

/// Curvature and direct-shear correction for round wire.
pub fn wahl(c: f64) -> f64 {
    (4.0 * c - 1.0) / (4.0 * c - 4.0) + 0.615 / c
}

/// `printed` replaces the ideal section with the one the toolpath really lays down.
pub fn analyse(c: &Curve, mat: &Material, calibrated_g: Option<(f64, f64, f64)>, working_load: Option<f64>,
               printed: Option<(Torsion, f64)>) -> Mechanics {
    let s = &c.spec;
    let el = Elements::new(c);
    let tor = printed.map_or_else(|| s.section.torsion(), |p| p.0);
    let area = printed.map_or_else(|| s.section.area(), |p| p.1);
    let g = mat.shear_modulus(calibrated_g);
    let geo = Basis::Theoretical;
    let mut values: Vec<Value> = Vec::new();
    let mut issues = Vec::new();
    let mut push = |key: &str, label: &str, value: Option<f64>, band: Option<(f64, f64)>, unit: &str, basis: Basis, note: &str| {
        let value = value.filter(|v| v.is_finite());
        let basis = if value.is_none() { Basis::Unsupported } else { basis };
        values.push(Value { key: key.into(), label: label.into(), value, low: band.map(|b| b.0), high: band.map(|b| b.1),
                            unit: unit.into(), basis, note: note.into() });
    };

    let rmax = (0..=40).map(|i| c.r(c.turns() * i as f64 / 40.0)).fold(0.0, f64::max);
    let rmin = (0..=40).map(|i| c.r(c.turns() * i as f64 / 40.0)).fold(f64::MAX, f64::min);
    let thick = c.bounds.1 - c.bounds.0;
    let index = 2.0 * rmax / thick;
    let travel = el.travel();
    let (len, vol) = (c.wire_length(), area * (c.wire_length() - ground_off(c)));
    push("mean_diameter", "Mean coil diameter", Some(2.0 * rmax), None, "mm", geo, "Largest coil, centre of the wire.");
    push("inner_diameter", "Inside diameter", Some(2.0 * rmin - thick), None, "mm", geo, "Smallest coil.");
    push("active_coils", "Active coils", Some(s.active_coils()), None, "", geo, "Coils that carry load.");
    push("pitch", "Body pitch", Some(c.body_lead / s.starts as f64), None, "mm", geo, "Centre-to-centre distance of neighbouring coils.");
    push("helix_angle", "Helix angle", Some((c.body_lead / (2.0 * PI * rmax)).atan().to_degrees()), None, "deg", geo, "Slope of the wire.");
    push("index", "Spring index", Some(index), None, "", geo, "Mean diameter / wire thickness. 4 to 12 is comfortable.");
    push("wahl", "Wahl factor", if s.section.is_round() { Some(wahl(index)) } else { None }, None, "", geo,
         if s.section.is_round() { "Stress correction for the curved wire." } else { "Defined for round wire only." });
    push("wire_length", "Wire length", Some(len), None, "mm", geo, "Along the centre line, all starts.");
    push("volume", "Material volume", Some(vol), None, "mm3", geo, if printed.is_some() { "Printed cross-section x length, without what flat ends cut away." } else { "Cross-section x length, without what flat ends cut away." });
    push("mass", "Mass", mat.density.as_ref().map(|d| vol / 1000.0 * d.value), None, "g", geo, "From the material density.");
    push("travel", "Available travel", Some(travel), None, "mm", geo, "Until all active coils touch.");
    push("solid_length", "Solid length", Some(s.free_length - travel), None, "mm", geo, "Includes the gap left between closed end coils.");

    let curv = if s.section.is_round() { wahl(index) } else { 1.0 };
    let mut curve = Vec::new();
    let mut curve_basis = Basis::Unsupported;
    if let Some(g) = &g {
        curve_basis = g.basis;
        let gj = g.value * tor.j;
        let band = |v: f64| Some((v * g.low / g.value, v * g.high / g.value));
        let k = el.rate() * gj;
        push("rate", "Spring rate", Some(k), band(k), "N/mm", g.basis, &g.note);
        let fs = el.x_solid() * gj;
        push("solid_load", "Load at full travel", Some(fs), band(fs), "N", g.basis, "Force when the last coil closes. Linear-elastic.");
        let stress = |x: f64| x * gj / s.starts as f64 * el.max_free_radius(x) * tor.tau_per_torque * curv;
        let ts = stress(el.x_solid());
        let cnote = if s.section.is_round() { "Wahl-corrected." } else { "No curvature correction exists here for this section: the real peak at the inside of the coil is higher." };
        push("solid_stress", "Shear stress at full travel", Some(ts), band(ts), "MPa", g.basis, cnote);
        let mut energy = 0.0;
        let n = 60;
        let mut prev = (0.0, 0.0);
        for i in 0..=n {
            let d = travel * i as f64 / n as f64 * (1.0 - 1e-9);
            let x = el.load_for(d);
            let f = x * gj;
            energy += (f + prev.1) / 2.0 * (d - prev.0);
            let h = travel * 1e-3;
            let (a, b) = ((d - h).max(0.0), (d + h).min(travel * (1.0 - 1e-9)));
            curve.push(CurvePoint { displacement: d, force: f, rate: (el.load_for(b) - el.load_for(a)) * gj / (b - a).max(1e-12),
                                    stress: stress(x), closed_turns: el.closed_turns(x) });
            prev = (d, f);
        }
        push("energy", "Stored energy at full travel", Some(energy / 1000.0), band(energy / 1000.0), "J", g.basis, "Area under the force curve.");
        if let Some(f) = working_load.filter(|f| *f > 0.0) {
            let x = f / gj;
            let t = stress(x);
            let reached = f <= fs;
            push("working_deflection", "Deflection at working load", reached.then(|| el.deflection(x)), None, "mm", g.basis,
                 if reached { "At the working load you entered." } else { "The spring goes solid before this load." });
            push("working_stress", "Shear stress at working load", reached.then_some(t), None, "MPa", g.basis, cnote);
            if !reached {
                issues.push(Issue::new(Severity::Warning, "overload", format!(
                    "The working load ({f:.1} N) is more than the spring can take before going solid ({fs:.1} N).")));
            }
            let (limit, basis, note) = match (&mat.shear_strength, &mat.tensile_z.as_ref().or(mat.tensile_xy.as_ref())) {
                (Some(v), _) => (Some(v.value), g.basis, "Shear strength / stress. Static load only: no creep or fatigue."),
                (None, Some(v)) => (Some(v.value / 3f64.sqrt()), Basis::Estimate,
                    "Weakest tensile strength / 1.73 (von Mises) / stress. Static load only: no creep or fatigue."),
                _ => (None, Basis::Unsupported, "No strength data for this material."),
            };
            push("safety", "Static safety factor", limit.filter(|_| reached).map(|l| l / t), None, "", basis, note);
            if let Some(l) = limit.filter(|_| reached && t > 0.0) {
                if l / t < 1.5 {
                    issues.push(Issue::new(Severity::Warning, "stress", format!(
                        "The working load uses {:.0} % of the estimated shear strength. Plastic springs also creep and lose force over time.", t / l * 100.0)));
                }
            }
        }
        // Buckling, both ends on flat plates (Shigley 10-10, end constant 0.5).
        if let Some(e) = mat.youngs_xy.as_ref().map(|e| e.value) {
            let crit = PI * 2.0 * rmin / 0.5 * (2.0 * (e - g.value) / (2.0 * g.value + e)).max(0.0).sqrt();
            push("buckling_length", "Buckling-safe free length", Some(crit), None, "mm", Basis::Estimate, "Flat plates at both ends. Isotropic formula.");
            if s.free_length > crit {
                issues.push(Issue::new(Severity::Warning, "buckling", format!(
                    "Free length {:.0} mm is above the buckling limit of about {crit:.0} mm: guide the spring on a rod or in a tube.", s.free_length)));
            }
        }
    } else {
        for (k, l, u) in [("rate", "Spring rate", "N/mm"), ("solid_load", "Load at full travel", "N"), ("solid_stress", "Shear stress at full travel", "MPa")] {
            push(k, l, None, None, u, Basis::Unsupported, "This material has no stiffness value. Enter one, or measure a test spring in Calibration.");
        }
        issues.push(Issue::new(Severity::Info, "no-stiffness", format!(
            "{} has no stiffness data, so forces cannot be calculated.", mat.name)));
    }
    Mechanics { values, curve, curve_basis, issues }
}

#[cfg(test)]
mod tests {
    #[test]
    fn volume_matches_the_solid_model() {
        for style in [EndStyle::Open, EndStyle::ClosedGround, EndStyle::OpenGround] {
            let mut s = SpringSpec::default();
            (s.bottom.style, s.top.style) = (style, style);
            let c = s.build().unwrap();
            let v = analyse(&c, &mat(1000.0), None, None, None).get("volume").unwrap();
            let solid = crate::mesh::spring_solid(&c, 144, 16).unwrap().check().volume_mm3;
            assert!((v / solid - 1.0).abs() < 0.006, "{style:?} {v} {solid}");
        }
    }

    use super::*;
    use crate::materials::{library, Prop};
    use crate::section::Section;
    use crate::spring::*;

    fn mat(g: f64) -> Material {
        let mut m = library()[0].clone();
        m.shear_modulus_measured = Some(Prop::new(g, "test"));
        m
    }
    fn close(a: f64, b: f64, tol: f64) {
        assert!((a / b - 1.0).abs() < tol, "{a} vs {b}");
    }

    #[test]
    fn round_wire_matches_the_handbook() {
        let s = SpringSpec::default(); // d 4, D 26, Na 6
        let m = analyse(&s.build().unwrap(), &mat(1000.0), None, Some(1.0), None); // light load: no coil has closed yet
        let k = 1000.0 * 256.0 / (8.0 * 26f64.powi(3) * 6.0);
        close(m.get("rate").unwrap(), k, 0.01);
        let tau = wahl(6.5) * 8.0 * 1.0 * 26.0 / (PI * 64.0);
        close(m.get("working_stress").unwrap(), tau, 0.01);
        close(m.get("working_deflection").unwrap(), 1.0 / k, 0.02);
    }

    #[test]
    fn square_wire_matches_the_handbook() {
        let mut s = SpringSpec::default();
        s.section = Section::rect(4.0, 4.0, 0.0);
        let m = analyse(&s.build().unwrap(), &mat(1000.0), None, None, None);
        close(m.get("rate").unwrap(), 1000.0 * 256.0 / (5.59 * 26f64.powi(3) * 6.0) / 1.0125, 0.02);
    }

    #[test]
    fn progressive_spring_stiffens_and_two_starts_double_the_rate() {
        let mut s = SpringSpec::default();
        s.pitch = PitchProfile::DualRate { ratio: 0.6, split: 0.4 };
        s.free_length = 75.0;
        let m = analyse(&s.build().unwrap(), &mat(1000.0), None, None, None);
        assert!(m.curve[55].rate > 1.3 * m.curve[2].rate);
        assert!(m.curve.windows(2).all(|w| w[1].force >= w[0].force));
        let mut two = SpringSpec::default();
        two.free_length = 110.0;
        let one = analyse(&two.build().unwrap(), &mat(1000.0), None, None, None).get("rate").unwrap();
        two.starts = 2;
        let dbl = analyse(&two.build().unwrap(), &mat(1000.0), None, None, None).get("rate").unwrap();
        close(dbl, 2.0 * one, 0.02);
    }

    #[test]
    fn unknown_material_gives_no_force() {
        let m = library().into_iter().find(|m| m.youngs_xy.is_none()).unwrap();
        let r = analyse(&SpringSpec::default().build().unwrap(), &m, None, Some(5.0), None);
        assert!(r.get("rate").is_none() && r.curve.is_empty());
        assert_eq!(r.curve_basis, Basis::Unsupported);
    }

    #[test]
    fn squeeze_ends_at_the_deflection() {
        let c = SpringSpec::default().build().unwrap();
        let e = Elements::new(&c);
        let x = e.load_for(12.0);
        assert!((e.squeeze(x)(c.turns()) - 12.0).abs() < 1e-6);
        assert!((e.deflection(x) - 12.0).abs() < 1e-6);
    }
}
