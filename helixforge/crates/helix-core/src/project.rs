//! The native project file (.hforge): versioned JSON holding everything needed to repeat a design.
use crate::calibration::{self, TestSpring};
use crate::machine::MachineProfile;
use crate::materials::{library, Material};
use crate::mechanics::{analyse, Mechanics};
use crate::section::Torsion;
use crate::spring::{Curve, SpringSpec};
use crate::toolpath::Settings;
use crate::{Issue, Severity};
use serde::{Deserialize, Serialize};

pub const FORMAT: &str = "helixforge-project";
pub const VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub format: String,
    pub version: u32,
    pub app_version: String,
    pub name: String,
    pub spec: SpringSpec,
    pub material: Material,
    /// N, 0 = not given.
    #[serde(default)]
    pub working_load: f64,
    #[serde(default)]
    pub settings: Settings,
    pub machine: MachineProfile,
    #[serde(default)]
    pub tests: Vec<TestSpring>,
    /// Id of the test spring whose stiffness is used.
    #[serde(default)]
    pub active_test: Option<String>,
}

impl Default for Project {
    fn default() -> Self {
        Project {
            format: FORMAT.into(), version: VERSION, app_version: crate::APP_VERSION.into(), name: "CompressionSpring_001".into(),
            spec: SpringSpec::default(), material: library()[0].clone(), working_load: 5.0, settings: Settings::default(),
            machine: MachineProfile::frankenprinter(), tests: Vec::new(), active_test: None,
        }
    }
}

impl Project {
    pub fn from_json(text: &str) -> Result<Self, String> {
        let v: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("Not a HelixForge project: {e}"))?;
        if v["format"] != FORMAT {
            return Err("This file is not a HelixForge project.".into());
        }
        match v["version"].as_u64() {
            Some(n) if n > VERSION as u64 => Err(format!("This project was saved by a newer HelixForge (format {n}). Update the app to open it.")),
            Some(1) => serde_json::from_value(v).map_err(|e| format!("The project file is damaged: {e}")),
            _ => Err("The project file has no valid version number.".into()),
        }
    }
    pub fn to_json(&self) -> String {
        let mut p = self.clone();
        p.app_version = crate::APP_VERSION.into();
        serde_json::to_string_pretty(&p).expect("project serialises") + "\n"
    }
    pub fn nozzle_temp(&self) -> f64 {
        if self.settings.nozzle_temp > 0.0 { self.settings.nozzle_temp } else { self.material.nozzle_temp.as_ref().map_or(0.0, |t| t.value) }
    }

    /// Mechanics of the wire as it is wound (or of the ideal shape if it cannot be wound), using
    /// the active test spring when it belongs to the same material.
    pub fn mechanics(&self, c: &Curve) -> Mechanics {
        let printed: Option<(Torsion, f64)> = crate::toolpath::bead_plan(&self.spec.section, &self.settings).ok().map(|b| (b.torsion, b.printed_area));
        let mut extra = Vec::new();
        let test = self.active_test.as_ref().and_then(|id| self.tests.iter().find(|t| t.id == *id));
        let g = test.and_then(|t| {
            if t.material_id != self.material.id {
                extra.push(Issue::new(Severity::Warning, "calibration", format!("The test spring \"{}\" was made from another material and is not used.", t.label)));
                return None;
            }
            match calibration::fit(t) {
                Ok(f) => {
                    let tor = printed.map_or_else(|| self.spec.section.torsion(), |p| p.0);
                    let why = calibration::extrapolation(t, &f, &self.spec, &tor, Some(self.working_load).filter(|w| *w > 0.0));
                    if !why.is_empty() {
                        extra.push(Issue::new(Severity::Warning, "extrapolation", format!("Outside what the test spring covers: {}.", why.join("; "))));
                    }
                    Some((f.g, f.g_low, f.g_high))
                }
                Err(e) => {
                    extra.push(Issue::new(Severity::Warning, "calibration", e));
                    None
                }
            }
        });
        let mut m = analyse(c, &self.material, g, Some(self.working_load), printed);
        m.issues.extend(extra);
        m
    }
}

/// Safe folder / file name.
pub fn file_stem(name: &str) -> String {
    let s: String = name.trim().chars().map(|c| if c.is_alphanumeric() || "-_".contains(c) { c } else { '_' }).take(80).collect();
    let up = s.to_uppercase();
    let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&up.as_str())
        || (up.len() == 4 && (up.starts_with("COM") || up.starts_with("LPT")) && up.ends_with(|c: char| c.is_ascii_digit()));
    if s.is_empty() || reserved { format!("Spring_{s}") } else { s }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stress_does_not_depend_on_bead_steps_and_calibration_is_consistent() {
        let mut p = Project::default();
        let c = p.spec.build().unwrap();
        let stress = |p: &Project| p.mechanics(&c).get("working_stress").unwrap();
        let a = stress(&p);
        p.settings.bead_height = 0.15;
        assert!((stress(&p) / a - 1.0).abs() < 0.01);
        // A test spring that behaves exactly as calculated must not change the prediction.
        let m = p.mechanics(&c);
        let b = crate::toolpath::bead_plan(&p.spec.section, &p.settings).unwrap();
        p.tests.push(TestSpring { id: "a".into(), label: String::new(), date: String::new(), material_id: p.material.id.clone(), spec: p.spec.clone(),
            printed_j: b.torsion.j, tau_per_torque: b.torsion.tau_per_torque, set_after_unloading: None, cycles: None, temperature_c: None, notes: String::new(),
            points: m.curve.iter().filter(|q| q.displacement > 2.0 && q.displacement < 25.0).map(|q| [q.displacement, q.force]).collect() });
        p.active_test = Some("a".into());
        let n = p.mechanics(&c);
        assert_eq!(n.curve_basis, crate::materials::Basis::Calibrated);
        assert!((n.get("rate").unwrap() / m.get("rate").unwrap() - 1.0).abs() < 0.003);
    }

    #[test]
    fn round_trip() {
        let mut p = Project::default();
        p.spec.section.shape = crate::section::Shape::Polygon { points: vec![[0.0, 0.1], [0.2, 0.3], [0.4, 0.0]] };
        p.spec.pitch = crate::spring::PitchProfile::Custom { points: vec![[0.0, 1.0], [1.0, 2.0]] };
        assert_eq!(Project::from_json(&p.to_json()).unwrap(), p);
    }

    #[test]
    fn refuses_foreign_newer_and_damaged_files() {
        assert!(Project::from_json("{}").unwrap_err().contains("not a HelixForge"));
        assert!(Project::from_json("nonsense").is_err());
        let t = Project::default().to_json();
        assert!(Project::from_json(&t.replace("\"version\": 1", "\"version\": 9")).unwrap_err().contains("newer"));
        assert!(Project::from_json(&t.replace("\"free_length\": 60.0", "\"free_length\": \"x\"")).unwrap_err().contains("damaged"));
    }

    #[test]
    fn names_are_safe_paths() {
        assert_eq!(file_stem("../a b:c"), "___a_b_c");
        assert_eq!(file_stem("con"), "Spring_con");
        assert_eq!(file_stem(""), "Spring_");
    }
}
