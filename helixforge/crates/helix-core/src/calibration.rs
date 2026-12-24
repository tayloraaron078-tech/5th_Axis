//! Measured test springs. Fits one number: the effective shear modulus of the printed wire.
use crate::mechanics::Elements;
use crate::section::Torsion;
use crate::spring::SpringSpec;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TestSpring {
    pub id: String,
    pub label: String,
    pub date: String,
    pub material_id: String,
    pub spec: SpringSpec,
    /// Torsion constant of the wire as printed, mm^4.
    pub printed_j: f64,
    pub tau_per_torque: f64,
    /// `[displacement mm, force N]`
    pub points: Vec<[f64; 2]>,
    #[serde(default)]
    pub set_after_unloading: Option<f64>,
    #[serde(default)]
    pub cycles: Option<u32>,
    #[serde(default)]
    pub temperature_c: Option<f64>,
    #[serde(default)]
    pub notes: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Fit {
    pub g: f64,
    pub g_low: f64,
    pub g_high: f64,
    /// RMS force error, percent of the largest measured force.
    pub rms_percent: f64,
    /// `[displacement, measured, fitted]`
    pub points: Vec<[f64; 3]>,
    /// Peak nominal shear stress reached in the test, MPa.
    pub max_stress: f64,
    pub max_displacement: f64,
}

/// At a given displacement the model force is proportional to G, so this is a one-parameter
/// least-squares fit through the origin.
pub fn fit(t: &TestSpring) -> Result<Fit, String> {
    let pts: Vec<_> = t.points.iter().filter(|p| p[0] > 0.0 && p[1] > 0.0).collect();
    if pts.len() < 3 {
        return Err("Enter at least 3 measurements with displacement and force above zero.".into());
    }
    if pts.iter().any(|p| !p[0].is_finite() || !p[1].is_finite()) {
        return Err("A measurement is not a number.".into());
    }
    let c = t.spec.build()?;
    let el = Elements::new(&c);
    if pts.iter().any(|p| p[0] >= el.travel()) {
        return Err(format!("A displacement is past the calculated solid point ({:.1} mm).", el.travel()));
    }
    let model: Vec<f64> = pts.iter().map(|p| el.load_for(p[0]) * t.printed_j).collect();
    let g = pts.iter().zip(&model).map(|(p, m)| p[1] * m).sum::<f64>() / model.iter().map(|m| m * m).sum::<f64>();
    let fmax = pts.iter().map(|p| p[1]).fold(0.0, f64::max);
    let rms = (pts.iter().zip(&model).map(|(p, m)| (p[1] - g * m).powi(2)).sum::<f64>() / pts.len() as f64).sqrt();
    let each: Vec<f64> = pts.iter().zip(&model).map(|(p, m)| p[1] / m).collect();
    let r = c.r(c.turns() / 2.0);
    Ok(Fit {
        g,
        g_low: each.iter().cloned().fold(f64::MAX, f64::min),
        g_high: each.iter().cloned().fold(0.0, f64::max),
        rms_percent: rms / fmax * 100.0,
        points: pts.iter().zip(&model).map(|(p, m)| [p[0], p[1], g * m]).collect(),
        max_stress: fmax / t.spec.starts as f64 * r * t.tau_per_torque,
        max_displacement: pts.iter().map(|p| p[0]).fold(0.0, f64::max),
    })
}

/// Reasons the calibration does not cover this design.
pub fn extrapolation(t: &TestSpring, f: &Fit, spec: &SpringSpec, tor: &Torsion, working_load: Option<f64>) -> Vec<String> {
    let mut out = Vec::new();
    let (a, b) = (spec.section.area(), t.spec.section.area());
    if !(0.5..=2.0).contains(&(a / b)) {
        out.push(format!("wire area {a:.1} mm2, tested at {b:.1} mm2"));
    }
    if std::mem::discriminant(&spec.section.shape) != std::mem::discriminant(&t.spec.section.shape) {
        out.push("a different wire shape was tested".into());
    }
    if let (Some(w), Ok(c)) = (working_load, spec.build()) {
        let s = w / spec.starts as f64 * c.r(c.turns() / 2.0) * tor.tau_per_torque;
        if s > f.max_stress * 1.05 {
            out.push(format!("working stress {s:.1} MPa, tested up to {:.1} MPa", f.max_stress));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_spring(g: f64) -> TestSpring {
        let spec = SpringSpec::default();
        let tor = spec.section.torsion();
        let el = Elements::new(&spec.build().unwrap());
        TestSpring { id: "a".into(), label: "a".into(), date: "".into(), material_id: "x".into(), printed_j: tor.j,
            tau_per_torque: tor.tau_per_torque, points: (1..6).map(|i| [i as f64 * 3.0, el.load_for(i as f64 * 3.0) * tor.j * g]).collect(),
            spec, set_after_unloading: None, cycles: None, temperature_c: None, notes: "".into() }
    }

    #[test]
    fn recovers_a_known_modulus() {
        let f = fit(&test_spring(812.0)).unwrap();
        assert!((f.g - 812.0).abs() < 0.5 && f.rms_percent < 0.01, "{f:?}");
    }

    #[test]
    fn refuses_too_little_or_impossible_data() {
        let mut t = test_spring(800.0);
        t.points.truncate(2);
        assert!(fit(&t).is_err());
        t.points = vec![[1.0, 1.0], [2.0, 2.0], [500.0, 3.0]];
        assert!(fit(&t).unwrap_err().contains("solid"));
    }

    #[test]
    fn warns_outside_the_tested_range() {
        let t = test_spring(800.0);
        let f = fit(&t).unwrap();
        let tor = t.spec.section.torsion();
        assert!(extrapolation(&t, &f, &t.spec, &tor, None).is_empty());
        assert_eq!(extrapolation(&t, &f, &t.spec, &tor, Some(1e4)).len(), 1);
    }
}
