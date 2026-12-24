//! Design -> toolpath -> G-code -> independent check, in one call.
use crate::collision::{self, CollisionReport};
use crate::gcode::{self, Header, Post};
use crate::project::Project;
use crate::sim::{self, PathCheck, SimMove};
use crate::spring::Curve;
use crate::strategy::{self, Strategy};
use crate::toolpath::{plan, BeadPlan, Kind, Mandrel, Plan, Scope};
use crate::{has_critical, Issue, Severity};
use serde::Serialize;

#[derive(Clone, Debug, Default, Serialize)]
pub struct Stats {
    /// Motion only, from the Klipper planner model. Heating, homing and the pause are extra.
    pub seconds: f64,
    pub mandrel_seconds: f64,
    pub wind_seconds: f64,
    pub spring_filament_mm: f64,
    pub mandrel_filament_mm: f64,
    pub spring_grams: Option<f64>,
    pub table_turns: f64,
    pub peak_table_speed: f64,
    pub peak_table_accel: f64,
    pub peak_flow: f64,
    pub mean_wind_speed: f64,
    pub passes: usize,
    pub gcode_lines: usize,
    pub commands_per_second: f64,
}

pub struct Job {
    pub scope: Scope,
    pub plan: Plan,
    pub post: Post,
    pub moves: Vec<SimMove>,
    pub clearance: Vec<f32>,
    pub path: PathCheck,
    pub collision: CollisionReport,
    pub stats: Stats,
    pub issues: Vec<Issue>,
}

impl Job {
    /// No critical problem: files may be written.
    pub fn exportable(&self) -> bool {
        !has_critical(&self.issues)
    }
    pub fn beads(&self) -> &BeadPlan {
        &self.plan.beads
    }
    pub fn mandrel(&self) -> &Mandrel {
        &self.plan.mandrel
    }
}

/// UTC date from the system clock, `YYYY-MM-DD`.
pub fn today() -> String {
    let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86400) as i64;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, mo) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{:04}-{mo:02}-{d:02}", yoe + era * 400 + (mo <= 2) as i64)
}

fn header(p: &Project, stats: Option<&Stats>) -> Header {
    let s = &p.spec;
    let mut l = vec![
        ("project", p.name.clone()),
        ("spring", format!("{:?}, {} hand", s.family, if s.left_handed { "left" } else { "right" })),
        ("dimensions", format!("OD {:.2} mm, wire {:.2} x {:.2} mm, free length {:.2} mm, {:.2} coils", s.outer_diameter, s.axial_width(), s.radial_thickness(), s.free_length, s.total_coils)),
        ("material", p.material.name.clone()),
        ("machine profile", p.machine.name.clone()),
        ("strategy", "mandrel winding, beads along the wire".into()),
        ("generated", today()),
    ];
    if let Some(t) = stats {
        l.push(("estimated motion time", format!("{:.0} min (without heating and the pause)", t.seconds / 60.0)));
        l.push(("estimated filament", format!("spring {:.2} m{}, mandrel {:.2} m", t.spring_filament_mm / 1000.0,
            t.spring_grams.map_or(String::new(), |g| format!(" = {g:.1} g")), t.mandrel_filament_mm / 1000.0)));
    }
    Header { lines: l.into_iter().map(|(a, b)| (a.to_string(), b)).collect() }
}

pub fn axis_check(p: &Project) -> String {
    gcode::axis_check(&p.machine, &header(p, None))
}

pub fn run(p: &Project, c: &Curve, scope: Scope) -> Result<Job, String> {
    let m = &p.machine;
    let temp = p.nozzle_temp();
    if !(temp > 0.0) && scope != Scope::DryRun {
        return Err(format!("{} has no nozzle temperature. Set one in the winding settings.", p.material.name));
    }
    let pl = plan(c, m, &p.settings, temp, scope)?;
    let start_temp = if p.settings.mandrel_mode == crate::toolpath::MandrelMode::Print { p.settings.mandrel_temp } else { temp };
    let build = |stats: Option<&Stats>| gcode::post(&pl, m, &header(p, stats), start_temp);
    let mut issues = c.check();
    issues.extend(pl.issues.iter().cloned());

    // First pass measures, second pass writes the header with the measured numbers.
    let first = build(None);
    let (mut mv, _) = sim::parse(&first.text, m);
    sim::time_moves(&mut mv, m);
    let stats = statistics(p, &mv, &pl, &first);
    let post = build(Some(&stats));
    let (mut moves, found) = sim::parse(&post.text, m);
    issues.extend(found);
    issues.extend(sim::time_moves(&mut moves, m));
    let path = sim::compare(&pl.cmds, pl.z_offset, &post.map, &moves, m, &mut issues);
    let mut clearance = Vec::new();
    let collision = collision::check(&moves, m, p.settings.clearance, pl.z_offset, &mut clearance, &mut issues);

    if stats.peak_table_speed > m.motion.c_velocity * 1.001 || stats.peak_table_accel > m.motion.c_accel * 1.001 {
        issues.push(Issue::new(Severity::Critical, "table-limits", format!("The table would reach {:.0} deg/s and {:.0} deg/s2.", stats.peak_table_speed, stats.peak_table_accel)));
    }
    if stats.peak_flow > p.settings.max_flow * 1.05 {
        issues.push(Issue::new(Severity::Critical, "flow", format!("Flow reaches {:.1} mm3/s, more than the limit of {:.1}.", stats.peak_flow, p.settings.max_flow)));
    }
    if !m.table.continuous && stats.table_turns > 1.0 {
        issues.push(Issue::new(Severity::Critical, "table-wind", "The job needs a table that can turn without end, but the profile says it cannot."));
    }
    if scope != Scope::DryRun && !stats_pressure(&moves) {
        issues.push(Issue::new(Severity::Info, "pressure-advance", "Klipper switches pressure advance off while only the table and Z move. Beads are continuous, so only their ends are affected."));
    }
    if stats.mean_wind_speed > 0.0 && stats.mean_wind_speed < 0.7 * p.settings.wind_speed {
        issues.push(Issue::new(Severity::Info, "slow-table", format!(
            "The table speed limit holds the nozzle at about {:.0} mm/s instead of {:.0}.", stats.mean_wind_speed, p.settings.wind_speed)));
    }
    issues.sort_by(|a, b| b.severity.cmp(&a.severity));
    Ok(Job { scope, plan: pl, post, moves, clearance, path, collision, stats, issues })
}

/// True if pressure advance acts on most wound beads (needs X or Y travel).
fn stats_pressure(mv: &[SimMove]) -> bool {
    let w: Vec<_> = mv.iter().filter(|s| s.kind == Kind::Wind).collect();
    w.iter().filter(|s| s.from.x != s.to.x || s.from.y != s.to.y).count() * 2 > w.len()
}

fn statistics(p: &Project, mv: &[SimMove], plan: &Plan, post: &Post) -> Stats {
    let m = &p.machine;
    let mut s = Stats { gcode_lines: post.text.lines().count(), passes: plan.beads.passes, ..Default::default() };
    let (mut c0, mut c1) = (0.0f64, 0.0f64);
    let mut wind_len = 0.0;
    for v in mv {
        let dt = v.t1 - v.t0;
        s.seconds = v.t1;
        c0 = c0.min(v.to.c);
        c1 = c1.max(v.to.c);
        s.peak_table_speed = s.peak_table_speed.max(v.v_c);
        s.peak_table_accel = s.peak_table_accel.max(v.a_c);
        match v.kind {
            Kind::Mandrel | Kind::Brim => {
                s.mandrel_seconds += dt;
                s.mandrel_filament_mm += v.e;
            }
            Kind::Wind => {
                s.wind_seconds += dt;
                s.spring_filament_mm += v.e;
                wind_len += v.e * m.filament_area() / (v.w * v.h * p.settings.flow).max(1e-9);
            }
            _ => {}
        }
        if v.kind != Kind::Retract && v.e > 0.0 {
            s.peak_flow = s.peak_flow.max(v.v_e * m.filament_area());
        }
    }
    s.table_turns = (c1 - c0) / 360.0;
    s.mean_wind_speed = if s.wind_seconds > 0.0 { wind_len / s.wind_seconds } else { 0.0 };
    s.spring_grams = p.material.density.as_ref().map(|d| s.spring_filament_mm * m.filament_area() / 1000.0 * d.value);
    // Busiest second of the job.
    let mut a = 0;
    for b in 0..mv.len() {
        while mv[b].t1 - mv[a].t0 > 1.0 && a < b {
            a += 1;
        }
        s.commands_per_second = s.commands_per_second.max((b - a + 1) as f64);
    }
    s
}

pub fn strategies(p: &Project, c: &Curve, job: &Result<Job, String>) -> Vec<Strategy> {
    let stop = match job {
        Err(e) => Some(e.clone()),
        Ok(j) => j.issues.iter().find(|i| i.severity == Severity::Critical).map(|i| i.message.clone()),
    };
    strategy::evaluate(c, &p.settings, &p.machine, stop)
}
