//! Mandrel winding: the native 5-axis manufacturing strategy.
//!
//! 1. A thin-walled mandrel is printed upright by spinning the table under a still nozzle, so it is
//!    round about the real C axis even if the table centre is slightly off.
//! 2. After a filament swap the head tilts to about -85 deg and lays every bead along the wire,
//!    from one spring end to the other, on the mandrel and then on the beads below.
//!
//! Beads run along the wire, so no layer line crosses it. Every bead rests on something.
use crate::kinematics::{inverse, limit_error, Joint};
use crate::machine::MachineProfile;
use crate::section::{bounds, polygon_torsion, Section, Torsion, P2};
use crate::spring::Curve;
use crate::vec3::*;
use crate::{Issue, Severity};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MandrelMode {
    /// Print it first, in the same job.
    Print,
    /// A mandrel you made is already centred on the table (mounted during a pause).
    Existing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Release {
    /// Mandrel and spring from materials that do not bond, swapped at a pause.
    FilamentSwap,
    /// Pause to wrap the mandrel in tape.
    Tape,
    /// Nothing: same material straight on the mandrel.
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    Full,
    MandrelOnly,
    /// Winding motion without heat or filament, lifted 5 mm, first and last passes only.
    DryRun,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub bead_width: f64,
    pub bead_height: f64,
    pub wind_speed: f64,
    pub mandrel_speed: f64,
    pub travel_speed: f64,
    pub flow: f64,
    /// Nozzle temperature for the spring. 0 = from the material.
    pub nozzle_temp: f64,
    pub mandrel_temp: f64,
    pub fan_percent: f64,
    pub max_flow: f64,
    /// Head tilt while winding, degrees (positive number).
    pub wind_tilt: f64,
    /// Nozzle leaning along the path, degrees. + = leaning toward where it is going on odd passes.
    pub lead_angle: f64,
    /// Largest allowed angle between nozzle and surface normal.
    pub max_off_normal: f64,
    /// Largest sideways overhang from one bead layer to the next, degrees from the layer below.
    pub max_overhang: f64,
    pub segment_deg: f64,
    pub mandrel_mode: MandrelMode,
    pub release: Release,
    pub mandrel_walls: u32,
    pub mandrel_wall_width: f64,
    pub mandrel_layer: f64,
    pub brim_width: f64,
    pub top_margin: f64,
    /// Added to the mandrel radius: + for tape thickness taken off, or to correct a measured mandrel.
    pub mandrel_offset: f64,
    /// Smallest clearance between the head and anything printed.
    pub clearance: f64,
    pub pause_minutes: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            bead_width: 0.65, bead_height: 0.25, wind_speed: 15.0, mandrel_speed: 30.0, travel_speed: 60.0, flow: 0.93,
            nozzle_temp: 0.0, mandrel_temp: 235.0, fan_percent: 100.0, max_flow: 6.0, wind_tilt: 85.0, lead_angle: 0.0,
            max_off_normal: 15.0, max_overhang: 50.0, segment_deg: 6.0, mandrel_mode: MandrelMode::Print,
            release: Release::FilamentSwap, mandrel_walls: 2, mandrel_wall_width: 0.65, mandrel_layer: 0.3, brim_width: 8.0,
            top_margin: 5.0, mandrel_offset: 0.0, clearance: 0.8, pause_minutes: 120.0,
        }
    }
}

impl Settings {
    pub fn validate(&self, m: &MachineProfile) -> Result<(), String> {
        let d = m.extruder.nozzle_diameter;
        let r = |n: &str, v: f64, lo: f64, hi: f64| {
            if v.is_finite() && v >= lo - 1e-9 && v <= hi + 1e-9 { Ok(()) } else { Err(format!("{n} must be between {lo:.2} and {hi:.2} (now {v}).")) }
        };
        r("Bead width", self.bead_width, 0.8 * d, 2.0 * d)?;
        r("Bead height", self.bead_height, 0.1, 0.75 * d)?;
        r("Mandrel wall width", self.mandrel_wall_width, 0.8 * d, 2.0 * d)?;
        r("Mandrel layer height", self.mandrel_layer, 0.1, 0.75 * d)?;
        r("Winding speed", self.wind_speed, 1.0, 100.0)?;
        r("Mandrel speed", self.mandrel_speed, 1.0, 100.0)?;
        r("Travel speed", self.travel_speed, 5.0, 200.0)?;
        r("Flow multiplier", self.flow, 0.5, 1.5)?;
        r("Maximum volumetric flow", self.max_flow, 0.5, 40.0)?;
        r("Winding tilt", self.wind_tilt, 45.0, m.b[1].abs().min(m.b[0].abs()))?;
        r("Lead angle", self.lead_angle, -15.0, 15.0)?;
        r("Off-normal limit", self.max_off_normal, 0.0, 30.0)?;
        r("Overhang limit", self.max_overhang, 0.0, 70.0)?;
        r("Segment angle", self.segment_deg, 0.5, 30.0)?;
        r("Brim width", self.brim_width, 0.0, 40.0)?;
        r("Mandrel walls", self.mandrel_walls as f64, 1.0, 6.0)?;
        r("Top margin", self.top_margin, 0.0, 50.0)?;
        r("Mandrel offset", self.mandrel_offset, -2.0, 2.0)?;
        r("Clearance", self.clearance, 0.2, 5.0)?;
        r("Fan", self.fan_percent, 0.0, 100.0)?;
        r("Mandrel temperature", self.mandrel_temp, 170.0, m.extruder.max_temp)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Travel,
    Retract,
    Prime,
    Brim,
    Mandrel,
    Wind,
    /// Short move between beads without extruding.
    Step,
}

impl Kind {
    pub const ALL: [Kind; 7] = [Kind::Travel, Kind::Retract, Kind::Prime, Kind::Brim, Kind::Mandrel, Kind::Wind, Kind::Step];
    pub fn tag(self) -> &'static str {
        ["TRAVEL", "RETRACT", "PRIME", "BRIM", "MANDREL", "WIND", "STEP"][self as usize]
    }
}

/// What the move is meant to do, in part coordinates. The G-code check compares against this.
#[derive(Clone, Copy, Debug)]
pub struct Planned {
    pub tip: V3,
    pub mid: V3,
    pub dir: V3,
}

#[derive(Clone, Debug)]
pub enum Cmd {
    Raw(String),
    Comment(String),
    /// Bead group: kind, pass number, bead width and height.
    Group { kind: Kind, pass: usize, w: f64, h: f64 },
    Move { j: Joint, e: f64, seconds: f64, kind: Kind, planned: Option<Planned> },
}

/// One radial layer of the wire: width interval and beads.
#[derive(Clone, Debug, Serialize)]
pub struct BeadLayer {
    pub n0: f64,
    pub n1: f64,
    pub a0: f64,
    pub a1: f64,
    pub beads: usize,
    pub bead_width: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct BeadPlan {
    pub layers: Vec<BeadLayer>,
    pub passes: usize,
    /// Outline of the wire as printed.
    pub outline: Vec<P2>,
    pub ideal_area: f64,
    pub printed_area: f64,
    pub torsion: Torsion,
}

/// Slice the wire cross-section into radial bead layers. Lower layers are widened where the
/// wire would otherwise overhang more than the limit.
pub fn bead_plan(sec: &Section, s: &Settings) -> Result<BeadPlan, String> {
    let poly = sec.polygon(24);
    let (n0, n1, ..) = bounds(&poly);
    let count = ((n1 - n0) / s.bead_height).round().max(1.0) as usize;
    let h = (n1 - n0) / count as f64;
    let mut iv = Vec::new();
    for i in 0..count {
        let n = n0 + (i as f64 + 0.5) * h;
        let mut x: Vec<f64> = (0..poly.len()).filter_map(|k| {
            let (p, q) = (poly[k], poly[(k + 1) % poly.len()]);
            ((p[0] > n) != (q[0] > n)).then(|| p[1] + (q[1] - p[1]) * (n - p[0]) / (q[0] - p[0]))
        }).collect();
        x.sort_by(f64::total_cmp);
        if x.len() != 2 {
            return Err("This wire shape has a notch that beads cannot follow. Use a convex cross-section.".into());
        }
        iv.push((x[0], x[1]));
    }
    let grow = h * s.max_overhang.to_radians().tan();
    for i in (0..count - 1).rev() {
        iv[i].0 = iv[i].0.min(iv[i + 1].0 + grow);
        iv[i].1 = iv[i].1.max(iv[i + 1].1 - grow);
    }
    let mut layers = Vec::new();
    for (i, (a0, a1)) in iv.into_iter().enumerate() {
        let width = a1 - a0;
        let beads = (width / s.bead_width).round().max(1.0) as usize;
        // A lone bead cannot be narrower than the nozzle can lay down.
        let bw = (width / beads as f64).max(0.75 * s.bead_width);
        let half = bw * beads as f64 / 2.0;
        let mid = (a0 + a1) / 2.0;
        layers.push(BeadLayer { n0: n0 + i as f64 * h, n1: n0 + (i + 1) as f64 * h, a0: mid - half, a1: mid + half, beads, bead_width: bw });
    }
    let mut outline: Vec<P2> = layers.iter().flat_map(|l| [[l.n0, l.a1], [l.n1, l.a1]]).collect();
    outline.extend(layers.iter().rev().flat_map(|l| [[l.n1, l.a0], [l.n0, l.a0]]));
    outline.reverse();
    outline.dedup_by(|a, b| (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-9);
    Ok(BeadPlan {
        passes: layers.iter().map(|l| l.beads).sum(),
        printed_area: layers.iter().map(|l| (l.a1 - l.a0) * (l.n1 - l.n0)).sum(),
        ideal_area: sec.area(),
        // Stiffness of the wire as printed, but the stress of the smooth shape: at the tiny notches
        // between beads a calculated peak only depends on the grid, so it would mean nothing.
        torsion: Torsion { tau_per_torque: sec.torsion().tau_per_torque, ..polygon_torsion(&outline) },
        outline, layers,
    })
}

/// Outer mandrel radius over height, spring coordinates (z = 0 at the spring's bottom face).
#[derive(Clone, Debug, Serialize)]
pub struct Mandrel {
    pub profile: Vec<P2>,
    /// Height of the spring's bottom face above the deck.
    pub base: f64,
    pub height: f64,
    pub removal: String,
    pub slides_off: bool,
}

impl Mandrel {
    pub fn radius(&self, z: f64) -> f64 {
        let p = &self.profile;
        if z <= p[0][0] { return p[0][1]; }
        let i = p.partition_point(|q| q[0] < z);
        if i >= p.len() { return p[p.len() - 1][1]; }
        let (a, b) = (p[i - 1], p[i]);
        a[1] + (b[1] - a[1]) * (z - a[0]) / (b[0] - a[0]).max(1e-12)
    }
}

pub struct Plan {
    pub cmds: Vec<Cmd>,
    pub beads: BeadPlan,
    pub mandrel: Mandrel,
    pub issues: Vec<Issue>,
    pub scope: Scope,
    pub z_offset: f64,
    pub max_off_normal: f64,
}

struct Planner<'a> {
    m: &'a MachineProfile,
    s: &'a Settings,
    cur: Joint,
    c_shift: f64,
    retracted: bool,
    dry: bool,
    pass: usize,
    out: Vec<Cmd>,
}

/// Point of a rotary path: cylindrical part coordinates with unwrapped azimuth.
#[derive(Clone, Copy)]
struct Pt {
    r: f64,
    phi: f64,
    z: f64,
    /// Nozzle direction: elevation above horizontal, degrees (90 = upright).
    elev: f64,
    h: f64,
}

impl Pt {
    fn xyz(&self) -> V3 {
        let (s, c) = self.phi.to_radians().sin_cos();
        [self.r * c, self.r * s, self.z]
    }
}

impl<'a> Planner<'a> {
    fn raw(&mut self, s: impl Into<String>) {
        self.out.push(Cmd::Raw(s.into()));
    }
    fn note(&mut self, s: impl Into<String>) {
        self.out.push(Cmd::Comment(s.into()));
    }

    fn joint(&self, p: &Pt, c_near: f64) -> Result<Joint, String> {
        let lead = if p.elev < 89.0 { self.s.lead_angle } else { 0.0 };
        let (sa, ca) = (p.phi + lead).to_radians().sin_cos();
        let (se, ce) = if p.elev >= 90.0 { (1.0, 0.0) } else { p.elev.to_radians().sin_cos() };
        inverse(self.m, p.xyz(), [ce * ca, ce * sa, se], c_near)
    }
    /// Table angle that brings azimuth `phi` under the nozzle, near the present turn count.
    fn hint(&self, phi: f64) -> f64 {
        -self.m.table.c_sign * phi + self.c_shift
    }
    fn anchor(&mut self, phi: f64) {
        self.c_shift += 360.0 * ((self.cur.c - self.hint(phi)) / 360.0).round();
    }

    fn go(&mut self, j: Joint, kind: Kind, slow: f64) -> Result<(), String> {
        if let Some(e) = limit_error(self.m, &j) {
            return Err(format!("Travel move out of range: {e}"));
        }
        let (a, mo) = (self.cur, &self.m.motion);
        let xy = (j.x - a.x).hypot(j.y - a.y);
        let t = (xy / self.s.travel_speed).max((j.z - a.z).abs() / (mo.max_z_velocity * 0.8))
            .max((j.b - a.b).abs() / (mo.b_velocity * 0.7)).max((j.c - a.c).abs() / (mo.c_velocity * 0.95)) * slow;
        if t > 1e-9 {
            self.out.push(Cmd::Move { j, e: 0.0, seconds: t, kind, planned: None });
            self.cur = j;
        }
        Ok(())
    }
    fn e_only(&mut self, e: f64) {
        if !self.dry && e != 0.0 {
            let v = self.m.extruder.retract_speed;
            self.out.push(Cmd::Move { j: self.cur, e, seconds: e.abs() / v, kind: Kind::Retract, planned: None });
        }
    }
    fn retract(&mut self) {
        if !self.retracted {
            self.e_only(-self.m.extruder.retract);
            self.retracted = true;
        }
    }
    fn unretract(&mut self) {
        if self.retracted {
            self.e_only(self.m.extruder.retract);
            self.retracted = false;
        }
    }

    /// Extrude along points. `mid(i)` = true position half way along segment i.
    fn extrude(&mut self, kind: Kind, pts: &[Pt], w: f64, speed: f64, mid: Option<&dyn Fn(usize) -> V3>) -> Result<(), String> {
        self.pass += 1;
        self.out.push(Cmd::Group { kind, pass: self.pass, w, h: pts[pts.len() - 1].h });
        self.unretract();
        let mo = &self.m.motion;
        for i in 1..pts.len() {
            let (a, b) = (pts[i - 1], pts[i]);
            let j = self.joint(&b, self.hint(b.phi))?;
            // Length along the middle of the bead, following the arc.
            let inset = |p: &Pt| if p.elev < 45.0 { p.r - p.h / 2.0 } else { p.r };
            let arc = (inset(&a) + inset(&b)) / 2.0 * (b.phi - a.phi).to_radians();
            let len = (arc * arc + (b.r - a.r).powi(2) + (b.z - a.z).powi(2)).sqrt();
            let area = w * (a.h + b.h) / 2.0;
            let v = speed.min(self.s.max_flow / area.max(1e-6));
            let dt = (len / v).max((j.c - self.cur.c).abs() / (mo.c_velocity * 0.98))
                .max((j.b - self.cur.b).abs() / (mo.b_velocity * 0.9)).max((j.z - self.cur.z).abs() / (mo.max_z_velocity * 0.9));
            if dt <= 1e-9 {
                continue;
            }
            let e = if self.dry { 0.0 } else { area * len / self.m.filament_area() * self.s.flow };
            let half = Pt { r: (a.r + b.r) / 2.0, phi: (a.phi + b.phi) / 2.0, z: (a.z + b.z) / 2.0, ..b };
            let lead = if b.elev < 89.0 { self.s.lead_angle } else { 0.0 };
            let (sa, ca) = (b.phi + lead).to_radians().sin_cos();
            let (se, ce) = b.elev.to_radians().sin_cos();
            let planned = Planned { tip: b.xyz(), mid: mid.map_or(half.xyz(), |m| m(i - 1)), dir: [ce * ca, ce * sa, se] };
            self.out.push(Cmd::Move { j, e, seconds: dt, kind, planned: Some(planned) });
            self.cur = j;
        }
        Ok(())
    }

    /// Bring the tip to a point without extruding, touching nothing on the way (short distances).
    fn step_to(&mut self, p: &Pt, hop: bool) -> Result<(), String> {
        let j = self.joint(p, self.hint(p.phi))?;
        if hop {
            self.retract();
            let up = |j: Joint| Joint { x: j.x + 1.5 * self.radial_sign(), ..j };
            let (a, b) = (up(self.cur), up(j));
            self.go(a, Kind::Travel, 1.0)?;
            self.go(b, Kind::Travel, 1.0)?;
            self.go(j, Kind::Travel, 2.0)?;
        } else {
            self.go(j, Kind::Step, 2.0)?;
        }
        Ok(())
    }
    /// Machine X direction that points away from the part while winding.
    fn radial_sign(&self) -> f64 {
        -self.m.b_side
    }
}

pub fn mandrel_for(curve: &Curve, s: &Settings, m: &MachineProfile) -> Mandrel {
    let l0 = curve.spec.free_length;
    let n_in = curve.bounds.0;
    // Inner wire surface: centre line moved inward along the surface normal.
    let mut profile: Vec<P2> = Vec::new();
    for i in 0..=200 {
        let z = l0 * i as f64 / 200.0;
        let k = curve.slope(z);
        let g = 1.0 / (1.0 + k * k).sqrt();
        let q = [z - k * g * n_in, curve.radius_at_height(z) + g * n_in + s.mandrel_offset];
        if profile.last().map_or(true, |p| q[0] > p[0] + 1e-9) {
            profile.push(q);
        }
    }
    let r_at = |z: f64| Mandrel { profile: profile.clone(), base: 0.0, height: 0.0, removal: String::new(), slides_off: true }.radius(z);
    let r: Vec<f64> = (0..=100).map(|i| r_at(l0 * i as f64 / 100.0)).collect();
    let up = r.windows(2).all(|w| w[1] <= w[0] + 1e-6);
    let down = r.windows(2).all(|w| w[1] >= w[0] - 1e-6);
    // Lowest carriage position while winding decides how high the spring must sit.
    let elev = (90.0 - s.wind_tilt).to_radians();
    let swing = m.arm_z * (1.0 - elev.sin());
    let low = m.z[0] + 0.5 + swing - m.table.top_z;
    let base = ((low + PRIME_BAND + curve.bounds.1 * 0.0).max(10.0) * 2.0).ceil() / 2.0;
    let removal = if up && down {
        "Straight mandrel: twist and slide the spring off, or crush the thin wall and pull it out."
    } else if up {
        "Tapered mandrel: the spring lifts off the narrow top."
    } else if down {
        "The mandrel widens upward: break it off the deck and push it out through the wide end."
    } else {
        "The spring is locked on the mandrel. The thin wall must be broken out from the inside."
    };
    Mandrel { profile, base, height: base + l0 + s.top_margin, removal: removal.into(), slides_off: up || down }
}

/// Room under the spring for the priming turns on the mandrel.
const PRIME_BAND: f64 = 5.0;

pub fn plan(curve: &Curve, m: &MachineProfile, s: &Settings, nozzle_temp: f64, scope: Scope) -> Result<Plan, String> {
    m.validate()?;
    s.validate(m)?;
    let beads = bead_plan(&curve.spec.section, s)?;
    let man = mandrel_for(curve, s, m);
    let mut issues = Vec::new();
    let spec = &curve.spec;
    let dry = scope == Scope::DryRun;
    let z_offset = if dry { 5.0 } else { 0.0 };

    let min_r = man.profile.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
    let wall = s.mandrel_walls as f64 * s.mandrel_wall_width;
    if min_r < wall + 1.0 {
        return Err(format!("The mandrel would be only {:.1} mm across: too thin for {} walls. Use a bigger inside diameter.", 2.0 * min_r, s.mandrel_walls));
    }
    if man.height > m.z[1] {
        return Err(format!("The mandrel would be {:.0} mm tall; the printer reaches {:.0} mm.", man.height, m.z[1]));
    }
    let slender = man.height / (2.0 * min_r);
    if slender > 8.0 {
        issues.push(Issue::new(Severity::Warning, "slender-mandrel", format!(
            "The mandrel is {slender:.0} times taller than wide and may bend under the nozzle. Shorter or wider springs wind better.")));
    }
    let max_slope = (0..100).map(|i| curve.slope(spec.free_length * i as f64 / 99.0)).fold(f64::MIN, f64::max);
    if max_slope > 1.0 && s.mandrel_mode == MandrelMode::Print {
        issues.push(Issue::new(Severity::Critical, "mandrel-overhang", "The mandrel would widen upward by more than 45 deg and cannot be printed. Put the wide end of the spring down."));
    }
    if s.release == Release::None {
        issues.push(Issue::new(Severity::Critical, "fused", "The spring would be wound straight onto a mandrel of the same material and weld to it. Choose a filament swap or tape."));
    }
    if spec.section.rotation_deg != 0.0 && spec.section.is_round() {
        issues.push(Issue::new(Severity::Info, "rotation", "Rotating a round wire changes nothing."));
    }
    let extra = beads.printed_area / beads.ideal_area - 1.0;
    if extra.abs() > 0.03 {
        issues.push(Issue::new(Severity::Info, "printed-section", format!(
            "The printed wire has {:+.0} % cross-section compared with the design: the inner side is flattened so that beads never hang free. Forces use the printed shape.", extra * 100.0)));
    }
    if nozzle_temp > m.extruder.max_temp {
        issues.push(Issue::new(Severity::Critical, "temperature", format!(
            "The material needs {nozzle_temp:.0} C; this printer stops at {:.0} C.", m.extruder.max_temp)));
    }

    let start = Joint { x: m.home[0], y: m.home[1], z: m.home[2], b: 0.0, c: 0.0 };
    let mut p = Planner { m, s, cur: start, c_shift: 0.0, retracted: false, dry, pass: 0, out: Vec::new() };
    let up = 90.0;
    let r_out = man.radius(-1e3);
    let safe_top = man.height + 10.0;
    let (first_h, h) = (s.mandrel_layer, s.mandrel_layer);
    let w = s.mandrel_wall_width;

    // ---------------------------------------------------------------- mandrel
    if !dry && s.mandrel_mode == MandrelMode::Print {
        let brims = (s.brim_width / w).round() as usize;
        let r_prime = r_out + s.brim_width + 8.0;
        p.note("prime line: an arc on the deck around the brim");
        let q = |r: f64, phi: f64, z: f64, h: f64| on_deck(m, first_h, Pt { r, phi, z, elev: up, h });
        // One command per ring on a perfect deck: Klipper stops between rotary moves that have no X/Y/Z travel.
        let ring = |r: f64, phi: f64, turn: f64, h: f64| -> Vec<Pt> {
            let n = if m.table.deck.is_some() { (turn / 10.0).ceil() as usize } else { 1 };
            (0..=n).map(|i| q(r, phi + turn * i as f64 / n as f64, first_h, h)).collect()
        };
        let j = p.joint(&q(r_prime, 0.0, 5.0, h), 0.0)?;
        p.go(Joint { z: m.home[2], ..j }, Kind::Travel, 1.0)?;
        let j = p.joint(&q(r_prime, 0.0, first_h, h), 0.0)?;
        p.go(j, Kind::Travel, 1.0)?;
        let turns = (120.0 / (2.0 * PI * r_prime) * 360.0).min(300.0);
        p.extrude(Kind::Prime, &ring(r_prime, 0.0, turns, first_h * 1.5), w * 1.3, 15.0, None)?;
        let walls: Vec<f64> = (0..s.mandrel_walls).map(|i| -(s.mandrel_walls as f64 - i as f64 - 0.5) * w).collect(); // inner first
        let mut phi = turns;
        p.note("brim and first layer");
        for i in (0..brims + walls.len()).rev() {
            let r = r_out - wall + (i as f64 + 0.5) * w;
            let kind = if i < walls.len() { Kind::Mandrel } else { Kind::Brim };
            p.step_flat(&q(r, phi, first_h, first_h), i == brims + walls.len() - 1)?;
            p.extrude(kind, &ring(r, phi, 360.0, first_h), w, s.mandrel_speed.min(20.0), None)?;
            phi += 360.0;
        }
        p.raw(format!("M106 S{:.0}", s.fan_percent * 2.55));
        p.note("mandrel walls: one spiral per wall and turn");
        let n = ((man.height - first_h) / h).ceil() as usize;
        let seg = 30.0;
        for k in 0..n {
            for (wi, off) in walls.iter().enumerate() {
                let z0 = first_h + k as f64 * h;
                let steps = (360.0 / seg) as usize;
                let pts: Vec<Pt> = (0..=steps).map(|i| {
                    let f = i as f64 / steps as f64;
                    let z = z0 + f * h;
                    // The first turn ramps up from nothing.
                    let bead = if k == 0 { h * f } else { h };
                    q(man.radius(z - man.base) + off, phi + 360.0 * f, z, bead)
                }).collect();
                let _ = wi;
                p.step_flat(&pts[0], false)?;
                p.extrude(Kind::Mandrel, &pts, w, s.mandrel_speed, None)?;
                phi += 360.0;
            }
        }
        p.retract();
    }

    // ---------------------------------------------------------------- change-over
    let away = Joint { x: m.x[1] - 5.0, z: safe_top.min(m.z[1]), b: 0.0, ..p.cur };
    if scope != Scope::MandrelOnly {
        let lift = Joint { z: away.z.max(p.cur.z), ..p.cur };
        p.go(lift, Kind::Travel, 1.0)?;
        p.go(Joint { z: lift.z, ..away }, Kind::Travel, 1.0)?;
        if !dry {
            p.raw("M400");
            p.raw(format!("SET_IDLE_TIMEOUT TIMEOUT={:.0}", s.pause_minutes * 60.0));
            p.note(match (s.mandrel_mode, s.release) {
                (MandrelMode::Existing, _) => "PAUSE: mount your mandrel centred on the table, then RESUME_COLOR_CHANGE",
                (_, Release::Tape) => "PAUSE: wrap one even layer of tape around the mandrel, then RESUME_COLOR_CHANGE",
                _ => "PAUSE: unload the mandrel filament, LOAD_FILAMENT with the spring material, then RESUME_COLOR_CHANGE",
            });
            p.note("Do not home, do not switch the motors off, do not turn the table by hand: the mandrel is in the way of G28.");
            p.raw("COLOR_CHANGE");
            p.raw(format!("SET_IDLE_TIMEOUT TIMEOUT={:.0}", m.idle_timeout));
            p.raw(format!("M109 S{nozzle_temp:.0}"));
            p.raw(format!("M106 S{:.0}", s.fan_percent * 2.55));
            p.retracted = false;
        }
        // ------------------------------------------------------------ winding
        wind(&mut p, curve, &man, &beads, scope, &mut issues)?;
    } else {
        let lift = Joint { z: away.z.max(p.cur.z), ..p.cur };
        p.go(lift, Kind::Travel, 1.0)?;
        p.go(Joint { z: lift.z, ..away }, Kind::Travel, 1.0)?;
    }
    let max_off = off_normal(curve, s).0;
    if max_off > s.max_off_normal {
        issues.push(Issue::new(Severity::Critical, "off-normal", format!(
            "The nozzle would lean {max_off:.0} deg away from square to the surface (limit {:.0}). The coil envelope widens upward too steeply: put the wide end down.", s.max_off_normal)));
    }
    Ok(Plan { cmds: p.out, beads, mandrel: man, issues, scope, z_offset, max_off_normal: max_off })
}

/// Largest angle between nozzle and surface normal, and the elevation rule.
fn off_normal(curve: &Curve, s: &Settings) -> (f64, ()) {
    let l = curve.spec.free_length;
    let worst = (0..=100).map(|i| {
        let nu = -curve.slope(l * i as f64 / 100.0).atan().to_degrees();
        (elevation(nu, s) - nu).abs().hypot(s.lead_angle)
    }).fold(0.0, f64::max);
    (worst, ())
}

/// Nozzle elevation for a surface normal elevation: square to the surface, but never flatter than
/// the tilt limit allows.
fn elevation(normal: f64, s: &Settings) -> f64 {
    normal.max(90.0 - s.wind_tilt)
}

/// Height above the first layer at which the deck's unevenness has faded out, mm.
const DECK_FADE: f64 = 4.0;

/// Printing upright on the turning deck: follow its measured height at first, flat again `DECK_FADE` higher.
fn on_deck(m: &MachineProfile, first: f64, p: Pt) -> Pt {
    let Some(d) = &m.table.deck else { return p };
    let xyz = p.xyz();
    let fade = (1.0 - (p.z - first) / DECK_FADE).clamp(0.0, 1.0);
    Pt { z: p.z + fade * d.height([xyz[0], xyz[1]], [p.r, 0.0]), ..p }
}

impl<'a> Planner<'a> {
    /// Sideways move on the flat phase, nozzle upright.
    fn step_flat(&mut self, p: &Pt, hop: bool) -> Result<(), String> {
        let j = self.joint(p, self.hint(p.phi))?;
        if hop {
            self.retract();
            let (a, b) = (Joint { z: self.cur.z + 2.0, ..self.cur }, Joint { z: j.z + 2.0, ..j });
            self.go(a, Kind::Travel, 1.0)?;
            self.go(b, Kind::Travel, 1.0)?;
            self.go(j, Kind::Travel, 1.0)?;
            return Ok(());
        }
        self.go(j, Kind::Step, 2.0)
    }
}

fn wind(p: &mut Planner, curve: &Curve, man: &Mandrel, beads: &BeadPlan, scope: Scope, issues: &mut Vec<Issue>) -> Result<(), String> {
    let (s, spec, turns) = (p.s, &curve.spec, curve.turns());
    let total = beads.layers.len();
    let width = curve.bounds.3 - curve.bounds.2;
    let ground = (spec.bottom.style.ground(), spec.top.style.ground());

    // Position of a bead at turn t: tip on top of the bead.
    let at = |t: f64, start: u32, n: f64, a: f64, h: f64| -> Pt {
        let f = curve.frame(t, start);
        let q = add(f.p, add(scale(f.n, n), scale(f.a, a)));
        let phi0 = curve.phi_deg(t, start);
        let d = q[1].atan2(q[0]).to_degrees() - phi0;
        Pt { r: q[0].hypot(q[1]), phi: phi0 + d - 360.0 * (d / 360.0).round(), z: q[2] + man.base,
             elev: elevation(f.n[2].asin().to_degrees(), s), h }
    };

    // Priming turns on the mandrel, just under the spring.
    let r0 = man.radius(-1e3);
    let h0 = beads.layers[0].n1 - beads.layers[0].n0;
    let hand = curve.hand();
    let phi_s = curve.phi_deg(0.0, 0);
    let elev0 = 90.0 - s.wind_tilt;
    let prime: Vec<Pt> = (0..=60).map(|i| {
        let f = i as f64 / 60.0;
        Pt { r: r0 + h0, phi: phi_s - hand * 540.0 * (1.0 - f), z: man.base - PRIME_BAND + 0.6 + f * 1.5 * s.bead_width * 1.15, elev: elev0, h: h0 }
    }).collect();
    p.anchor(prime[0].phi);
    let j = p.joint(&prime[0], p.hint(prime[0].phi))?;
    let out = p.radial_sign();
    let clear = Joint { x: (j.x + 30.0 * out).clamp(p.m.x[0], p.m.x[1]), ..j };
    if !p.dry {
        let s = if out > 0.0 { ("", "-") } else { ("-", "") };
        p.note(&format!("first beads scrape or look too thin: SET_GCODE_OFFSET X_ADJUST={}0.05 MOVE=1 backs the nozzle off the mandrel", s.0));
        p.note(&format!("first beads round and loose: SET_GCODE_OFFSET X_ADJUST={}0.05 MOVE=1 brings it closer", s.1));
    }
    p.note("tilt the head beside the mandrel, then come in from the side");
    let here = p.cur;
    p.go(Joint { x: clear.x, y: j.y, ..here }, Kind::Travel, 1.0)?;
    let here = p.cur;
    p.go(Joint { b: j.b, ..here }, Kind::Travel, 1.0)?;
    p.go(clear, Kind::Travel, 1.0)?;
    p.go(Joint { x: j.x + 2.0 * out, ..j }, Kind::Travel, 1.0)?;
    p.go(j, Kind::Travel, 3.0)?;
    p.extrude(Kind::Prime, &prime, s.bead_width * 1.2, s.wind_speed, None)?;

    let seg = s.segment_deg / 360.0;
    let mut forward = true;
    let mut shortest = (f64::MAX, 0usize);
    // Beads of the layer below, per start: (low edge, high edge, first turn, last turn).
    let mut below: Vec<Vec<[f64; 4]>> = vec![Vec::new(); spec.starts as usize];
    for (li, l) in beads.layers.iter().enumerate() {
        if scope == Scope::DryRun && li != 0 && li != total - 1 {
            continue;
        }
        let h = l.n1 - l.n0;
        for start in 0..spec.starts {
            let mut laid = Vec::new();
            for k in 0..l.beads {
                // Snake across the layer so the next bead is always the neighbour.
                let k = if (li + start as usize) % 2 == 0 { k } else { l.beads - 1 - k };
                let a = l.a0 + (k as f64 + 0.5) * l.bead_width;
                // Ground ends: a bead starts where it rises clear of the end plane.
                let z_mid = |t: f64| {
                    let f = curve.frame(t, start);
                    f.p[2] + f.n[2] * (l.n0 + h / 2.0) + f.a[2] * a
                };
                let edge = l.bead_width / 2.0 - 1e-3;
                let inside = |t: f64| (!ground.0 || z_mid(t) - edge >= 0.0) && (!ground.1 || z_mid(t) + edge <= spec.free_length);
                let n = (turns / 0.01).ceil() as usize;
                let ok: Vec<f64> = (0..=n).map(|i| turns * i as f64 / n as f64).filter(|t| {
                    // It must also rest on the layer below, which starts later under the outer beads.
                    let (lo, hi) = (a - l.bead_width / 2.0, a + l.bead_width / 2.0);
                    let carried: f64 = below[start as usize].iter().filter(|b| b[2] <= *t && *t <= b[3])
                        .map(|b| (hi.min(b[1]) - lo.max(b[0])).max(0.0)).sum();
                    inside(*t) && (li == 0 || scope == Scope::DryRun || carried >= 0.4 * l.bead_width)
                }).collect();
                let (Some(&t0), Some(&t1)) = (ok.first(), ok.last()) else { continue };
                laid.push([a - l.bead_width / 2.0, a + l.bead_width / 2.0, t0, t1]);
                let m = ((t1 - t0) / seg).ceil().max(1.0) as usize;
                let tt = |i: usize| {
                    let f = i as f64 / m as f64;
                    if forward { t0 + (t1 - t0) * f } else { t1 - (t1 - t0) * f }
                };
                let pts: Vec<Pt> = (0..=m).map(|i| at(tt(i), start, l.n1, a, h)).collect();
                let len = pts.windows(2).map(|w| dist(w[0].xyz(), w[1].xyz())).sum::<f64>();
                if len < shortest.0 {
                    shortest = (len, li);
                }
                let tip = p.tip();
                let far = dist(tip, pts[0].xyz()) > 1.6 * s.bead_width;
                p.step_to(&pts[0], far || p.retracted)?;
                p.extrude(Kind::Wind, &pts, l.bead_width, s.wind_speed, Some(&|i| at((tt(i) + tt(i + 1)) / 2.0, start, l.n1, a, h).xyz()))?;
                forward = !forward;
            }
            below[start as usize] = laid;
        }
    }
    p.retract();
    p.note("back away, then stand the head up");
    let j = p.cur;
    p.go(Joint { x: j.x + 2.0 * out, ..j }, Kind::Travel, 2.0)?;
    let j = p.cur;
    p.go(Joint { x: (j.x + 30.0 * out).clamp(p.m.x[0], p.m.x[1]), ..j }, Kind::Travel, 1.0)?;
    let j = p.cur;
    p.go(Joint { z: (man.height + 10.0).clamp(j.z, p.m.z[1]), ..j }, Kind::Travel, 1.0)?;
    let j = p.cur;
    p.go(Joint { b: 0.0, ..j }, Kind::Travel, 1.0)?;
    let layer_s = shortest.0 / s.wind_speed;
    if layer_s < 8.0 {
        issues.push(Issue::new(Severity::Warning, "cooling", format!(
            "The shortest bead takes only {layer_s:.0} s before the next one lands beside it; it may still be soft. Slow down the winding.")));
    }
    let _ = width;
    Ok(())
}

impl<'a> Planner<'a> {
    fn tip(&self) -> V3 {
        crate::kinematics::forward(self.m, &self.cur).0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spring::*;

    #[test]
    fn round_wire_is_flattened_on_the_mandrel_side() {
        let s = Settings::default();
        let b = bead_plan(&Section::circle(4.0), &s).unwrap();
        assert_eq!(b.layers.len(), 16);
        assert!(b.printed_area > b.ideal_area && b.printed_area < 1.15 * b.ideal_area, "{}", b.printed_area / b.ideal_area);
        for w in b.layers.windows(2) {
            let grow = (w[1].a1 - w[1].a0 - w[0].a1 + w[0].a0) / 2.0;
            assert!(grow <= 0.25 * 50f64.to_radians().tan() + 1e-6);
        }
    }

    #[test]
    fn square_wire_is_exact() {
        let b = bead_plan(&Section::rect(3.9, 4.0, 0.0), &Settings::default()).unwrap();
        assert!((b.printed_area - b.ideal_area).abs() < 1e-9);
        assert_eq!((b.layers.len(), b.passes), (16, 96));
        let exact = Section::rect(3.9, 4.0, 0.0).torsion();
        assert!((b.torsion.j / exact.j - 1.0).abs() < 0.02);
    }

    #[test]
    fn notched_wire_is_refused() {
        let sec = Section { shape: crate::section::Shape::Polygon { points: vec![[-0.5, -0.5], [0.5, -0.5], [0.0, 0.0], [0.5, 0.5], [-0.5, 0.5]] },
                            width: 4.0, thickness: 4.0, rotation_deg: 0.0 };
        assert!(bead_plan(&sec, &Settings::default()).unwrap_err().contains("notch"));
    }

    #[test]
    fn mandrel_fits_inside_the_spring_and_above_the_z_limit() {
        let m = MachineProfile::frankenprinter();
        let c = SpringSpec::default().build().unwrap();
        let man = mandrel_for(&c, &Settings::default(), &m);
        assert!((man.radius(30.0) - 11.0).abs() < 1e-9);
        assert!(man.base >= 40.0 && man.base < 50.0, "{}", man.base);
    }

    #[test]
    fn hopeless_jobs_are_refused() {
        let m = MachineProfile::frankenprinter();
        let s = Settings::default();
        let mut sp = SpringSpec { outer_diameter: 11.0, ..Default::default() };
        assert!(plan(&sp.build().unwrap(), &m, &s, 220.0, Scope::Full).err().unwrap().contains("too thin"));
        sp = SpringSpec { free_length: 200.0, total_coils: 20.0, ..Default::default() };
        assert!(plan(&sp.build().unwrap(), &m, &s, 220.0, Scope::Full).err().unwrap().contains("tall"));
        sp = SpringSpec { family: Family::Conical, outer_diameter: 24.0, top_diameter: 60.0, free_length: 45.0, ..Default::default() };
        let p = plan(&sp.build().unwrap(), &m, &s, 220.0, Scope::Full).unwrap();
        assert!(p.issues.iter().any(|i| i.code == "off-normal"));
        assert!(plan(&SpringSpec::default().build().unwrap(), &m, &Settings { bead_width: 3.0, ..s }, 220.0, Scope::Full).is_err());
    }
}
