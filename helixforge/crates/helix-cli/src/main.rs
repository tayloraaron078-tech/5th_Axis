//! helixforge-cli new <file.hforge>
//! helixforge-cli check <file.hforge>
//! helixforge-cli generate <file.hforge> <output folder> [kinds,comma,separated]
//! helixforge-cli compare-config <printer.cfg>
//! helixforge-cli direct-test <out.gcode>   one coil printed without a mandrel
//! helixforge-cli direct-spring <out.gcode> [height mm]   flat end turn and free coil, without a mandrel
//! helixforge-cli serve [port]      UI development only, this computer only
use helix_core::{api, direct, job, machine, package, project::Project, toolpath::Scope};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let r = match a.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["new", f] => if Path::new(f).exists() { Err(format!("{f} already exists.")) } else { write(f, &Project::default().to_json()) },
        ["check", f] => load(f).and_then(|p| check(&p)),
        ["generate", f, dir] => load(f).and_then(|p| generate(&p, dir, &package::KINDS.map(String::from))),
        ["generate", f, dir, k] => load(f).and_then(|p| generate(&p, dir, &k.split(',').map(String::from).collect::<Vec<_>>())),
        ["compare-config", f] => read(f).map(|t| {
            let d = machine::compare_config(&machine::MachineProfile::frankenprinter(), &t);
            if d.is_empty() { println!("The machine profile matches this configuration."); }
            for (k, v, c) in d {
                println!("{k}: profile {v}, config {}", c.map_or("missing".into(), |c| c.to_string()));
            }
        }),
        ["direct-test", f] => direct(f, direct::coil_test(&machine::MachineProfile::frankenprinter(), &direct::CoilTest::default())),
        ["direct-spring", f] => direct_spring(f, direct::Spring::default()),
        ["direct-spring", f, h] => h.parse().map_err(|_| "Bad height".to_string()).and_then(|height| direct_spring(f, direct::Spring { height, ..Default::default() })),
        ["serve"] => serve(8137),
        ["serve", p] => p.parse().map_err(|_| "Bad port".to_string()).and_then(serve),
        _ => Err("Usage: helixforge-cli new|check|generate|compare-config|direct-test|direct-spring|serve ...  (see README.md)".into()),
    };
    if let Err(e) = r {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

fn read(f: &str) -> Result<String, String> {
    std::fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))
}
fn write(f: &str, t: &str) -> Result<(), String> {
    std::fs::write(f, t).map_err(|e| format!("{f}: {e}"))
}
fn load(f: &str) -> Result<Project, String> {
    Project::from_json(&read(f)?)
}

fn check(p: &Project) -> Result<(), String> {
    let c = p.spec.build()?;
    for scope in [Scope::Full, Scope::MandrelOnly, Scope::DryRun] {
        let t = std::time::Instant::now();
        let j = job::run(p, &c, scope)?;
        println!("== {scope:?}: {} ({:.1} s)", if j.exportable() { "OK" } else { "BLOCKED" }, t.elapsed().as_secs_f64());
        println!("{:#?}\n{:#?}\n{:#?}", j.stats, j.path, j.collision);
        for i in &j.issues {
            println!("{:?} {}: {}{}", i.severity, i.code, i.message, i.line.map_or(String::new(), |l| format!(" (line {l})")));
        }
    }
    for v in p.mechanics(&c).values {
        println!("{:32} {:>12} {:6} {:?}", v.label, v.value.map_or("unknown".into(), |x| format!("{x:.3}")), v.unit, v.basis);
    }
    Ok(())
}

fn direct_spring(f: &str, t: direct::Spring) -> Result<(), String> {
    direct(f, direct::spring(&machine::MachineProfile::frankenprinter(), &t))
}

fn direct(f: &str, j: Result<direct::DirectJob, String>) -> Result<(), String> {
    let j = j?;
    println!("{:#?}\n{:#?}", j.report, j.path);
    for i in &j.issues {
        println!("{:?} {}: {}{}", i.severity, i.code, i.message, i.line.map_or(String::new(), |l| format!(" (line {l})")));
    }
    if helix_core::has_critical(&j.issues) {
        return Err("Not written: see the critical points above.".into());
    }
    write(f, &j.text)
}

fn generate(p: &Project, dir: &str, kinds: &[String]) -> Result<(), String> {
    let w = package::generate(p, Path::new(dir), kinds, None)?;
    println!("{}", w.folder.display());
    for f in w.files { println!("  {f}"); }
    for (f, why) in w.skipped { println!("  not written: {f} ({why})"); }
    println!("machine-ready: {}", w.machine_ready);
    Ok(())
}

/// Minimal HTTP bridge for the Vite dev server. Bound to 127.0.0.1; only accepts JSON posts from
/// the local dev page, so other web pages cannot use it to write files.
fn serve(port: u16) -> Result<(), String> {
    let l = TcpListener::bind(("127.0.0.1", port)).map_err(|e| e.to_string())?;
    println!("HelixForge dev API on http://127.0.0.1:{port}");
    for s in l.incoming().flatten() {
        std::thread::spawn(move || { let _ = handle(s); });
    }
    Ok(())
}

fn handle(mut s: TcpStream) -> std::io::Result<()> {
    let mut r = BufReader::new(s.try_clone()?);
    let mut first = String::new();
    r.read_line(&mut first)?;
    let (mut len, mut json, mut origin_ok) = (0usize, false, true);
    loop {
        let mut h = String::new();
        if r.read_line(&mut h)? == 0 || h.trim().is_empty() { break; }
        let Some((k, v)) = h.trim().split_once(':') else { continue };
        let v = v.trim();
        match k.to_ascii_lowercase().as_str() {
            "content-length" => len = v.parse().unwrap_or(0),
            "content-type" => json = v.starts_with("application/json"),
            "origin" => origin_ok = v.starts_with("http://localhost:") || v.starts_with("http://127.0.0.1:"),
            _ => {}
        }
    }
    let path = first.split_whitespace().nth(1).unwrap_or("");
    let cmd = path.strip_prefix("/api/").unwrap_or("");
    let (code, body) = if !first.starts_with("POST ") || !json || !origin_ok || cmd.is_empty() || len > 64 << 20 {
        ("403 Forbidden", serde_json::json!({ "error": "refused" }))
    } else {
        let mut b = vec![0; len];
        r.read_exact(&mut b)?;
        let a = serde_json::from_slice(&b).unwrap_or(serde_json::Value::Null);
        match std::panic::catch_unwind(|| api::call(cmd, &a)) {
            Ok(Ok(v)) => ("200 OK", serde_json::json!({ "ok": v })),
            Ok(Err(e)) => ("200 OK", serde_json::json!({ "error": e })),
            Err(_) => ("200 OK", serde_json::json!({ "error": "Internal error. Please report the design that caused it." })),
        }
    };
    let b = body.to_string();
    write!(s, "HTTP/1.1 {code}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", b.len())?;
    s.write_all(b.as_bytes())
}
