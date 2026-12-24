# Machine integration

Profile: `profiles/machines/frankenprinter.json`. Sources: `tilt_head_build/printer_octopus.cfg`, `nonplanar/head_model.json`, `nonplanar/gen4axis.py`.
After any limit change on the printer run `helixforge-cli compare-config <printer.cfg>`, update the JSON and rebuild. A test fails while the two differ.

## What was found

| Item | Value |
|---|---|
| X / Y / Z / B | -161.35..142.65 / -211.97..106.03 / -3..230 / -90..90 |
| X0 Y0 | Table centre, corrected 2026-12-24 after a printed test |
| C | Turntable, + is counter-clockwise from above, 90 deg/s, 300 deg/s2 |
| B | 60 deg/s, 300 deg/s2 |
| Nozzle, filament | 0.6 mm, 1.75 mm |
| Tilt compensation in firmware | None |
| Coordinated XYZBCE | Yes: B and C are manual steppers registered as G-code axes |
| Table lash | 0.24 to 0.34 deg (angle test 2026-12-24). Beads alternate direction, so they shift 0.09 mm along the wire at r 15 and 0.009 mm across it: harmless |
| X/Y squareness | 90.38 deg, corrected on the printer by `[skew_correction]` since 2026-12-24. No effect here: it does not move Y0, and a job stays at Y0 |
| Pivot to nozzle | 46.0 mm, V1 head, the value the 4-axis prints use |
| Deck height | Turning the table moves the deck 0.21 mm up and down under the nozzle at r 19.5 and 0.30 mm at r 28 (mesh and lean of 2026-12-24). The profile holds that map in `table.deck`; the first 4 mm of the mandrel follow it, fading out |
| Bed heater | Ignored; no bed temperature is written |

## What is still needed

One list. Each item is also a check on the Manufacture page, where the result can be written down and ticked. Items 1, 2, 3, 5, 6 and 7 are done (axis check and dry run by the owner 2026-12-24).

| | Needed | How |
|---|---|---|
| 1 | Table turns freely, 5 turns each way | **Done** 2026-12-24 |
| 2 | Table keeps its position at 90 deg/s | **Done** 2026-12-24: no visible shift of the mark. (About 1 mm would be lash, 4 mm or more skipped steps) |
| 3 | Klipper accepts `LIMIT_VELOCITY` / `LIMIT_ACCEL` | **Done**: in the source of the printer's version (v0.14.0-17), and the axis check ran with them |
| 4 | Table centre: camera reading says within 0.02 mm, lens could hide 0.05 | A mandrel printed on the turning table is centred by itself; a wrong X centre only shows in its diameter. Within 0.2 mm of plan is fine |
| 5 | Pivot to nozzle length | **Done** for V1: 46.0, proven by the armtest and the pipe printed at B-90 |
| 6 | Head clearances | **Done** 2026-12-24: nozzle sticks out 2.5 mm as modelled, dry run touched nothing |
| 7 | Nothing touches in the dry run | **Done** 2026-12-24 |
| 8 | Mandrel is round within 0.1 mm and stays stuck | Mandrel file |
| 9 | First wound layer sticks at -85 deg | Full file, stopped after one layer. Set the gap on the first beads, see step 5 |

Also useful: which two filaments separate cleanly. The first test uses a PLA mandrel, because PLA is what has stuck to the unheated deck so far, and a PETG spring. PETG straight on the unheated deck is untested.

After a new bed mesh, or after touching the bed knobs or edge supports: put the new points in `table.deck` of the profile and the examples. Nothing checks this automatically.

Ticks are stored in the project. To make them count for new projects, put them in the profile JSON and rebuild.

## First run, in this order

Every step needs the owner at the printer with a hand on the emergency stop. Stop at the first surprise. HelixForge sends nothing itself.

1. **`_1_axis_check.gcode`** - no heat, no filament, empty table, probe off its dock, nozzle below 150 C. Run `G28` first and draw the mark at C0. Tilt to -85 and back, table spins, table and Z together. Clears items 1 to 3. **Done 2026-12-24.**
2. Item 6 with a ruler. **Done 2026-12-24.**
3. **`_2_dry_run`** - cold, no filament, no mandrel, 5 mm higher. Watch the hoses, cables and duct. Clears item 7. **Done 2026-12-24.**
4. **`_3_mandrel_only`** - prints the mandrel. Measure it; correct with "mandrel offset". Clears items 4 and 8.
5. **Full file** (`_DRAFT.gcode`). The first beads show the gap. Scraping or too thin: `SET_GCODE_OFFSET X_ADJUST=0.05 MOVE=1` backs the nozzle off;
   round and loose: `X_ADJUST=-0.05`. Write down the sum. Stop after the first wound layer and look. Clears item 9.
6. Finish the spring, measure it, and enter its forces under Calibration.

## When the V3 tilt head is fitted

The profile describes the V1 head. Before any job with V3: set `arm_x` / `arm_z` from a new `armtest`, replace the `head` boxes, copy changed B limits, and set the checks
`limits`, `arm`, `head`, `dry-run` and `first-wind` back to not done. `compare-config` sees changed limits only, not a different head.

## Rules while a mandrel stands on the table

- **Do not run G28.** The head would hit it.
- Do not switch the motors off (`M84`): the head could swing and the table angle is lost.
- Do not turn the table by hand.
- The pause uses `COLOR_CHANGE`: it lifts and parks at the back left. Continue with `LOAD_FILAMENT`, then `RESUME_COLOR_CHANGE`.
- The idle timeout is raised to 2 h for the pause. If it runs out the motors switch off: throw the job away.

## What the files do at the start

`G28`, `_CHECK_TILT_READY`, `BED_MESH_CLEAR` (a mesh does not turn with the table), register B and C with limits. `START_PRINT` is not used.
No configuration or firmware was changed.
