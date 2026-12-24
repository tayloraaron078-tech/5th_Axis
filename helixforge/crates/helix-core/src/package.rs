//! "Generate": write the chosen files into <folder>/<project>/.
use crate::job::{self, Job};
use crate::project::{file_stem, Project};
use crate::toolpath::{Kind, Scope};
use crate::{export, mesh, report, step};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

pub const KINDS: [&str; 11] = ["project", "step", "stl", "3mf", "obj", "gcode", "pdf", "png", "validation", "performance_csv", "toolpath_csv"];

#[derive(Debug, Serialize)]
pub struct Written {
    pub folder: PathBuf,
    pub files: Vec<String>,
    /// Files that were asked for but not written, with the reason.
    pub skipped: Vec<(String, String)>,
    pub machine_ready: bool,
}

pub fn generate(p: &Project, root: &Path, kinds: &[String], png: Option<Vec<u8>>) -> Result<Written, String> {
    let c = p.spec.build()?;
    let stem = file_stem(&p.name);
    let dir = root.join(&stem);
    fs::create_dir_all(&dir).map_err(|e| format!("Cannot create {}: {e}", dir.display()))?;
    let mut w = Written { folder: dir.clone(), files: Vec::new(), skipped: Vec::new(), machine_ready: false };
    let want = |k: &str| kinds.iter().any(|x| x == k);
    let put = |w: &mut Written, name: String, data: &[u8]| -> Result<(), String> {
        // Write next to the target first, so a failed write never leaves half a file.
        let (tmp, dst) = (dir.join(format!("{name}.part")), dir.join(&name));
        fs::write(&tmp, data).and_then(|_| fs::rename(&tmp, &dst)).map_err(|e| format!("Cannot write {}: {e}", dst.display()))?;
        w.files.push(name);
        Ok(())
    };
    let job = job::run(p, &c, Scope::Full);
    let good: Option<&Job> = job.as_ref().ok();
    let mech = p.mechanics(&c);
    let geometry_bad = crate::has_critical(&c.check());

    if want("project") { put(&mut w, format!("{stem}.hforge"), p.to_json().as_bytes())?; }
    if want("step") { put(&mut w, format!("{stem}.step"), step::write(&c, &p.name).as_bytes())?; }
    let mut mesh_check = None;
    if ["stl", "3mf", "obj", "validation"].iter().any(|k| want(k)) {
        let m = mesh::spring_solid(&c, 144, 16)?;
        let k = m.check();
        if !k.watertight {
            return Err(format!("The mesh is not watertight ({} open edges).", k.open_edges));
        }
        mesh_check = Some(k);
        if want("stl") { put(&mut w, format!("{stem}.stl"), &export::stl(&m))?; }
        if want("3mf") { put(&mut w, format!("{stem}.3mf"), &export::threemf(&m, &p.name))?; }
        if want("obj") { put(&mut w, format!("{stem}.obj"), export::obj(&m, &p.name).as_bytes())?; }
    }
    if want("gcode") {
        match &job {
            Ok(j) if j.exportable() => {
                let dry = job::run(p, &c, Scope::DryRun)?;
                let man = job::run(p, &c, Scope::MandrelOnly)?;
                w.machine_ready = p.machine.verified();
                let mark = if w.machine_ready { "" } else { "_DRAFT" };
                put(&mut w, format!("{stem}_1_axis_check.gcode"), job::axis_check(p).as_bytes())?;
                for (n, x) in [("2_dry_run", &dry), ("3_mandrel_only", &man)] {
                    if x.exportable() { put(&mut w, format!("{stem}_{n}{mark}.gcode"), x.post.text.as_bytes())?; }
                    else { w.skipped.push((format!("{stem}_{n}.gcode"), first_critical(x))); }
                }
                put(&mut w, format!("{stem}{mark}.gcode"), j.post.text.as_bytes())?;
            }
            Ok(j) => w.skipped.push((format!("{stem}.gcode"), first_critical(j))),
            Err(e) => w.skipped.push((format!("{stem}.gcode"), e.clone())),
        }
    }
    if want("pdf") { put(&mut w, format!("{stem}_Specification.pdf"), &report::pdf(p, &c, &mech, good.filter(|j| j.exportable())))?; }
    if want("png") {
        match &png {
            Some(d) if d.starts_with(b"\x89PNG") => put(&mut w, format!("{stem}_Preview.png"), d)?,
            _ => w.skipped.push((format!("{stem}_Preview.png"), "needs the 3D view of the app".into())),
        }
    }
    if want("performance_csv") {
        if mech.curve.is_empty() {
            w.skipped.push((format!("{stem}_Performance.csv"), "this material has no stiffness data".into()));
        } else {
            let mut s = format!("# basis: {:?}\ndisplacement_mm,force_N,rate_N_per_mm,shear_stress_MPa,closed_turns\n", mech.curve_basis);
            for q in &mech.curve {
                s += &format!("{:.4},{:.4},{:.4},{:.4},{:.3}\n", q.displacement, q.force, q.rate, q.stress, q.closed_turns);
            }
            put(&mut w, format!("{stem}_Performance.csv"), s.as_bytes())?;
        }
    }
    if want("toolpath_csv") {
        if let Some(j) = good {
            let mut s = String::from("line,kind,pass,time_s,X,Y,Z,B,C,E_mm,tip_x,tip_y,tip_z,clearance_mm\n");
            for (v, cl) in j.moves.iter().zip(&j.clearance) {
                let t = crate::sim::tip_of(&p.machine, &v.to).0;
                s += &format!("{},{},{},{:.4},{:.4},{:.4},{:.5},{:.4},{:.4},{:.5},{:.4},{:.4},{:.4},{:.2}\n", v.line, v.kind.tag(), v.pass, v.t1,
                    v.to.x, v.to.y, v.to.z, v.to.b, v.to.c, v.e, t[0], t[1], t[2], cl);
            }
            put(&mut w, format!("{stem}_Toolpath.csv"), s.as_bytes())?;
        }
    }
    if want("validation") {
        let open: Vec<_> = p.machine.checks.iter().filter(|c| !c.done).map(|c| &c.title).collect();
        let v = serde_json::json!({
            "app_version": crate::APP_VERSION, "date": job::today(), "project": p.name,
            "machine_ready": w.machine_ready, "open_commissioning_checks": open,
            "mesh": mesh_check, "geometry_ok": !geometry_bad,
            "step_note": if p.spec.bottom.style.ground() || p.spec.top.style.ground() { "STEP holds the wire before the ends are ground flat." } else { "" },
            "mechanics": mech.values, "mechanics_issues": mech.issues,
            "manufacture": match &job {
                Ok(j) => serde_json::json!({ "exportable": j.exportable(), "stats": j.stats, "path_check": j.path, "collision": j.collision, "issues": j.issues,
                    "wound_moves": j.moves.iter().filter(|m| m.kind == Kind::Wind).count() }),
                Err(e) => serde_json::json!({ "exportable": false, "error": e }),
            },
            "strategies": job::strategies(p, &c, &job),
        });
        put(&mut w, format!("{stem}_Validation.json"), (serde_json::to_string_pretty(&v).unwrap() + "\n").as_bytes())?;
    }
    Ok(w)
}

fn first_critical(j: &Job) -> String {
    j.issues.iter().find(|i| i.severity == crate::Severity::Critical).map_or(String::new(), |i| i.message.clone())
}
