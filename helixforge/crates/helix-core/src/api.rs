//! One entry point for every front end: `call("design", {...})`.
use crate::calibration::TestSpring;
use crate::job::{self, Job};
use crate::materials::library;
use crate::mechanics::Elements;
use crate::mesh::{spring_mesh_loaded, Mesh};
use crate::project::Project;
use crate::toolpath::Scope;
use crate::{export, machine, package, sim};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

static LAST: Mutex<Option<(String, Arc<Job>)>> = Mutex::new(None);

fn arg<T: DeserializeOwned>(a: &Value, k: &str) -> Result<T, String> {
    serde_json::from_value(a[k].clone()).map_err(|e| format!("Bad or missing \"{k}\": {e}"))
}

fn mesh_json(m: &Mesh) -> Value {
    json!({ "positions": export::f32_base64(m.v.iter().flatten().copied()),
            "indices": export::base64(&m.t.iter().flatten().flat_map(|i| i.to_le_bytes()).collect::<Vec<_>>()) })
}

fn cached(p: &Project, scope: Scope) -> Result<Arc<Job>, String> {
    let key = format!("{scope:?}{}", serde_json::to_string(p).map_err(|e| e.to_string())?);
    if let Some((k, j)) = LAST.lock().unwrap().as_ref() {
        if *k == key {
            return Ok(j.clone());
        }
    }
    let j = Arc::new(job::run(p, &p.spec.build()?, scope)?);
    *LAST.lock().unwrap() = Some((key, j.clone()));
    Ok(j)
}

pub fn call(cmd: &str, a: &Value) -> Result<Value, String> {
    let to = |v: &dyn erased::Ser| v.json();
    match cmd {
        "defaults" => Ok(json!({ "project": Project::default(), "materials": library(), "version": crate::APP_VERSION, "export_kinds": package::KINDS })),

        "design" => {
            let p: Project = arg(a, "project")?;
            let c = p.spec.build()?;
            let q = a["quality"].as_u64().unwrap_or(48).clamp(12, 144) as usize;
            let printed = crate::toolpath::bead_plan(&p.spec.section, &p.settings).ok();
            let mech = p.mechanics(&c);
            let mesh = crate::mesh::spring_mesh(&c, q, (q / 8).clamp(3, 12));
            let line: Vec<f64> = (0..p.spec.starts).flat_map(|s| c.frames(s, 36, None)).flat_map(|f| f.p).collect();
            let mut issues = c.check();
            issues.extend(mech.issues.iter().cloned());
            Ok(json!({ "mesh": mesh_json(&mesh), "centerline": export::f32_base64(line), "starts": p.spec.starts,
                       "mechanics": mech, "issues": issues, "watertight": mesh.check().watertight,
                       "section": p.spec.section.polygon(16), "printed_section": printed.map(|b| b.outline),
                       "min_gap": c.min_gap().map(|g| g.0) }))
        }

        // Shape at a share of the full travel, from the same element model as the force curve.
        "deform" => {
            let p: Project = arg(a, "project")?;
            let f: f64 = arg::<f64>(a, "fraction")?.clamp(0.0, 1.0);
            let c = p.spec.build()?;
            let el = Elements::new(&c);
            let d = el.travel() * f * (1.0 - 1e-9);
            let sq = el.squeeze(el.load_for(d));
            Ok(json!({ "mesh": mesh_json(&spring_mesh_loaded(&c, 36, 5, Some(&sq))), "displacement": d, "length": p.spec.free_length - d }))
        }

        "solve_length" => {
            let p: Project = arg(a, "project")?;
            let pitch: f64 = arg(a, "pitch")?;
            match a["solve"].as_str() {
                Some("coils") => p.spec.coils_for_pitch(pitch).map(|v| json!(v)),
                _ => p.spec.length_for_pitch(pitch).map(|v| json!(v)),
            }
        }

        "solve" => to(&crate::solve::solve(&arg(a, "project")?, &arg(a, "needs")?)?),

        "manufacture" => {
            let p: Project = arg(a, "project")?;
            let scope: Scope = arg(a, "scope").unwrap_or(Scope::Full);
            let c = p.spec.build()?;
            let r = cached(&p, scope);
            let stop = match &r {
                Err(e) => Some(e.clone()),
                Ok(j) => j.issues.iter().find(|i| i.severity == crate::Severity::Critical).map(|i| i.message.clone()),
            };
            let st = crate::strategy::evaluate(&c, &p.settings, &p.machine, stop);
            let j = match r {
                Err(e) => return Ok(json!({ "error": e, "strategies": st })),
                Ok(j) => j,
            };
            let b = j.beads();
            Ok(json!({ "strategies": st, "stats": j.stats, "path": j.path, "collision": j.collision, "issues": j.issues, "exportable": j.exportable(),
                       "machine_ready": j.exportable() && p.machine.verified(),
                       "beads": b, "mandrel": j.mandrel(), "mechanics": p.mechanics(&c) }))
        }

        // Columns for the simulator, one value per move.
        "simulation" => {
            let p: Project = arg(a, "project")?;
            let j = cached(&p, arg(a, "scope").unwrap_or(Scope::Full))?;
            let mv = &j.moves;
            let col = |f: &dyn Fn(&sim::SimMove) -> f64| export::f32_base64(mv.iter().map(f));
            let area = p.machine.filament_area();
            let first = mv.first().map(|m| m.from);
            Ok(json!({ "count": mv.len(), "start": first,
                "t0": col(&|m| m.t0), "t1": col(&|m| m.t1), "x": col(&|m| m.to.x), "y": col(&|m| m.to.y), "z": col(&|m| m.to.z),
                "b": col(&|m| m.to.b), "c": col(&|m| m.to.c), "e": col(&|m| m.e), "f": col(&|m| m.f),
                "kind": col(&|m| m.kind as usize as f64), "pass": col(&|m| m.pass as f64), "line": col(&|m| m.line as f64),
                "w": col(&|m| m.w), "h": col(&|m| m.h), "table_speed": col(&|m| m.v_c), "flow": col(&|m| m.v_e * area),
                "speed": col(&|m| if m.e > 0.0 && m.w * m.h > 0.0 { m.e * area / (m.w * m.h * p.settings.flow) / (m.t1 - m.t0).max(1e-9) } else { 0.0 }),
                "clearance": export::f32_base64(j.clearance.iter().map(|v| *v as f64)), "z_offset": j.plan.z_offset }))
        }

        "gcode" => {
            let p: Project = arg(a, "project")?;
            let j = cached(&p, arg(a, "scope").unwrap_or(Scope::Full))?;
            Ok(json!(j.post.text))
        }

        "generate" => {
            let p: Project = arg(a, "project")?;
            let folder: String = arg(a, "folder")?;
            let kinds: Vec<String> = arg(a, "kinds")?;
            let png = match a["png"].as_str() { Some(s) => Some(export::from_base64(s)?), None => None };
            to(&package::generate(&p, std::path::Path::new(&folder), &kinds, png)?)
        }

        "open_project" => to(&Project::from_json(&arg::<String>(a, "text")?)?),
        "save_project" => Ok(json!(arg::<Project>(a, "project")?.to_json())),

        "fit_test" => to(&crate::calibration::fit(&arg::<TestSpring>(a, "test")?)?),
        // Snapshot of the present design as a test spring, with the wire as it is printed.
        "new_test" => {
            let p: Project = arg(a, "project")?;
            let b = crate::toolpath::bead_plan(&p.spec.section, &p.settings)?;
            Ok(json!({ "date": job::today(), "material_id": p.material.id, "spec": p.spec, "printed_j": b.torsion.j, "tau_per_torque": b.torsion.tau_per_torque }))
        }

        "compare_config" => {
            let p: Project = arg(a, "project")?;
            Ok(json!(machine::compare_config(&p.machine, &arg::<String>(a, "text")?)))
        }
        _ => Err(format!("Unknown command \"{cmd}\".")),
    }
}

mod erased {
    pub trait Ser {
        fn json(&self) -> Result<serde_json::Value, String>;
    }
    impl<T: serde::Serialize> Ser for T {
        fn json(&self) -> Result<serde_json::Value, String> {
            serde_json::to_value(self).map_err(|e| e.to_string())
        }
    }
}
