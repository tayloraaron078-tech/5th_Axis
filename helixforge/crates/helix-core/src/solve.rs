//! Design mode C: find springs that meet stated needs, and say what stands in the way if none do.
use crate::project::Project;
use crate::section::Section;
use crate::spring::{EndStyle, Family, PitchProfile, SpringSpec};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Needs {
    /// Force `force` at `deflection` mm of compression.
    pub force: f64,
    pub deflection: f64,
    /// Accepted error of that force, percent.
    pub tolerance: f64,
    pub max_outer: f64,
    pub min_inner: f64,
    pub free_length: f64,
    /// Longest allowed solid length, 0 = no limit.
    #[serde(default)]
    pub max_solid: f64,
    /// Wanted static safety factor, 0 = do not check.
    #[serde(default)]
    pub safety: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct Candidate {
    pub spec: SpringSpec,
    pub force: f64,
    pub safety: Option<f64>,
    pub solid: f64,
    pub mass: Option<f64>,
    pub passes: usize,
    pub winding_minutes: f64,
    pub score: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct Solution {
    pub candidates: Vec<Candidate>,
    pub tried: usize,
    /// How many designs each limit ruled out, most common first, with a hint.
    pub reasons: Vec<(String, usize)>,
}

pub fn solve(p: &Project, n: &Needs) -> Result<Solution, String> {
    for (k, v) in [("Force", n.force), ("Deflection", n.deflection), ("Tolerance", n.tolerance), ("Largest outside diameter", n.max_outer), ("Free length", n.free_length)] {
        if !(v > 0.0 && v.is_finite()) { return Err(format!("{k} must be above zero.")); }
    }
    if n.deflection >= n.free_length { return Err("The deflection is longer than the spring.".into()); }
    if n.min_inner >= n.max_outer { return Err("The inside diameter must be smaller than the outside diameter.".into()); }
    let g = p.mechanics(&p.spec.build().or_else(|_| SpringSpec::default().build())?);
    if g.get("rate").is_none() {
        return Err(format!("{} has no stiffness data. Enter Young's modulus, or calibrate with a test spring.", p.material.name));
    }
    const WHY: [&str; 6] = [
        "The wire does not fit between the inside and outside diameters: allow a larger outside or a smaller inside diameter.",
        "The coils touch before the wanted deflection: make the spring longer or wider, or ask for less travel.",
        "The solid length is over the limit: use fewer or thinner coils, or allow a longer solid length.",
        "The stress leaves too little safety: use more travel at less force, a wider spring, or a stronger material.",
        "No whole design hits the force: widen the tolerance or the diameter range.",
        "The shape itself is not possible (coil spacing or steepness): change the free length.",
    ];
    let mut why = [0usize; 6];
    let (mut out, mut tried) = (Vec::new(), 0);
    let k = n.force / n.deflection;
    let base = |d: f64, od: f64, coils: f64| SpringSpec {
        family: Family::Cylindrical, outer_diameter: od, section: Section::circle(d), free_length: n.free_length, total_coils: coils,
        pitch: PitchProfile::Constant, starts: 1, ..p.spec.clone()
    };
    let at = |c: &crate::spring::Curve, load: f64| Project { spec: c.spec.clone(), working_load: load, ..p.clone() }.mechanics(c);
    let dead = SpringSpec::inactive_turns(&p.spec.bottom) + SpringSpec::inactive_turns(&p.spec.top);
    for di in 0..=24 {
        let d = 2.0 + 0.25 * di as f64;
        for oi in 0..6 {
            let od = n.max_outer * (1.0 - 0.08 * oi as f64);
            tried += 1;
            if od - 2.0 * d < n.min_inner.max(d) { why[0] += 1; continue; }
            // Rate is inversely proportional to the active coils: measure once, then scale.
            let guess = dead + 4.0;
            let probe = SpringSpec { free_length: (guess + 2.0) * d * 2.5, ..base(d, od, guess) };
            let Some(k0) = probe.build().ok().and_then(|c| at(&c, 0.0).get("rate")) else { why[5] += 1; continue };
            let mut coils = dead + 4.0 * k0 / k;
            if !(coils - dead >= 1.5) { why[4] += 1; continue; }
            let solid = coils * d * if matches!(p.spec.bottom.style, EndStyle::Closed | EndStyle::Open) { 1.05 } else { 1.0 };
            if n.free_length - solid <= n.deflection { why[1] += 1; continue; }
            if n.max_solid > 0.0 && solid > n.max_solid { why[2] += 1; continue; }
            // Two corrections for coils that close early.
            let mut hit = None;
            for _ in 0..3 {
                let s = base(d, od, (coils * 100.0).round() / 100.0);
                let Ok(c) = s.build() else { break };
                if crate::has_critical(&c.check()) { break; }
                let el = crate::mechanics::Elements::new(&c);
                if el.travel() <= n.deflection { break; }
                let m = at(&c, 0.0);
                let Some(gj) = m.get("rate").map(|r| r / el.rate()) else { break };
                let f = el.load_for(n.deflection) * gj;
                hit = Some((s, f, c));
                if (f / n.force - 1.0).abs() < 0.01 { break; }
                coils = dead + (coils - dead) * f / n.force;
            }
            let Some((s, f, c)) = hit else { why[5] += 1; continue };
            if (f / n.force - 1.0).abs() * 100.0 > n.tolerance { why[4] += 1; continue; }
            let m = at(&c, f);
            let safety = m.get("safety");
            if n.safety > 0.0 && safety.map_or(false, |x| x < n.safety) { why[3] += 1; continue; }
            let solid = m.get("solid_length").unwrap_or(solid);
            if n.max_solid > 0.0 && solid > n.max_solid { why[2] += 1; continue; }
            let Ok(b) = crate::toolpath::bead_plan(&s.section, &p.settings) else { why[5] += 1; continue };
            let minutes = b.passes as f64 * c.wire_length() / p.settings.wind_speed / 60.0;
            // Prefer stress margin (up to 4x), then short winding time.
            let score = safety.unwrap_or(1.0).min(4.0) - minutes / 60.0 - (f / n.force - 1.0).abs() * 5.0;
            out.push(Candidate { force: f, safety, solid, mass: m.get("mass"), passes: b.passes, winding_minutes: minutes, spec: s, score });
        }
    }
    out.sort_by(|a, b| b.score.total_cmp(&a.score));
    out.truncate(8);
    let mut reasons: Vec<_> = WHY.iter().zip(why).filter(|(_, n)| *n > 0).map(|(t, n)| (t.to_string(), n)).collect();
    reasons.sort_by(|a, b| b.1.cmp(&a.1));
    Ok(Solution { candidates: out, tried, reasons })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn needs() -> Needs {
        Needs { force: 5.0, deflection: 15.0, tolerance: 5.0, max_outer: 34.0, min_inner: 12.0, free_length: 60.0, max_solid: 0.0, safety: 2.0 }
    }

    #[test]
    fn candidates_meet_every_need_when_checked_again() {
        let p = Project::default();
        let s = solve(&p, &needs()).unwrap();
        assert!(!s.candidates.is_empty(), "{:?}", s.reasons);
        for c in &s.candidates {
            let q = Project { spec: c.spec.clone(), working_load: c.force, ..p.clone() };
            let m = q.mechanics(&c.spec.build().unwrap());
            assert!((m.get("working_deflection").unwrap() - 15.0).abs() < 0.2, "{:?}", m.get("working_deflection"));
            assert!((c.force / 5.0 - 1.0).abs() <= 0.05);
            assert!(m.get("safety").unwrap() >= 2.0);
            assert!(c.spec.outer_diameter <= 34.0 && c.spec.outer_diameter - 2.0 * c.spec.section.width >= 12.0);
        }
    }

    #[test]
    fn impossible_needs_are_explained() {
        let p = Project::default();
        let s = solve(&p, &Needs { force: 500.0, max_outer: 15.0, ..needs() }).unwrap();
        assert!(s.candidates.is_empty() && !s.reasons.is_empty());
        assert!(solve(&p, &Needs { deflection: 70.0, ..needs() }).is_err());
        let mut p = Project::default();
        p.material = crate::materials::library().into_iter().find(|m| m.youngs_xy.is_none()).unwrap();
        assert!(solve(&p, &needs()).unwrap_err().contains("stiffness"));
    }
}
