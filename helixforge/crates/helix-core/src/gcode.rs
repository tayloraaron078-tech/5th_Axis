//! Klipper postprocessor for the printer in `profiles/machines/frankenprinter.json`.
use crate::kinematics::Joint;
use crate::machine::MachineProfile;
use crate::toolpath::{Cmd, Plan, Scope};

pub struct Header {
    pub lines: Vec<(String, String)>,
}

pub struct Post {
    pub text: String,
    /// `(1-based line number, index into plan.cmds)` for every motion line.
    pub map: Vec<(usize, usize)>,
}

fn num(v: f64, d: usize) -> String {
    let s = format!("{v:.d$}");
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
    if s == "-0" || s.is_empty() { "0".into() } else { s }
}

struct Out {
    t: String,
    n: usize,
}
impl Out {
    fn line(&mut self, s: &str) {
        for l in s.lines() {
            self.t.push_str(l);
            self.t.push('\n');
            self.n += 1;
        }
    }
}

/// Re-register the rotary axes with speed and acceleration limits. The printer's own macros
/// register them without any; Klipper then ties their acceleration to the tiny Z move.
fn register_axes(o: &mut Out, m: &MachineProfile) {
    let mo = &m.motion;
    for (name, axis, v, a) in [(&m.b_stepper, "B", mo.b_velocity, mo.b_accel), (&m.c_stepper, "C", mo.c_velocity, mo.c_accel)] {
        o.line(&format!("MANUAL_STEPPER STEPPER={name} GCODE_AXIS="));
        o.line(&format!("MANUAL_STEPPER STEPPER={name} GCODE_AXIS={axis} LIMIT_VELOCITY={} LIMIT_ACCEL={} INSTANTANEOUS_CORNER_VELOCITY={}",
            num(v, 2), num(a, 2), num(mo.rotary_corner_velocity, 2)));
    }
}

fn banner(o: &mut Out, m: &MachineProfile, title: &str, h: &Header) {
    o.line("; ==================================================================");
    o.line(&format!("; HelixForge {}  -  {title}", crate::APP_VERSION));
    if !m.verified() {
        let left = m.checks.iter().filter(|c| !c.done).count();
        o.line(&format!("; DRAFT - NOT MACHINE-READY: {left} commissioning checks are still open."));
        o.line("; Stay at the printer with a hand on the emergency stop.");
    }
    for (k, v) in &h.lines {
        o.line(&format!("; {k}: {}", v.replace(['\n', '\r'], " ")));
    }
    o.line("; ==================================================================");
}

pub fn post(plan: &Plan, m: &MachineProfile, h: &Header, start_temp: f64) -> Post {
    let mut o = Out { t: String::new(), n: 0 };
    let dry = plan.scope == Scope::DryRun;
    banner(&mut o, m, match plan.scope {
        Scope::Full => "mandrel + spring",
        Scope::MandrelOnly => "mandrel only",
        Scope::DryRun => "DRY RUN: no heat, no filament, lifted 5 mm",
    }, h);
    begin(&mut o, m);
    if dry {
        o.line(&format!("SET_GCODE_OFFSET Z={} MOVE=0", num(plan.z_offset, 3)));
    } else {
        o.line(&format!("M109 S{start_temp:.0}"));
    }
    let map = motion(&mut o, &plan.cmds, m);
    finish(&mut o, dry);
    o.line("; Remove the mandrel before the next G28.");
    Post { text: o.t, map }
}

/// Direct-wire job: same start, motion and end as every other file.
pub fn post_direct(cmds: &[Cmd], m: &MachineProfile, title: &str, h: &Header, temp: f64) -> Post {
    let mut o = Out { t: String::new(), n: 0 };
    banner(&mut o, m, title, h);
    begin(&mut o, m);
    o.line(&format!("M109 S{temp:.0}"));
    let map = motion(&mut o, cmds, m);
    finish(&mut o, false);
    o.line("; Take the print off the table before the next G28.");
    Post { text: o.t, map }
}

fn begin(o: &mut Out, m: &MachineProfile) {
    o.line("; --- start: table must be EMPTY, nozzle cold and clean ---");
    o.line("M107");
    o.line("G28 ; homes tilt, X, Y, Z and the table");
    o.line("_CHECK_TILT_READY");
    o.line("BED_MESH_CLEAR ; a mesh does not turn with the table");
    register_axes(o, m);
    o.line("G90");
    o.line("M83");
    o.line("G92 E0");
    o.line("SET_GCODE_OFFSET X=0 Y=0 MOVE=0 ; forget a nudge from an earlier job");
}

fn motion(o: &mut Out, cmds: &[Cmd], m: &MachineProfile) -> Vec<(usize, usize)> {
    let mut map = Vec::new();
    let mut last = [num(m.home[0], 4), num(m.home[1], 4), num(m.home[2], 5), "0".to_string(), "0".to_string()];
    let mut last_f = String::new();
    for (ci, c) in cmds.iter().enumerate() {
        match c {
            Cmd::Raw(s) => o.line(s),
            Cmd::Comment(s) => o.line(&format!("; {s}")),
            Cmd::Group { kind, pass, w, h } => o.line(&format!(";TYPE:{} PASS:{pass} W:{} H:{}", kind.tag(), num(*w, 4), num(*h, 4))),
            Cmd::Move { j, e, seconds, kind, .. } => {
                let now = words(j);
                let v = |s: &String| s.parse::<f64>().unwrap();
                let d: Vec<f64> = (0..5).map(|i| v(&now[i]) - v(&last[i])).collect();
                let es = num(*e, 5);
                let e_val = v(&es);
                let xyz = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                // Klipper reads F as X/Y/Z speed; without X/Y/Z travel, as the speed of the largest other axis.
                let travel = if xyz >= 1e-9 { xyz } else { d[3].abs().max(d[4].abs()).max(e_val.abs()) };
                if travel < 1e-9 {
                    continue;
                }
                let mut s = String::from("G1");
                for (i, a) in ["X", "Y", "Z", "B", "C"].iter().enumerate() {
                    if now[i] != last[i] {
                        s += &format!(" {a}{}", now[i]);
                    }
                }
                if es != "0" {
                    s += &format!(" E{es}");
                }
                let f = num((travel / seconds * 60.0).max(1e-4), 4);
                if f != last_f {
                    s += &format!(" F{f}");
                    last_f = f;
                }
                if matches!(kind, crate::toolpath::Kind::Travel) {
                    s += " ; travel";
                }
                o.line(&s);
                map.push((o.n, ci));
                last = now;
            }
        }
    }
    map
}

fn finish(o: &mut Out, dry: bool) {
    o.line("; --- end ---");
    o.line("SET_GCODE_OFFSET X=0 Y=0 MOVE=0");
    if dry {
        o.line("SET_GCODE_OFFSET Z=0 MOVE=0");
    } else {
        o.line("M104 S0");
        o.line("M107");
    }
    o.line("; Motors stay on so the head cannot swing. The idle timeout switches them off later.");
}

fn words(j: &Joint) -> [String; 5] {
    [num(j.x, 4), num(j.y, 4), num(j.z, 5), num(j.b, 4), num(j.c, 4)]
}

/// First file to run: rotary axes only, cold, far from the table.
pub fn axis_check(m: &MachineProfile, h: &Header) -> String {
    let mut o = Out { t: String::new(), n: 0 };
    banner(&mut o, m, "AXIS CHECK: no heat, no filament", h);
    o.line("; Table EMPTY, probe off its dock, nozzle below 150 C. Run G28 first, then mark the deck edge against the frame.\n; Moving the mark by about 1 mm is belt lash. 4 mm or more means the motor skipped steps.");
    o.line("M107\nG28\n_CHECK_TILT_READY\nBED_MESH_CLEAR");
    register_axes(&mut o, m);
    o.line("G90\nM83");
    let x = m.x[1] - 10.0;
    o.line(&format!("G1 Z100 F600\nG1 X{} Y0 F3000", num(x, 3)));
    o.line("; tilt: slow, then at the speed used for travel");
    for (b, f) in [(-30, 600), (0, 600), (-60, 900), (0, 900), (-85, 1200), (0, 2400), (-85, 2400), (0, 2400)] {
        o.line(&format!("G1 B{b} F{f}"));
    }
    o.line("; table: 1 turn slow, 5 turns each way at winding speed. It stops 4 s at C0 each time: look at the mark.");
    let v = m.motion.c_velocity * 0.98;
    for (c, s) in [(360.0, 20.0), (0.0, 45.0), (1800.0, v), (0.0, v), (-1800.0, v), (0.0, v)] {
        o.line(&format!("G1 C{} F{}", num(c, 1), num(s * 60.0, 1)));
        if c == 0.0 { o.line("G4 P4000 ; look at the mark"); } else { o.line("G4 P1500"); }
    }
    o.line("; table and Z together, as in winding: 5 turns while rising 30 mm");
    o.line(&format!("G1 Z130 C-1800 F{}", num(30.0 / (1800.0 / v) * 60.0, 3)));
    o.line(&format!("G1 Z100 C0 F{}", num(30.0 / (1800.0 / v) * 60.0, 3)));
    o.line("; end: look at the mark once more. This stop comes from the same side as G28, so it should match closely.");
    o.t
}

#[cfg(test)]
mod tests {
    use super::num;
    #[test]
    fn numbers_are_short_and_plain() {
        assert_eq!(num(1.50000, 4), "1.5");
        assert_eq!(num(-0.00001, 4), "0");
        assert_eq!(num(100.0, 0), "100");
        assert_eq!(num(0.00425, 5), "0.00425");
    }
}
