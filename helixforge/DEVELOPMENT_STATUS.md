# Development status

Last updated 2026-12-24. Version 0.1.0. Nothing is committed yet; the folder is untracked in the 5th_Axis repository, which is public.

## Works and is tested in software

- Compression springs: cylinder, cone, beehive (wound); barrel, hourglass, custom profile (model files)
- Pitch: constant, dual rate, progressive, custom. Several starts. Left and right hand
- Ends: open or closed, flat or not, each side on its own
- Wire: round, ellipse, rectangle (also rounded or square), triangle, hexagon, D, polygon; fixed rotation
- Force, stress, travel, buckling, mass, with basis and range
- Requirement solver for round-wire cylinders
- Mandrel winding, collision, support, limits, timing, G-code read-back
- Simulation with G-code view, calibration, undo, recovery, inch units, two themes
- STL, STEP, 3MF, OBJ, PDF, CSV, JSON, PNG

- Direct wire: one test coil from the command line (`direct-test`, printed 2026-12-24) and a spring on a flat ring (`direct-spring`, not printed yet), with their own collision check

## Not proven

- The axis check and the dry run have run on the printer (2026-12-24, both fine). 3 of 10 machine checks are open: table centre (mandrel diameter), mandrel, first wound layer. Nothing has been extruded yet
- Mandrel job: the single file does not home after the filament swap. Do not use it; it has to become two files with G28 between
- Head sizes come from the V1 CAD; only the nozzle stick-out (2.5 mm) is measured. Pivot length 46.0 is proven by the 4-axis prints, V1 only (see MACHINE_INTEGRATION.md before fitting V3)
- No predicted force has been compared with a real spring

## Not made

- Extension, torsion, spiral, clock, wave, volute, nested, telescoping, rectangular- and oval-envelope springs, flexures
- Hollow, SVG and hand-drawn wire shapes; wire that changes size or twists along its length
- Mounting feet, plates, pins, reduced end coils
- View cube, measuring tool
- Creep, fatigue, temperature, moisture, FEA
- Most of the materials asked for: only five profiles have sourced data. No filament import from slicers
- Printer model import (STEP/STL), full machine picture in the simulation, automatic collision fixes
- Hybrid jobs, soluble support, separate mandrel files
- STEP of flat-ended springs holds the wire **before** the ends are cut
- Installer and code signing

## Known limits

- Barrel and hourglass miss the 0.8 mm sock clearance by a hair with the estimated head model. Measuring the head may clear them
- Flat-ended meshes keep a few slivers of about 0.001 mm
- `target/` grows to several GB; it is ignored by git and safe to rebuild

- The deck height map in the profile is a copy of the printer's mesh of 2026-12-24. A new mesh means a new copy, by hand

## For the next session

- Read `docs/ARCHITECTURE.md`, then `docs/MACHINE_INTEGRATION.md`
- Run `cargo test --release -p helix-core` first. A failing `profile_matches_the_printer_config` means the printer was re-measured: update the profile JSON, then the example files
- Never change the printer configuration, send motion, or start a print without the owner's explicit approval
- `.claude/launch.json` in the repository root has two entries for UI development: `helixforge-core` and `helixforge-ui`
