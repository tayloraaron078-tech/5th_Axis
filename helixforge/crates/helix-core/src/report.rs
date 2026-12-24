//! One-page PDF specification sheet and the validation record.
use crate::job::Job;
use crate::mechanics::Mechanics;
use crate::project::Project;
use crate::spring::{Curve, EndStyle};
use std::fmt::Write;

fn esc(s: &str) -> String {
    s.chars().map(|c| match c {
        '(' | ')' | '\\' => format!("\\{c}"),
        c if (' '..='~').contains(&c) => c.to_string(),
        _ => "?".into(),
    }).collect()
}

struct Page {
    s: String,
}
impl Page {
    fn text(&mut self, x: f64, y: f64, size: f64, bold: bool, t: &str) {
        let _ = writeln!(self.s, "BT /F{} {size} Tf {x:.1} {y:.1} Td ({}) Tj ET", if bold { 2 } else { 1 }, esc(t));
    }
    fn line(&mut self, p: &[(f64, f64)], w: f64) {
        let _ = write!(self.s, "{w} w ");
        for (i, q) in p.iter().enumerate() {
            let _ = write!(self.s, "{:.2} {:.2} {} ", q.0, q.1, if i == 0 { "m" } else { "l" });
        }
        self.s.push_str("S\n");
    }
}

pub fn pdf(p: &Project, c: &Curve, mech: &Mechanics, job: Option<&Job>) -> Vec<u8> {
    let mut g = Page { s: String::new() };
    let s = &p.spec;
    g.text(50.0, 790.0, 18.0, true, &p.name);
    g.text(50.0, 774.0, 9.0, false, &format!("HelixForge {} spring specification, {}", crate::APP_VERSION, crate::job::today()));
    g.line(&[(50.0, 766.0), (545.0, 766.0)], 0.8);
    let end = |e: &crate::spring::End| {
        let n = match e.style { EndStyle::Open => "open", EndStyle::OpenGround => "open, cut flat", EndStyle::Closed => "closed", EndStyle::ClosedGround => "closed, cut flat" };
        if e.style.closed() { format!("{n}, {:.2} closed coils", e.closed_turns) } else { n.to_string() }
    };
    let rows = [
        ("Type", format!("{:?} compression spring, {} hand, {} start(s)", s.family, if s.left_handed { "left" } else { "right" }, s.starts)),
        ("Outside diameter", format!("{:.2} mm (bottom), {:.2} mm (middle), {:.2} mm (top)", s.od_at(0.0), s.od_at(0.5), s.od_at(1.0))),
        ("Wire", format!("{} {:.2} mm along x {:.2} mm across", serde_json::to_value(&s.section).ok().and_then(|v| v["shape"].as_str().map(String::from)).unwrap_or_default(), s.axial_width(), s.radial_thickness())),
        ("Free length / coils", format!("{:.2} mm / {:.2} total", s.free_length, s.total_coils)),
        ("Bottom end", end(&s.bottom)),
        ("Top end", end(&s.top)),
        ("Material", p.material.name.clone()),
    ];
    let mut y = 748.0;
    for (a, b) in rows {
        g.text(50.0, y, 9.0, true, a);
        g.text(170.0, y, 9.0, false, &b);
        y -= 13.0;
    }
    y -= 8.0;
    g.text(50.0, y, 11.0, true, "Calculated values");
    g.text(330.0, y, 8.0, false, "basis");
    y -= 14.0;
    for v in &mech.values {
        let val = match (v.value, v.low, v.high) {
            (None, ..) => "unknown".to_string(),
            (Some(x), Some(a), Some(b)) => format!("{x:.3} {}  ({a:.3} to {b:.3})", v.unit),
            (Some(x), ..) => format!("{x:.3} {}", v.unit),
        };
        g.text(50.0, y, 8.5, false, &v.label);
        g.text(190.0, y, 8.5, false, &val);
        g.text(330.0, y, 8.5, false, &format!("{:?}", v.basis));
        y -= 11.5;
    }
    // Force curve
    let (x0, y0, w, h) = (400.0, 480.0, 140.0, 110.0);
    if let (Some(last), true) = (mech.curve.last(), mech.curve.len() > 2) {
        let fmax = last.force.max(1e-9);
        g.line(&[(x0, y0 + h), (x0, y0), (x0 + w, y0)], 0.8);
        let pts: Vec<_> = mech.curve.iter().map(|q| (x0 + w * q.displacement / last.displacement, y0 + h * q.force / fmax)).collect();
        g.line(&pts, 1.2);
        g.text(x0, y0 + h + 8.0, 8.0, true, &format!("Force, 0 to {fmax:.1} N"));
        g.text(x0, y0 - 12.0, 8.0, false, &format!("Compression, 0 to {:.1} mm", last.displacement));
        g.text(x0, y0 - 22.0, 8.0, false, &format!("Basis: {:?}", mech.curve_basis));
    }
    // Side view, drawn from the real centre line
    let (cx, base, k) = (470.0, 255.0, 170.0 / s.free_length.max(s.outer_diameter));
    for start in 0..s.starts {
        let pts: Vec<_> = c.frames(start, 48, None).iter().map(|f| (cx + f.p[0] * k, base + f.p[2] * k)).collect();
        g.line(&pts, (s.axial_width() * k * 0.25).clamp(0.5, 4.0));
    }
    g.text(cx - 40.0, base - 14.0, 8.0, false, "Side view (centre line)");
    y -= 6.0;
    if let Some(j) = job {
        g.text(50.0, y, 11.0, true, "Manufacture: mandrel winding");
        y -= 14.0;
        for t in [
            format!("{} passes in {} layers, {:.0} min motion, {:.1} m filament{}", j.stats.passes, j.beads().layers.len(), j.stats.seconds / 60.0,
                j.stats.spring_filament_mm / 1000.0, j.stats.spring_grams.map_or(String::new(), |g| format!(" ({g:.1} g)"))),
            format!("Smallest head clearance {:.1} mm ({}); longest poorly supported bead {:.1} mm", j.collision.min_clearance, j.collision.min_clearance_part, j.collision.longest_unsupported_mm),
            format!("G-code read back: path error {:.4} mm, {}", j.path.max_position_error, if j.path.ok { "matches the plan" } else { "DOES NOT MATCH" }),
            if p.machine.verified() { "Machine profile: commissioned".into() } else { "DRAFT: machine profile not commissioned on the printer".to_string() },
        ] {
            g.text(50.0, y, 8.5, false, &t);
            y -= 11.5;
        }
    }
    g.text(50.0, 60.0, 7.5, false, "Stress is nominal: notches between printed beads raise it locally. Calculated values are not test results. Plastic springs creep, relax and vary with settings, moisture and heat.");
    g.text(50.0, 50.0, 7.5, false, "Do not use for safety-critical loads without testing real parts.");

    let mut o = b"%PDF-1.4\n".to_vec();
    let objs = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 6 0 R /Resources << /Font << /F1 4 0 R /F2 5 0 R >> >> >>".into(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >>".into(),
        format!("<< /Length {} >>\nstream\n{}endstream", g.s.len(), g.s),
    ];
    let mut at = Vec::new();
    for (i, b) in objs.iter().enumerate() {
        at.push(o.len());
        o.extend(format!("{} 0 obj\n{b}\nendobj\n", i + 1).bytes());
    }
    let x = o.len();
    o.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).bytes());
    for a in at {
        o.extend(format!("{a:010} 00000 n \n").bytes());
    }
    o.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{x}\n%%EOF\n", objs.len() + 1).bytes());
    o
}
