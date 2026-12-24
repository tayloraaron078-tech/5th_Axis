//! Parametric coil springs wound around the Z axis.
//!
//! The wire centre line is parameterised by the turn number `t` (0..total_coils):
//! height z(t) comes from integrating the lead (mm per turn), radius from a diameter
//! profile over height. z = 0 is the bottom face of the free spring.
use crate::section::Section;
use crate::vec3::*;
use crate::{Issue, Severity};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Family {
    Cylindrical,
    Conical,
    Barrel,
    Hourglass,
    Beehive,
    CustomProfile,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum PitchProfile {
    Constant,
    /// Lower `split` share of the body has `ratio` times the pitch of the rest.
    DualRate { ratio: f64, split: f64 },
    /// Pitch grows evenly from bottom to top; `ratio` = top / bottom.
    Progressive { ratio: f64 },
    /// `[position 0..1, relative pitch]`
    Custom { points: Vec<[f64; 2]> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EndStyle {
    Open,
    OpenGround,
    Closed,
    ClosedGround,
}

impl EndStyle {
    pub fn ground(self) -> bool {
        matches!(self, EndStyle::OpenGround | EndStyle::ClosedGround)
    }
    pub fn closed(self) -> bool {
        matches!(self, EndStyle::Closed | EndStyle::ClosedGround)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct End {
    pub style: EndStyle,
    /// Turns wound at the closed pitch. Ignored for open ends.
    pub closed_turns: f64,
    /// Turns over which the pitch blends into the body.
    pub transition_turns: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpringSpec {
    pub family: Family,
    /// Outside diameter at the bottom (everywhere, for a cylindrical spring).
    pub outer_diameter: f64,
    /// Outside diameter at the top: conical and beehive.
    pub top_diameter: f64,
    /// Outside diameter half way up: barrel and hourglass.
    pub mid_diameter: f64,
    /// Beehive: share of the height that is cylindrical before the taper.
    pub beehive_straight: f64,
    /// Custom profile: `[height 0..1, outside diameter]`.
    #[serde(default)]
    pub diameter_points: Vec<[f64; 2]>,
    pub section: Section,
    pub free_length: f64,
    pub total_coils: f64,
    pub left_handed: bool,
    pub starts: u32,
    pub start_angle_deg: f64,
    pub pitch: PitchProfile,
    pub bottom: End,
    pub top: End,
    /// Free gap left between closed end coils, so printed coils do not weld together.
    pub closed_gap: f64,
}

impl Default for SpringSpec {
    fn default() -> Self {
        let end = End { style: EndStyle::ClosedGround, closed_turns: 1.0, transition_turns: 0.5 };
        SpringSpec {
            family: Family::Cylindrical,
            outer_diameter: 30.0,
            top_diameter: 22.0,
            mid_diameter: 36.0,
            beehive_straight: 0.6,
            diameter_points: vec![[0.0, 30.0], [0.5, 34.0], [1.0, 26.0]],
            section: Section::circle(4.0),
            free_length: 60.0,
            total_coils: 8.0,
            left_handed: false,
            starts: 1,
            start_angle_deg: 0.0,
            pitch: PitchProfile::Constant,
            bottom: end,
            top: end,
            closed_gap: 0.4,
        }
    }
}

/// Wire frame: position, tangent, outward normal `n`, axial-ish direction `a` (a.z > 0).
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub p: V3,
    pub t: V3,
    pub n: V3,
    pub a: V3,
}

/// Share of the wire height left at the tip of a ground end.
const GROUND_TIP: f64 = 0.25;
const GRID: usize = 360;

#[derive(Clone, Debug)]
pub struct Curve {
    pub spec: SpringSpec,
    /// Extent of the section along n and a.
    pub bounds: (f64, f64, f64, f64),
    /// Nominal body lead, mm per turn, before the pitch profile.
    pub body_lead: f64,
    pub closed_lead: f64,
    z: Vec<f64>,
    lead: Vec<f64>,
}

fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn lerp_points(p: &[[f64; 2]], x: f64) -> f64 {
    if p.is_empty() {
        return 1.0;
    }
    if x <= p[0][0] {
        return p[0][1];
    }
    for w in p.windows(2) {
        if x <= w[1][0] {
            return w[0][1] + (w[1][1] - w[0][1]) * smooth((x - w[0][0]) / (w[1][0] - w[0][0]).max(1e-9));
        }
    }
    p[p.len() - 1][1]
}

impl SpringSpec {
    pub fn radial_thickness(&self) -> f64 {
        let b = self.section.bounds();
        b.1 - b.0
    }
    pub fn axial_width(&self) -> f64 {
        let b = self.section.bounds();
        b.3 - b.2
    }

    /// Outside diameter at relative height h (0..1).
    pub fn od_at(&self, h: f64) -> f64 {
        let h = h.clamp(0.0, 1.0);
        let (d0, d1, dm) = (self.outer_diameter, self.top_diameter, self.mid_diameter);
        match self.family {
            Family::Cylindrical => d0,
            Family::Conical => d0 + (d1 - d0) * h,
            Family::Barrel | Family::Hourglass => d0 + (dm - d0) * (PI * h).sin(),
            Family::Beehive => {
                let s = self.beehive_straight.clamp(0.0, 0.95);
                let x = ((h - s) / (1.0 - s)).max(0.0);
                d0 + (d1 - d0) * x * x
            }
            Family::CustomProfile => lerp_points(&self.diameter_points, h),
        }
    }

    fn weight(&self, v: f64) -> f64 {
        match &self.pitch {
            PitchProfile::Constant => 1.0,
            PitchProfile::DualRate { ratio, split } => {
                let s = smooth((v - split) / 0.12 + 0.5);
                ratio + (1.0 - ratio) * s
            }
            PitchProfile::Progressive { ratio } => 1.0 + (ratio - 1.0) * v,
            PitchProfile::Custom { points } => lerp_points(points, v),
        }
    }

    fn closed_turns(&self, e: &End) -> f64 {
        if e.style.closed() { e.closed_turns.max(0.0) } else { 0.0 }
    }

    /// Turns at one end that carry no load: the closed coils, or half a turn lost to grinding
    /// an open end (the usual handbook convention).
    pub fn inactive_turns(e: &End) -> f64 {
        match e.style {
            EndStyle::Open => 0.0,
            EndStyle::OpenGround => 0.5,
            _ => e.closed_turns,
        }
    }

    pub fn active_coils(&self) -> f64 {
        self.total_coils - Self::inactive_turns(&self.bottom) - Self::inactive_turns(&self.top)
    }

    pub fn build(&self) -> Result<Curve, String> {
        self.section.validate()?;
        let nums = [self.outer_diameter, self.top_diameter, self.mid_diameter, self.free_length, self.total_coils,
                    self.closed_gap, self.start_angle_deg, self.bottom.closed_turns, self.bottom.transition_turns,
                    self.top.closed_turns, self.top.transition_turns];
        if nums.iter().any(|v| !v.is_finite()) {
            return Err("One of the dimensions is not a number.".into());
        }
        if !(1..=6).contains(&self.starts) {
            return Err("The number of starts must be between 1 and 6.".into());
        }
        if self.total_coils < 1.0 || self.total_coils > 200.0 {
            return Err("Total coils must be between 1 and 200.".into());
        }
        if self.free_length <= 0.0 {
            return Err("Free length must be greater than zero.".into());
        }
        if self.closed_gap < 0.0 {
            return Err("The closed coil gap cannot be negative.".into());
        }
        let bounds = self.section.bounds();
        let (thick, width) = (bounds.1 - bounds.0, bounds.3 - bounds.2);
        for i in 0..=40 {
            let od = self.od_at(i as f64 / 40.0);
            if !(od > 2.0 * thick) {
                return Err(format!(
                    "The outside diameter ({od:.2} mm) leaves no room inside for a {thick:.2} mm thick wire. \
                     Increase the diameter or make the wire thinner."));
            }
        }
        match &self.pitch {
            PitchProfile::DualRate { ratio, split } if !(*ratio > 0.0 && *split > 0.0 && *split < 1.0) =>
                return Err("Dual rate needs a positive pitch ratio and a split between 0 and 1.".into()),
            PitchProfile::Progressive { ratio } if !(*ratio > 0.0) =>
                return Err("Progressive pitch needs a positive ratio.".into()),
            PitchProfile::Custom { points } if points.len() < 2 || points.iter().any(|p| !(p[1] > 0.0))
                || points.windows(2).any(|w| w[1][0] <= w[0][0]) =>
                return Err("Custom pitch needs at least 2 points in rising order with positive values.".into()),
            _ => {}
        }
        if self.family == Family::CustomProfile
            && (self.diameter_points.len() < 2 || self.diameter_points.windows(2).any(|w| w[1][0] <= w[0][0])) {
            return Err("A custom diameter profile needs at least 2 points in rising order.".into());
        }

        let n = self.total_coils;
        let (cb, ct) = (self.closed_turns(&self.bottom), self.closed_turns(&self.top));
        let blend = |e: &End| if e.style.closed() { e.transition_turns.max(0.0) } else { 0.0 };
        let (tb, tt) = (blend(&self.bottom), blend(&self.top));
        if cb + ct + tb + tt >= n {
            return Err(format!(
                "The end coils use {:.2} turns but the spring only has {n:.2}. Add coils or shorten the ends.",
                cb + ct + tb + tt));
        }
        let r_mean = (self.od_at(0.5) - thick) / 2.0;
        let s = self.starts as f64;
        // Lead at which neighbouring coils sit `closed_gap` apart, measured square to the wire.
        let mut closed_lead = s * (width + self.closed_gap);
        for _ in 0..8 {
            closed_lead = s * (width + self.closed_gap) * (1.0 + (closed_lead / (2.0 * PI * r_mean)).powi(2)).sqrt();
        }
        let share = |t: f64| {
            let lo = if self.bottom.style.closed() { smooth((t - cb) / tb.max(1e-9)) } else { 1.0 };
            let hi = if self.top.style.closed() { smooth((n - ct - t) / tt.max(1e-9)) } else { 1.0 };
            lo.min(hi)
        };
        let m = (n * GRID as f64).ceil() as usize;
        let dt = n / m as f64;
        let body = |t: f64| ((t - cb) / (n - cb - ct)).clamp(0.0, 1.0);
        let (mut fixed, mut var) = (0.0, 0.0);
        for i in 0..m {
            let t = (i as f64 + 0.5) * dt;
            let k = share(t);
            fixed += closed_lead * (1.0 - k) * dt;
            var += k * self.weight(body(t)) * dt;
        }
        let ext = |style: EndStyle, lead: f64, lower: bool| {
            if style.ground() {
                -width * (0.5 - GROUND_TIP)
            } else {
                let reach = if lower { -bounds.2 } else { bounds.3 };
                reach / (1.0 + (lead / (2.0 * PI * r_mean)).powi(2)).sqrt()
            }
        };
        let mut body_lead = self.free_length / n;
        for _ in 0..12 {
            let end_lead = |e: &End| if e.style.closed() { closed_lead } else { body_lead };
            let rise = self.free_length - ext(self.bottom.style, end_lead(&self.bottom), true)
                - ext(self.top.style, end_lead(&self.top), false);
            body_lead = (rise - fixed) / var;
            if !(body_lead > 0.0) {
                break;
            }
        }
        let (e0, e1) = (ext(self.bottom.style, closed_lead, true), ext(self.top.style, closed_lead, false));
        if !(body_lead > 0.0) {
            return Err(format!(
                "Free length {:.2} mm is too short for {n:.2} coils of {width:.2} mm wire. It needs more than {:.1} mm.",
                self.free_length, fixed + e0 + e1));
        }
        let e0 = if self.bottom.style.closed() { e0 } else { ext(self.bottom.style, body_lead * self.weight(0.0), true) };
        let lead_at = |t: f64| {
            let k = share(t);
            closed_lead * (1.0 - k) + body_lead * self.weight(body(t)) * k
        };
        let mut z = Vec::with_capacity(m + 1);
        let mut lead = Vec::with_capacity(m + 1);
        z.push(e0);
        lead.push(lead_at(0.0));
        for i in 0..m {
            z.push(z[i] + lead_at((i as f64 + 0.5) * dt) * dt);
            lead.push(lead_at((i + 1) as f64 * dt));
        }
        Ok(Curve { spec: self.clone(), bounds, body_lead, closed_lead, z, lead })
    }

    /// Free length that gives the wanted body coil spacing (centre to centre).
    pub fn length_for_pitch(&self, pitch: f64) -> Result<f64, String> {
        let mut s = self.clone();
        let (mut lo, mut hi) = (0.1, self.total_coils * (pitch.max(self.axial_width()) * self.starts as f64) * 3.0 + 50.0);
        for _ in 0..60 {
            s.free_length = (lo + hi) / 2.0;
            match s.build() {
                Ok(c) if c.body_lead / self.starts as f64 >= pitch => hi = s.free_length,
                _ => lo = s.free_length,
            }
        }
        s.free_length = hi;
        s.build().map(|_| hi)
    }

    /// Number of coils that gives the wanted body coil spacing at the present free length.
    pub fn coils_for_pitch(&self, pitch: f64) -> Result<f64, String> {
        let mut s = self.clone();
        let ends = self.total_coils - self.active_coils() + self.bottom.transition_turns + self.top.transition_turns;
        let (mut lo, mut hi) = ((ends + 0.05).max(1.0), 200.0);
        for _ in 0..60 {
            s.total_coils = (lo + hi) / 2.0;
            match s.build() {
                Ok(c) if c.body_lead / self.starts as f64 > pitch => lo = s.total_coils,
                _ => hi = s.total_coils,
            }
        }
        s.total_coils = lo;
        s.build().map(|_| lo)
    }
}

impl Curve {
    pub fn turns(&self) -> f64 {
        self.spec.total_coils
    }
    fn sample(&self, v: &[f64], t: f64) -> f64 {
        let x = (t / self.turns()).clamp(0.0, 1.0) * (v.len() - 1) as f64;
        let i = (x as usize).min(v.len() - 2);
        v[i] + (v[i + 1] - v[i]) * (x - i as f64)
    }
    pub fn z(&self, t: f64) -> f64 {
        self.sample(&self.z, t)
    }
    /// mm of height per turn.
    pub fn lead(&self, t: f64) -> f64 {
        self.sample(&self.lead, t)
    }
    /// Past the end planes the profile goes on in a straight line, so the wire never kinks there.
    pub fn radius_at_height(&self, z: f64) -> f64 {
        let l = self.spec.free_length;
        let zc = z.clamp(0.0, l);
        self.spec.od_at(zc / l) / 2.0 - self.bounds.1 + self.slope(zc) * (z - zc)
    }
    pub fn r(&self, t: f64) -> f64 {
        self.radius_at_height(self.z(t))
    }
    /// dr/dz of the coil envelope. Corners of a custom profile are blended over 4 % of the height.
    pub fn slope(&self, z: f64) -> f64 {
        let l = self.spec.free_length;
        let h = l * if self.spec.family == Family::CustomProfile { 0.02 } else { 1e-4 };
        let z = z.clamp(h, l - h);
        (self.spec.od_at((z + h) / l) - self.spec.od_at((z - h) / l)) / (4.0 * h)
    }
    pub fn hand(&self) -> f64 {
        if self.spec.left_handed { -1.0 } else { 1.0 }
    }
    /// Unwrapped azimuth, degrees.
    pub fn phi_deg(&self, t: f64, start: u32) -> f64 {
        self.spec.start_angle_deg + 360.0 * (self.hand() * t + start as f64 / self.spec.starts as f64)
    }

    pub fn frame(&self, t: f64, start: u32) -> Frame {
        self.frame_at(t, start, self.z(t), self.lead(t))
    }

    /// Frame with a different height and lead (loaded springs). The cross-section follows the
    /// coil envelope: `n` is square to it, so a flat wire lies flat on a cone.
    fn frame_at(&self, t: f64, start: u32, z: f64, lead: f64) -> Frame {
        let z0 = self.z(t);
        let r = self.radius_at_height(z0);
        let k = self.slope(z0);
        let (s, c) = self.phi_deg(t, start).to_radians().sin_cos();
        let (er, et) = ([c, s, 0.0], [-s, c, 0.0]);
        let g = 1.0 / (1.0 + k * k).sqrt();
        let n = add(scale(er, g), [0.0, 0.0, -k * g]);
        let dr = k * self.lead(t);
        let tan = add(add(scale(et, self.hand() * 2.0 * PI * r), scale(er, dr)), [0.0, 0.0, lead]);
        let tan = unit(sub(tan, scale(n, dot(tan, n))));
        let mut a = cross(n, tan);
        if a[2] < 0.0 {
            a = scale(a, -1.0);
        }
        Frame { p: [r * c, r * s, z], t: tan, n, a }
    }

    /// Frames along one wire, `per_turn` per turn, optionally with loaded heights
    /// (`squeeze` = lost height up to turn t).
    pub fn frames(&self, start: u32, per_turn: usize, squeeze: Option<&dyn Fn(f64) -> f64>) -> Vec<Frame> {
        let m = (self.turns() * per_turn as f64).ceil() as usize;
        (0..=m)
            .map(|i| {
                let t = self.turns() * i as f64 / m as f64;
                match squeeze {
                    None => self.frame(t, start),
                    Some(q) => {
                        let h = 0.02;
                        let (a, b) = ((t - h).max(0.0), (t + h).min(self.turns()));
                        let lead = ((self.z(b) - q(b)) - (self.z(a) - q(a))) / (b - a);
                        self.frame_at(t, start, self.z(t) - q(t), lead)
                    }
                }
            })
            .collect()
    }

    pub fn wire_length(&self) -> f64 {
        let m = (self.turns() * 180.0).ceil() as usize;
        let p: Vec<V3> = (0..=m).map(|i| self.frame(self.turns() * i as f64 / m as f64, 0).p).collect();
        p.windows(2).map(|w| dist(w[0], w[1])).sum::<f64>() * self.spec.starts as f64
    }

    /// Axial distance at which this coil touches the next one.
    pub fn contact_spacing(&self, t: f64) -> f64 {
        let width = self.bounds.3 - self.bounds.2;
        let thick = self.bounds.1 - self.bounds.0;
        let step = 1.0 / self.spec.starts as f64;
        let up = (t + step).min(self.turns());
        let dr = (self.r(up) - self.r((up - step).max(0.0))).abs();
        if dr >= thick {
            return 0.0; // telescopes
        }
        match self.spec.section.shape {
            crate::section::Shape::Circle | crate::section::Shape::Ellipse =>
                width * (1.0 - (dr / thick).powi(2)).sqrt(),
            _ => width,
        }
    }

    /// Smallest clear gap between neighbouring coils, square to the wire, and its turn.
    pub fn min_gap(&self) -> Option<(f64, f64)> {
        let step = 1.0 / self.spec.starts as f64;
        let m = ((self.turns() - step) * 60.0) as i64;
        (0..=m.max(-1))
            .map(|i| {
                let t = i as f64 / 60.0;
                let dz = self.z(t + step) - self.z(t);
                let r = self.r(t);
                let cos = 1.0 / (1.0 + (self.lead(t) / (2.0 * PI * r)).powi(2)).sqrt();
                (dz * cos - self.contact_spacing(t), t)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    pub fn check(&self) -> Vec<Issue> {
        let mut out = Vec::new();
        let s = &self.spec;
        if let Some((gap, t)) = self.min_gap() {
            if gap < -1e-3 {
                out.push(Issue::new(Severity::Critical, "coil-overlap", format!(
                    "Coils overlap by {:.2} mm near turn {:.1}. Increase the free length, use fewer coils or a thinner wire.",
                    -gap, t)));
            } else if gap < 0.3 {
                out.push(Issue::new(Severity::Warning, "coil-gap", format!(
                    "Coils are only {gap:.2} mm apart near turn {t:.1}; printed beads will probably weld together. \
                     Leave at least 0.3 mm.")));
            }
        }
        let c = 2.0 * self.radius_at_height(s.free_length / 2.0) / (self.bounds.1 - self.bounds.0);
        if c < 4.0 {
            out.push(Issue::new(Severity::Warning, "spring-index", format!(
                "Spring index {c:.1} is below 4: a tightly curled, highly stressed wire.")));
        } else if c > 14.0 {
            out.push(Issue::new(Severity::Warning, "spring-index", format!(
                "Spring index {c:.1} is above 14: the spring will be floppy and tangle easily.")));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_length_and_diameter_are_exact() {
        for style in [EndStyle::Open, EndStyle::OpenGround, EndStyle::Closed, EndStyle::ClosedGround] {
            let mut s = SpringSpec::default();
            s.bottom.style = style;
            s.top.style = style;
            let m = crate::mesh::spring_mesh(&s.build().unwrap(), 72, 12);
            let (lo, hi) = m.bounds();
            assert!((hi[2] - lo[2] - 60.0).abs() < 0.05, "{style:?} length {}", hi[2] - lo[2]);
            assert!(lo[2].abs() < 0.05, "{style:?} bottom {}", lo[2]);
            assert!((hi[0] - 15.0).abs() < 0.05, "{style:?} radius {}", hi[0]);
        }
    }

    #[test]
    fn closed_coils_keep_the_gap() {
        let c = SpringSpec::default().build().unwrap();
        let (gap, _) = c.min_gap().unwrap();
        assert!((gap - 0.4).abs() < 0.02, "{gap}");
    }

    #[test]
    fn pitch_solvers_round_trip() {
        let s = SpringSpec::default();
        let p = s.build().unwrap().body_lead;
        assert!((s.length_for_pitch(p).unwrap() - 60.0).abs() < 1e-3);
        assert!((s.coils_for_pitch(p).unwrap() - 8.0).abs() < 1e-3);
    }

    #[test]
    fn profiles_reach_their_diameters() {
        let mut s = SpringSpec { family: Family::Barrel, ..Default::default() };
        assert!((s.od_at(0.5) - 36.0).abs() < 1e-9);
        s.family = Family::Conical;
        assert!((s.od_at(1.0) - 22.0).abs() < 1e-9);
        assert!((s.build().unwrap().slope(30.0) + 4.0 / 60.0).abs() < 1e-6);
    }

    #[test]
    fn handedness() {
        let mut s = SpringSpec::default();
        let phi = |s: &SpringSpec| s.build().unwrap().phi_deg(1.0, 0);
        assert!(phi(&s) > 0.0);
        s.left_handed = true;
        assert!(phi(&s) < 0.0);
    }

    #[test]
    fn invalid_designs_are_explained() {
        let bad = |f: fn(&mut SpringSpec)| {
            let mut s = SpringSpec::default();
            f(&mut s);
            s.build().map(|_| ()).unwrap_err()
        };
        assert!(bad(|s| s.free_length = 8.0).contains("too short"));
        assert!(bad(|s| s.outer_diameter = 6.0).contains("no room"));
        assert!(bad(|s| s.total_coils = 2.5).contains("end coils"));
        assert!(bad(|s| s.free_length = f64::NAN).contains("not a number"));
        assert!(bad(|s| s.starts = 0).contains("starts"));
    }
}
