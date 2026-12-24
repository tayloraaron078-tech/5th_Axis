# Architecture

```
ui/            React + TypeScript + Three.js. Draws and edits. Calculates nothing about springs or motion.
src-tauri/     Desktop window. One command, `call(name, json)`, plus .hforge/.cfg file access.
crates/helix-core/   Everything else. No UI, no network. Depends on serde and serde_json only.
crates/helix-cli/    Same core from the command line, and the local server for UI development.
profiles/machines/   The machine profile, compiled into the core.
examples/      Project files, opened by a test.
```

`helix-core` can be used from another program (for example Forca) as a Rust library, or through `api::call` with JSON.

| Module | Job |
|---|---|
| `section` | Wire cross-section: outline, area, torsion constant |
| `spring` | Centre line, pitch and diameter profiles, ends, frames, shape checks |
| `mesh`, `step`, `export` | Triangle meshes, STEP solids, STL/3MF/OBJ/CSV |
| `mechanics`, `materials`, `calibration`, `solve` | Forces, material data with sources, fit to measured springs, design from requirements |
| `machine`, `kinematics` | Printer description; part <-> machine coordinates |
| `toolpath`, `strategy` | Mandrel winding plan; which methods are sensible and why |
| `gcode` | Klipper output |
| `sim` | Independent G-code reader, its own forward model, Klipper look-ahead timing, comparison with the plan |
| `collision` | Head against deck, mandrel and laid beads; bead support |
| `job`, `package`, `report`, `project`, `api` | Run the chain, write the files, PDF, project format, JSON commands |

## Data flow

project -> `spring` curve -> `toolpath` plan -> `gcode` text -> `sim` reads the text -> compare with plan -> `collision` on the read-back motion -> export or block.

Collision and timing look at the **written G-code**, not at the plan, so an output mistake is caught too.

## Rules

- A critical issue blocks G-code. STL, STEP and 3MF are still written.
- Each number carries a basis: theory, estimate, calibrated or unsupported. Unknown material values stay empty.
- Project files hold their own machine profile and settings, so an old project gives the same result later. The Manufacture page warns when it differs from the built-in profile.
- The wire cross-section uses two axes: `width` along the spring axis, `thickness` across the coil radius.

## Adding a spring family

Cylinder-like shapes: add a `Family` and its radius in `spring.rs`; everything else follows. Extension, torsion, spiral and wave springs need a
new centre line with hooks or legs, their own mechanics, and a new winding plan.
