# Roadmap

| Phase | State |
|---|---|
| 1 Foundation | Done |
| 2 Manufacturing proof of concept | Done in calculation. **Not proven on the printer** |
| 3 Advanced geometry | Mostly done. Missing: telescoping, rectangular and oval envelopes, hollow and drawn sections, feet and plates |
| 4 Advanced manufacturing | Multi-bead winding and mandrels done. Missing: automatic collision avoidance, hybrid jobs, separate or split mandrels |
| 5 Other families | Not started: extension, torsion, spiral, wave, nested, volute |
| 6 Engineering and calibration | Requirement solver, one-number calibration and PDF done. Missing: creep, fatigue, FEA |
| 7 Release | Not started: installer, signing, icon design, updates |

## Next

1. Commission the printer ([docs/MACHINE_INTEGRATION.md](docs/MACHINE_INTEGRATION.md)) and wind `examples/FirstTest_Small.hforge`.
2. Measure that spring and calibrate.
3. Let the winding tilt adapt so barrel and hourglass shapes clear the sock.
4. Torsion springs: closest to what winding already does. Then extension springs.
