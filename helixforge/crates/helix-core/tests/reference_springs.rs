//! One reference spring per supported family, taken all the way to checked G-code.
use helix_core::job::{self, Job};
use helix_core::project::Project;
use helix_core::section::Section;
use helix_core::spring::*;
use helix_core::toolpath::{Kind, Scope};
use helix_core::{has_critical, Severity};

fn job(f: impl FnOnce(&mut Project)) -> Job {
    let mut p = Project::default();
    f(&mut p);
    let c = p.spec.build().expect("valid spring");
    let j = job::run(&p, &c, Scope::Full).expect("a plan");
    let bad: Vec<_> = j.issues.iter().filter(|i| i.severity == Severity::Critical).collect();
    assert!(bad.is_empty(), "{bad:#?}\n{:#?}\n{:#?}", j.stats, j.collision);
    assert!(j.path.ok && j.path.extruding_moves > 1000, "{:?}", j.path);
    assert_eq!(j.collision.collisions, 0);
    // The deposited spring must hold the material of the design.
    // The mesh has the ends ground flat, as the wound spring does.
    let solid = helix_core::mesh::spring_mesh(&c, 96, 12).check().volume_mm3;
    let want = solid * j.beads().printed_area / p.spec.section.area();
    let got = j.stats.spring_filament_mm * p.machine.filament_area() / p.settings.flow;
    assert!((got / want - 1.0).abs() < 0.04, "wound {got:.0} mm3, design {want:.0} mm3");
    j
}

#[test]
fn cylindrical() {
    let j = job(|_| {});
    assert!(j.moves.iter().filter(|m| m.kind == Kind::Wind).all(|m| m.v_c <= 90.0 + 1e-6 && m.a_c <= 300.0 + 1e-6));
}
#[test]
fn left_hand_open_ends() {
    job(|p| { p.spec.left_handed = true; p.spec.bottom.style = EndStyle::Open; p.spec.top.style = EndStyle::Open; });
}
#[test]
fn square_wire() {
    job(|p| p.spec.section = Section::rect(3.0, 3.0, 0.4));
}
#[test]
fn dual_rate_and_progressive() {
    job(|p| p.spec.pitch = PitchProfile::DualRate { ratio: 2.0, split: 0.5 });
    job(|p| p.spec.pitch = PitchProfile::Progressive { ratio: 2.0 });
}
#[test]
fn two_starts() {
    job(|p| { p.spec.starts = 2; p.spec.total_coils = 5.0; p.spec.free_length = 70.0; });
}
#[test]
fn conical() {
    job(|p| { p.spec.family = Family::Conical; p.spec.top_diameter = 22.0; });
}
#[test]
fn barrel_beehive_hourglass_are_planned_or_explained() {
    for f in [Family::Barrel, Family::Beehive, Family::Hourglass] {
        let mut p = Project::default();
        p.spec.family = f;
        let c = p.spec.build().unwrap();
        match job::run(&p, &c, Scope::Full) {
            Ok(j) => {
                println!("{f:?}: exportable {} {:?}", j.exportable(), j.issues.iter().filter(|i| i.severity == Severity::Critical).collect::<Vec<_>>());
                assert!(j.path.ok && (j.exportable() || has_critical(&j.issues)), "{f:?} {:?}", j.path)
            }
            Err(e) => { println!("{f:?}: {e}"); assert!(e.len() > 20) }
        }
    }
}

#[test]
fn commissioning_files_never_heat_or_extrude() {
    let p = Project::default();
    let dry = job::run(&p, &p.spec.build().unwrap(), Scope::DryRun).unwrap();
    assert!(dry.exportable(), "{:?}", dry.issues);
    for t in [dry.post.text.clone(), job::axis_check(&p)] {
        for l in t.lines().map(|l| l.split(';').next().unwrap().trim()) {
            let c = l.split_whitespace().next().unwrap_or("");
            assert!(!["M104", "M109", "M140", "M190", "M84", "M18"].contains(&c), "{l}");
            assert!(!(c == "G1" && l.contains(" E")), "{l}");
        }
        let (mut mv, i) = helix_core::sim::parse(&t, &p.machine);
        assert!(i.is_empty(), "{i:?}");
        assert!(helix_core::sim::time_moves(&mut mv, &p.machine).is_empty());
        println!("motion {:.0} s, peak C {:.1} deg/s {:.0} deg/s2, peak B {:.1}", mv.last().map_or(0.0, |m| m.t1),
            mv.iter().map(|m| m.v_c).fold(0.0, f64::max), mv.iter().map(|m| m.a_c).fold(0.0, f64::max), mv.iter().map(|m| m.v_b).fold(0.0, f64::max));
        assert!(!mv.is_empty() && mv.iter().all(|m| m.v_c <= 90.0 + 1e-6 && m.v_b <= 60.0 + 1e-6));
    }
    assert!(dry.post.text.contains("DRAFT - NOT MACHINE-READY"));
}

/// Small repeatable generator, so a failure can be replayed.
struct Rng(u64);
impl Rng {
    fn f(&mut self, a: f64, b: f64) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        a + (b - a) * (self.0 % 1_000_003) as f64 / 1_000_003.0
    }
    fn pick<T: Copy>(&mut self, v: &[T]) -> T {
        v[(self.f(0.0, v.len() as f64) as usize).min(v.len() - 1)]
    }
}

fn random_project(r: &mut Rng) -> Project {
    let mut p = Project::default();
    let s = &mut p.spec;
    s.family = r.pick(&[Family::Cylindrical, Family::Conical, Family::Barrel, Family::Hourglass, Family::Beehive, Family::CustomProfile]);
    s.outer_diameter = r.f(8.0, 90.0);
    s.top_diameter = s.outer_diameter * r.f(0.5, 1.4);
    s.mid_diameter = s.outer_diameter * r.f(0.6, 1.4);
    s.diameter_points = vec![[0.0, s.outer_diameter], [0.4, s.mid_diameter], [1.0, s.top_diameter]];
    let (w, t) = (r.f(1.0, 9.0), r.f(1.0, 9.0));
    s.section = if r.f(0.0, 1.0) < 0.5 { Section::circle(w) } else { Section::rect(w, t, 0.3) };
    s.free_length = r.f(10.0, 160.0);
    s.total_coils = r.f(2.0, 14.0);
    s.left_handed = r.f(0.0, 1.0) < 0.5;
    s.starts = r.pick(&[1, 1, 1, 2, 3]);
    let styles = [EndStyle::Open, EndStyle::OpenGround, EndStyle::Closed, EndStyle::ClosedGround];
    (s.bottom.style, s.top.style) = (r.pick(&styles), r.pick(&styles));
    p
}

#[test]
fn random_designs_never_crash_and_meshes_stay_closed() {
    let mut r = Rng(0x9E37_79B9_7F4A_7C15);
    let mut built = 0;
    for i in 0..400 {
        let p = random_project(&mut r);
        let c = match p.spec.build() { Ok(c) => c, Err(e) => { assert!(e.len() > 10); continue } };
        let bad = has_critical(&c.check());
        let m = p.mechanics(&c);
        assert!(m.values.iter().all(|v| v.value.map_or(true, f64::is_finite)), "{i}: {:?}", p.spec);
        assert!(m.curve.windows(2).all(|w| w[1].force >= w[0].force), "{i}: force must rise, {:?}", p.spec);
        if !bad {
            built += 1;
            let k = helix_core::mesh::spring_mesh(&c, 24, 4).check();
            assert!(k.watertight && k.volume_mm3 > 0.0, "{i}: {:?}", p.spec);
        }
    }
    assert!(built > 60, "only {built} usable designs");
}

#[test]
fn random_jobs_are_either_fully_checked_or_refused_with_a_reason() {
    let list: Vec<Project> = { let mut r = Rng(77_777); (0..36).map(|_| random_project(&mut r)).collect() };
    let next = std::sync::atomic::AtomicUsize::new(0);
    let ok = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|t| for _ in 0..4 { t.spawn(|| loop {
        let Some(p) = list.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) else { return };
        let Ok(c) = p.spec.build() else { continue };
        match job::run(p, &c, Scope::Full) {
            Err(e) => assert!(e.len() > 15, "{e}"),
            Ok(j) if j.exportable() => {
                ok.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                assert!(j.path.ok && j.collision.collisions == 0, "{:?}", p.spec);
                assert!(j.moves.iter().all(|m| m.v_c <= 90.1 && m.a_c <= 300.1 && m.v_b <= 60.1), "{:?}", p.spec);
            }
            Ok(j) => assert!(has_critical(&j.issues)),
        }
    }); });
    println!("{} of {} random jobs exportable", ok.into_inner(), list.len());
}

#[test]
fn example_projects_open_and_match_the_current_printer() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut n = 0;
    for f in std::fs::read_dir(dir).unwrap().flatten().map(|f| f.path()).filter(|f| f.extension().map_or(false, |e| e == "hforge")) {
        let p = Project::from_json(&std::fs::read_to_string(&f).unwrap()).unwrap_or_else(|e| panic!("{f:?}: {e}"));
        assert_eq!(p.machine, helix_core::machine::MachineProfile::frankenprinter(), "{f:?} holds an old machine profile");
        assert!(!has_critical(&p.spec.build().unwrap().check()), "{f:?}");
        n += 1;
    }
    assert!(n >= 6);
}

/// The gap under the nozzle on the first layer, against the deck as the angle-test tool computes it.
#[test]
fn first_layer_follows_the_measured_deck() {
    let p = Project::default();
    let c = p.spec.build().unwrap();
    let j = job::run(&p, &c, Scope::MandrelOnly).unwrap();
    let deck = p.machine.table.deck.clone().expect("the profile holds a deck map");
    // nonplanar/angletest.py height(28, 0, 95) and height(28, 0, 265)
    for (ang, want) in [(95f64, 0.225), (265.0, -0.074)] {
        let (s, k) = (-ang).to_radians().sin_cos();
        assert!((deck.height([28.0 * k, 28.0 * s], [28.0, 0.0]) - want).abs() < 0.001);
    }
    let (mut n, mut swing) = (0, (f64::MAX, f64::MIN));
    for mv in j.moves.iter().filter(|m| matches!(m.kind, Kind::Prime | Kind::Brim)) {
        for q in [mv.from, mv.to] {
            let (tip, _) = helix_core::kinematics::forward(&p.machine, &q);
            let gap = tip[2] - deck.height([tip[0], tip[1]], [q.x, q.y]);
            assert!((gap - p.settings.mandrel_layer).abs() < 0.002, "gap {gap}");
            swing = (swing.0.min(tip[2]), swing.1.max(tip[2]));
            n += 1;
        }
    }
    assert!(n > 500 && swing.1 - swing.0 > 0.2, "{n} {swing:?}");
    // Flat again above, so the winding surface and the mandrel top are untouched.
    let top = j.moves.iter().filter(|m| m.kind == Kind::Mandrel).map(|m| m.to.z).fold(0.0, f64::max);
    let flat = { let mut q = p.clone(); q.machine.table.deck = None; job::run(&q, &c, Scope::MandrelOnly).unwrap() };
    let top0 = flat.moves.iter().filter(|m| m.kind == Kind::Mandrel).map(|m| m.to.z).fold(0.0, f64::max);
    assert!((top - top0).abs() < 1e-6);
}
