# Testing

```powershell
cargo test --release -p helix-core
```

68 tests, about 30 s. The UI is type-checked by `npm test` in `ui/`; it has no automated click tests.

| Area | Checked against |
|---|---|
| Torsion constant, spring rate, Wahl | Closed formulas |
| Volume | The watertight solid mesh |
| Kinematics | 20,000 random round trips per table direction |
| G-code | Read back by a separate parser and forward model, compared with the plan |
| Timing | Peak table speed and acceleration of every accepted job |
| Collision | Known hits and misses; the fast version gives the same result as testing every point |
| Bead support | A bead on the mandrel, one in the air, one past the edge |
| Random designs | 400 shapes: no crash, finite numbers, rising force, closed meshes |
| Random jobs | 36 full jobs: either every check passes or there is a reason |
| Machine profile | Must equal `tilt_head_build/printer_octopus.cfg` |
| Examples | Every file opens and holds the current profile |
| Commissioning files | Axis check and dry run never heat or extrude |

Done by hand on 2026-12-24:

- FreeCAD 1.1 opened STEP files of four designs as valid closed solids; volume within 0.3 % of the mesh.
- FreeCAD reports 2 crossing sliver pairs of about 0.001 mm among 139,000 triangles on flat-ended meshes.
- The release exe was started, Generate wrote all 12 files, other file types were refused.
- Inch units were switched on, edited and switched back in the exe.
- All five workspaces, light theme and a 1000 x 640 window were tried in a browser.

**Not tested:** anything on the printer, forces of a real spring, and the Open/Save windows of the exe.
