//! Machine profile: everything the engine knows about the physical printer.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Measured height of the deck at C0. A Klipper mesh does not turn with the table, so the job file carries this itself.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeckMap {
    pub source: String,
    /// The square grid runs from -half to +half around the table centre.
    pub half: f64,
    /// Rows front to back, points left to right, mm.
    pub rows: Vec<Vec<f64>>,
    /// Part of the slope that stays with the machine when the table turns, mm per mm in X and Y.
    pub lean: [f64; 2],
}

impl DeckMap {
    fn at_c0(&self, p: [f64; 2]) -> f64 {
        let n = self.rows.len().min(self.rows.iter().map(Vec::len).min().unwrap_or(0));
        if n < 2 || !(self.half > 0.0) {
            return 0.0;
        }
        let cell = |v: f64| {
            let u = ((v + self.half) / (2.0 * self.half) * (n - 1) as f64).clamp(0.0, (n - 1) as f64);
            let i = (u as usize).min(n - 2);
            (i, u - i as f64)
        };
        let ((i, u), (j, v)) = (cell(p[0]), cell(p[1]));
        let row = |j: usize| self.rows[j][i] * (1.0 - u) + self.rows[j][i + 1] * u;
        row(j) * (1.0 - v) + row(j + 1) * v
    }

    /// Height of the deck spot `part` (table coordinates) while it is at `machine` (from the table centre).
    pub fn height(&self, part: [f64; 2], machine: [f64; 2]) -> f64 {
        self.at_c0(part) + self.lean[0] * (machine[0] - part[0]) + self.lean[1] * (machine[1] - part[1])
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Table {
    /// Rotation centre in machine X/Y.
    pub centre: [f64; 2],
    pub top_z: f64,
    pub radius: f64,
    /// +1: positive C turns the table counter-clockwise seen from above.
    pub c_sign: f64,
    /// Nothing is wired to the turning part, so C may wind up without limit.
    pub continuous: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deck: Option<DeckMap>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Motion {
    pub max_velocity: f64,
    pub max_accel: f64,
    pub square_corner_velocity: f64,
    pub min_cruise_ratio: f64,
    pub max_z_velocity: f64,
    pub max_z_accel: f64,
    pub b_velocity: f64,
    pub b_accel: f64,
    pub c_velocity: f64,
    pub c_accel: f64,
    /// Sudden B/C speed change allowed between two moves, deg/s.
    pub rotary_corner_velocity: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Extruder {
    pub nozzle_diameter: f64,
    pub filament_diameter: f64,
    /// Klipper `max_extrude_cross_section`, mm2.
    pub max_cross_section: f64,
    pub max_extrude_only_distance: f64,
    pub corner_velocity: f64,
    pub max_temp: f64,
    pub pressure_advance: f64,
    pub flow: f64,
    pub retract: f64,
    pub retract_speed: f64,
}

/// Simplified head geometry. Origin at the tilt pivot, u = +X at B0, y = +Y, w = up.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeadPart {
    pub name: String,
    /// Turns with B.
    pub tilt: bool,
    /// `[u, y, w]` corners of a box. For a cylinder along Y: its bounding box.
    pub min: [f64; 3],
    pub max: [f64; 3],
    #[serde(default)]
    pub cylinder: bool,
    /// Fixed machine X span instead of moving with the carriage (the gantry beam).
    #[serde(default)]
    pub x_world: Option<[f64; 2]>,
}

/// One item that must be confirmed on the real printer before G-code counts as machine-ready.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Check {
    pub id: String,
    pub title: String,
    pub how: String,
    pub done: bool,
    #[serde(default)]
    pub evidence: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MachineProfile {
    pub id: String,
    pub name: String,
    pub firmware: String,
    pub source: String,
    pub x: [f64; 2],
    pub y: [f64; 2],
    pub z: [f64; 2],
    pub b: [f64; 2],
    /// Tilt pivot to nozzle tip, mm.
    pub arm_x: f64,
    pub arm_z: f64,
    /// Sign of B used when both tilts reach the target.
    pub b_side: f64,
    pub table: Table,
    pub motion: Motion,
    pub extruder: Extruder,
    /// Carriage position after G28.
    pub home: [f64; 3],
    pub b_stepper: String,
    pub c_stepper: String,
    pub idle_timeout: f64,
    pub head: Vec<HeadPart>,
    pub checks: Vec<Check>,
}

impl MachineProfile {
    pub fn frankenprinter() -> Self {
        serde_json::from_str(include_str!("../../../profiles/machines/frankenprinter.json")).expect("built-in machine profile")
    }
    pub fn verified(&self) -> bool {
        self.checks.iter().all(|c| c.done)
    }
    pub fn filament_area(&self) -> f64 {
        std::f64::consts::PI * self.extruder.filament_diameter.powi(2) / 4.0
    }
    pub fn validate(&self) -> Result<(), String> {
        for (n, r) in [("X", self.x), ("Y", self.y), ("Z", self.z), ("B", self.b)] {
            if !(r[0] < r[1]) {
                return Err(format!("Machine profile: {n} limits are not in order."));
            }
        }
        let m = &self.motion;
        if [self.arm_x, self.arm_z, m.max_velocity, m.max_accel, m.max_z_velocity, m.max_z_accel, m.b_velocity, m.b_accel,
            m.c_velocity, m.c_accel, m.rotary_corner_velocity, self.extruder.nozzle_diameter, self.extruder.filament_diameter,
            self.extruder.flow, self.table.radius].iter().any(|v| !(*v > 0.0)) {
            return Err("Machine profile: arm lengths, speeds, accelerations and nozzle sizes must be greater than zero.".into());
        }
        if self.table.c_sign.abs() != 1.0 || self.b_side.abs() != 1.0 {
            return Err("Machine profile: axis signs must be +1 or -1.".into());
        }
        Ok(())
    }
}

pub type Sections = BTreeMap<String, BTreeMap<String, String>>;

/// Klipper config text -> sections. Macro bodies are skipped. A SAVE_CONFIG block overrides.
pub fn parse_klipper(text: &str) -> Sections {
    let mut out = Sections::new();
    let mut cur = String::new();
    for raw in text.lines() {
        let line = raw.strip_prefix("#*#").map(|l| l.strip_prefix(' ').unwrap_or(l)).unwrap_or(raw);
        if line.trim_start().starts_with('#') || line.starts_with([' ', '\t']) {
            continue;
        }
        let line = line.split(" #").next().unwrap_or("").trim();
        if line.starts_with('[') {
            cur = line.trim_matches(['[', ']']).trim().to_lowercase();
            out.entry(cur.clone()).or_default();
        } else if let Some((k, v)) = line.split_once([':', '=']) {
            if !cur.is_empty() {
                out.entry(cur.clone()).or_default().insert(k.trim().to_lowercase(), v.trim().to_string());
            }
        }
    }
    out
}

/// Differences between the profile and a Klipper config: `(setting, profile, config)`.
pub fn compare_config(m: &MachineProfile, text: &str) -> Vec<(String, f64, Option<f64>)> {
    let c = parse_klipper(text);
    let get = |s: &str, k: &str| c.get(s).and_then(|s| s.get(k)).and_then(|v| v.parse::<f64>().ok());
    let tilt = format!("manual_stepper {}", m.b_stepper);
    let table = format!("manual_stepper {}", m.c_stepper);
    let rows = [
        ("stepper_x", "position_min", m.x[0]), ("stepper_x", "position_max", m.x[1]),
        ("stepper_y", "position_min", m.y[0]), ("stepper_y", "position_max", m.y[1]),
        ("stepper_z", "position_min", m.z[0]), ("stepper_z", "position_max", m.z[1]),
        ("printer", "max_velocity", m.motion.max_velocity), ("printer", "max_accel", m.motion.max_accel),
        ("printer", "max_z_velocity", m.motion.max_z_velocity), ("printer", "max_z_accel", m.motion.max_z_accel),
        (tilt.as_str(), "velocity", m.motion.b_velocity), (tilt.as_str(), "accel", m.motion.b_accel),
        (table.as_str(), "velocity", m.motion.c_velocity), (table.as_str(), "accel", m.motion.c_accel),
        ("extruder", "nozzle_diameter", m.extruder.nozzle_diameter), ("extruder", "filament_diameter", m.extruder.filament_diameter),
        ("extruder", "max_extrude_cross_section", m.extruder.max_cross_section),
        ("extruder", "max_extrude_only_distance", m.extruder.max_extrude_only_distance),
        ("extruder", "max_temp", m.extruder.max_temp), ("extruder", "pressure_advance", m.extruder.pressure_advance),
        ("idle_timeout", "timeout", m.idle_timeout),
    ];
    rows.iter()
        .map(|(s, k, v)| (format!("[{s}] {k}"), *v, get(s, k)))
        .filter(|(_, v, g)| g.map_or(true, |g| (g - v).abs() > 1e-6))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_profile_is_valid_and_not_verified() {
        let m = MachineProfile::frankenprinter();
        m.validate().unwrap();
        assert!(!m.verified(), "nobody has commissioned spring winding on this printer yet");
    }

    /// Catches drift between the profile and the printer config in the same repository.
    #[test]
    fn profile_matches_the_printer_config() {
        let p = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../tilt_head_build/printer_octopus.cfg");
        let Ok(text) = std::fs::read_to_string(p) else { return };
        let d = compare_config(&MachineProfile::frankenprinter(), &text);
        assert!(d.is_empty(), "profile differs from printer_octopus.cfg: {d:?}");
    }

    #[test]
    fn parser_handles_comments_macros_and_saved_values() {
        let c = parse_klipper("[a b]\nx: 1.5   # note\n[gcode_macro Z]\ngcode:\n  y: 3\n#x: 9\n#*# [a b]\n#*# x = 2.5\n");
        assert_eq!(c["a b"]["x"], "2.5");
        assert!(!c["gcode_macro z"].contains_key("y"));
    }
}
