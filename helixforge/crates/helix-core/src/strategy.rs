//! Which way of making this spring is physically sensible, and why.
use crate::machine::MachineProfile;
use crate::spring::Curve;
use crate::toolpath::Settings;
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Recommended,
    Possible,
    Rejected,
}

#[derive(Clone, Debug, Serialize)]
pub struct Strategy {
    pub id: &'static str,
    pub name: &'static str,
    pub verdict: Verdict,
    /// True if HelixForge writes the G-code itself.
    pub native: bool,
    pub reasons: Vec<String>,
}

/// `winding` = None if the winding job passed every check, otherwise what stopped it.
pub fn evaluate(c: &Curve, s: &Settings, m: &MachineProfile, winding: Option<String>) -> Vec<Strategy> {
    let pitch = c.body_lead / c.spec.starts as f64;
    let length = c.wire_length();
    let index = 2.0 * c.r(c.turns() / 2.0) / (c.bounds.1 - c.bounds.0);
    let angle = (c.body_lead / (2.0 * std::f64::consts::PI * c.r(c.turns() / 2.0))).atan().to_degrees();
    // Sock: lowest tilting part directly above the nozzle.
    let sock = m.head.iter().filter(|p| p.tilt && p.min[0] < 0.0 && p.max[0] > 0.0 && p.min[1] < 0.0 && p.max[1] > 0.0)
        .min_by(|a, b| a.min[2].total_cmp(&b.min[2]));
    let (stick, half) = sock.map_or((2.0, 7.0), |p| (m.arm_z + p.min[2], p.max[0]));
    let mut v = Vec::new();
    v.push(match winding {
        None => Strategy { id: "mandrel", name: "Mandrel winding (5-axis)", verdict: Verdict::Recommended, native: true, reasons: vec![
            "Every bead follows the wire from end to end, so no layer line crosses it.".into(),
            "Every bead rests on the mandrel or on the bead below: nothing hangs free.".into(),
            format!("The nozzle lies at {:.0} deg and the table turns the part, so one side approach reaches the whole spring.", s.wind_tilt),
        ]},
        Some(why) => Strategy { id: "mandrel", name: "Mandrel winding (5-axis)", verdict: Verdict::Rejected, native: true, reasons: vec![why] },
    });
    v.push(Strategy { id: "planar", name: "Flat layers with supports (your slicer)", verdict: Verdict::Possible, native: false, reasons: vec![
        "Export the 3MF or STEP and slice it in Forca with supports.".into(),
        format!("Layer lines cross the wire at {angle:.0} deg to its length. Springs load the wire in twist, which pulls on those joints."),
        "HelixForge does not write or check this G-code.".into(),
    ]});
    let reach = (half / stick).atan().to_degrees();
    v.push(Strategy { id: "stacked", name: "Helical layers on a printed support wall", verdict: Verdict::Rejected, native: false, reasons: vec![
        format!("Each finished turn ends in a step one pitch high ({pitch:.1} mm). The nozzle reaches only {stick:.1} mm below the sock."),
        if pitch < stick { "The step would fit, but every bead would have to stop and restart at it.".into() }
        else { format!("Reaching past the step would need a tilt of about {reach:.0} deg toward it, which points the head into the turn above.") },
    ]});
    v.push(Strategy { id: "free", name: "Free-air extrusion", verdict: Verdict::Rejected, native: false, reasons: vec![
        format!("All {length:.0} mm of wire would hang in the air. Five axes do not remove gravity: a soft strand sags before it cools."),
        format!("A {:.1} mm wire would also need one very thick strand instead of bonded beads.", c.bounds.3 - c.bounds.2),
    ]});
    let _ = index;
    v
}
