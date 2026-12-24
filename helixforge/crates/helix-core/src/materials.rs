//! Materials. A property is either sourced or absent: nothing here is guessed.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Basis {
    /// Closed-form result from given values.
    Theoretical,
    /// Uses a stiffness measured on your own test spring.
    Calibrated,
    /// Uses a value derived from other data, or from specimens unlike this print.
    Estimate,
    /// Not enough data.
    Unsupported,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Prop {
    pub value: f64,
    #[serde(default)]
    pub spread: f64,
    pub source: String,
}

impl Prop {
    pub fn new(value: f64, source: &str) -> Self {
        Prop { value, spread: 0.0, source: source.into() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Material {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub manufacturer: String,
    #[serde(default)]
    pub notes: String,
    /// g/cm3
    #[serde(default)]
    pub density: Option<Prop>,
    #[serde(default)]
    pub youngs_xy: Option<Prop>,
    #[serde(default)]
    pub youngs_z: Option<Prop>,
    #[serde(default)]
    pub poisson: Option<Prop>,
    #[serde(default)]
    pub shear_modulus_measured: Option<Prop>,
    #[serde(default)]
    pub tensile_xy: Option<Prop>,
    #[serde(default)]
    pub tensile_z: Option<Prop>,
    #[serde(default)]
    pub shear_strength: Option<Prop>,
    #[serde(default)]
    pub elongation_xy_pct: Option<Prop>,
    #[serde(default)]
    pub water_absorption_pct: Option<Prop>,
    #[serde(default)]
    pub heat_deflection_c: Option<Prop>,
    #[serde(default)]
    pub nozzle_temp: Option<Prop>,
    #[serde(default)]
    pub bed_temp: Option<Prop>,
    #[serde(default)]
    pub fan_percent: Option<Prop>,
    /// mm3/s
    #[serde(default)]
    pub max_flow: Option<Prop>,
}

#[derive(Clone, Debug)]
pub struct Shear {
    pub value: f64,
    pub low: f64,
    pub high: f64,
    pub basis: Basis,
    pub note: String,
}

impl Material {
    /// Measured on a test spring > measured G > E / (2 (1 + nu)).
    pub fn shear_modulus(&self, calibrated: Option<(f64, f64, f64)>) -> Option<Shear> {
        if let Some((value, low, high)) = calibrated {
            return Some(Shear { value, low, high, basis: Basis::Calibrated,
                note: format!("From your measured test spring: effective G = {value:.0} MPa.") });
        }
        if let Some(g) = &self.shear_modulus_measured {
            return Some(Shear { value: g.value, low: g.value - g.spread, high: g.value + g.spread,
                basis: Basis::Theoretical, note: format!("G = {:.0} MPa ({}).", g.value, g.source) });
        }
        let e = self.youngs_xy.as_ref()?;
        let of = |e: f64, nu: f64| e / (2.0 * (1.0 + nu));
        let (nu, nl, nh, text) = match &self.poisson {
            Some(p) => (p.value, p.value - p.spread, p.value + p.spread, format!("Poisson's ratio {:.2} ({})", p.value, p.source)),
            None => (0.36, 0.30, 0.42, "Poisson's ratio unknown: 0.30 to 0.42 assumed".to_string()),
        };
        Some(Shear {
            value: of(e.value, nu), low: of(e.value - e.spread, nh), high: of(e.value + e.spread, nl),
            basis: Basis::Estimate,
            note: format!("G = E / (2(1+v)) from E = {:.0} MPa ({}). {text}. Moulded or flat test bars, not a printed spring.", e.value, e.source),
        })
    }
}

/// Built-in library: sourced data first, then empty templates.
pub fn library() -> Vec<Material> {
    let mut v: Vec<Material> = serde_json::from_str(include_str!("../data/materials.json")).expect("built-in materials.json");
    for (id, name) in [
        ("petg", "PETG"), ("pctg", "PCTG"), ("abs", "ABS"), ("asa", "ASA"), ("pc", "PC"), ("pa6", "PA6"), ("pa12", "PA12"),
        ("pa6-gf25", "PA6-GF25"), ("pa12-cf", "PA12-CF"), ("ppa-cf", "PPA-CF"), ("pps-cf", "PPS-CF"), ("tpu-85a", "TPU 85A"),
        ("tpu-90a", "TPU 90A"), ("tpu-95a", "TPU 95A"), ("tpe", "TPE"), ("pp", "Polypropylene"), ("pom", "POM"), ("custom", "Custom material"),
    ] {
        v.push(serde_json::from_value(serde_json::json!({ "id": id, "name": name,
            "notes": "Template without data. Fill in values from your filament's data sheet, or measure a test spring." })).unwrap());
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_is_sourced_and_unique() {
        let l = library();
        let mut ids: Vec<_> = l.iter().map(|m| m.id.clone()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), l.len());
        for m in &l {
            let v = serde_json::to_value(m).unwrap();
            for (k, p) in v.as_object().unwrap() {
                if let Some(src) = p.get("source") {
                    assert!(src.as_str().unwrap().len() > 10, "{} {k} has no source", m.id);
                }
            }
        }
        assert!(l.iter().find(|m| m.id == "petg").unwrap().youngs_xy.is_none());
    }

    #[test]
    fn shear_modulus_order() {
        let mut m = library()[0].clone();
        let g = m.shear_modulus(None).unwrap();
        assert_eq!(g.basis, Basis::Estimate);
        assert!(g.low < g.value && g.value < g.high);
        m.shear_modulus_measured = Some(Prop::new(900.0, "measured in a test"));
        assert_eq!(m.shear_modulus(None).unwrap().value, 900.0);
        assert_eq!(m.shear_modulus(Some((700.0, 650.0, 750.0))).unwrap().basis, Basis::Calibrated);
    }
}
