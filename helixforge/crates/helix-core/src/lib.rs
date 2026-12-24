//! HelixForge engine. Units: mm, degrees (angles named `*_deg`), newtons, MPa, seconds, grams.
pub mod api;
pub mod calibration;
pub mod collision;
pub mod direct;
pub mod export;
pub mod gcode;
pub mod job;
pub mod kinematics;
pub mod machine;
pub mod materials;
pub mod mechanics;
pub mod mesh;
pub mod package;
pub mod project;
pub mod report;
pub mod section;
pub mod sim;
pub mod solve;
pub mod spring;
pub mod step;
pub mod strategy;
pub mod toolpath;
pub mod vec3;

use serde::{Deserialize, Serialize};

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Info,
    Warning,
    /// Blocks G-code export.
    Critical,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Issue {
    pub severity: Severity,
    pub code: String,
    pub message: String,
    /// G-code line the issue refers to, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
}

impl Issue {
    pub fn new(severity: Severity, code: &str, message: impl Into<String>) -> Self {
        Issue { severity, code: code.into(), message: message.into(), line: None }
    }
    pub fn at(mut self, line: usize) -> Self {
        self.line = Some(line);
        self
    }
}

pub fn has_critical(issues: &[Issue]) -> bool {
    issues.iter().any(|i| i.severity == Severity::Critical)
}
