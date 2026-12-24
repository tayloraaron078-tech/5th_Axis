# Manufacturing strategies

## Mandrel winding (used)

1. A thin-walled mandrel is printed upright: still nozzle, turning table. It comes out round about the real C axis even if X0 Y0 is slightly off.
2. Pause. Swap to the spring filament, or wrap tape.
3. The head tilts to B-85 beside the mandrel. Beads are laid along the wire from one end to the other, first on the mandrel, then on the beads below.
4. The spring is taken off the mandrel by hand.

Good: no layer line crosses the wire, and nothing hangs in the air.
Limits: the spring must be able to come off (barrel and hourglass shapes trap the mandrel), the wire surface has bead steps, and **the mandrel must not bond to the spring**.

Same material straight on the mandrel is blocked. With the filament swap, choose two plastics that do not weld; PLA and PETG are commonly used that way, but this has not been tested here.

### What the checker requires

- At least a third of each bead's width rests on the mandrel or a bead. Stretches with less may be at most 2 mm long.
- Nozzle within 15 deg of the surface normal, bead overhang within 50 deg.
- 0.8 mm between the head and anything printed. The head model comes from the V1 CAD, not from measuring.
- Flow, speed, acceleration, travel and Klipper extrusion limits.

Not modelled: whether a bead really sticks at -85 deg, sagging, warping, shrinkage onto the mandrel, belt slack.

### Which shapes pass

| Shape | Result with default sizes |
|---|---|
| Cylinder, cone, beehive | Pass |
| Dual rate, progressive, two starts, left hand, square wire | Pass |
| Barrel, hourglass | Blocked: heater sock just inside the 0.8 mm clearance. Model files only |
| Custom profile | Depends on the shape; treat as model only |

A cone must stand wide end down; the mandrel may not widen upward by more than 45 deg.

## Rejected

- **Free-air extrusion.** A soft strand sags. Five axes do not remove gravity.
- **Helical layers on a support wall.** Each turn ends in a step one pitch high. The nozzle sticks out only about 2.5 mm below the sock and cannot get past it.

## Possible, outside HelixForge

- **Flat layers with supports.** Export 3MF or STEP and slice it in Forca. Layer lines then cross the wire, and twist pulls on them.

## Not made

Separate mandrel STL, split mandrels, soluble support, hybrid flat and wound jobs.

## Two methods: mandrel and direct wire

Owner's decision 2026-12-24: offer both. Direct wire is tested first; the mandrel stays for strength and for small or tight springs. Filament swaps are hard on this printer and
move X and B by hand.

**Mandrel job: the single file does not home after the pause, so a bumped X or B would wind in the wrong place. Do not use it as it is.** It would have to be two files,
mandrel and winding, with a full `G28` between them. Traced through `[homing_override]` with the CAD head: with a 75 mm mandrel in the centre and the nozzle at Z60 or higher,
the lift, tilt, X, Y, Z switch (X-115 Y-114) and table homing all pass clear of it. Needs the nozzle below 150 C. Not tried on the printer. The gap depends on how well the
X switch repeats (not measured); 1 deg of tilt error changes it by 0.07 mm.

**Direct wire (like the S-pipe): the wire is built in slices with the nozzle leaning 40 to 50 deg above horizontal, away from the finished wire.**
`crates/helix-core/src/direct.rs` makes one test coil: `helixforge-cli direct-test <out.gcode>`. Not in the app yet.

**Test coil printed 2026-12-24:** wire 6.04 to 6.17 mm (design 6), outside 45.93 mm (design 46), springs well. Ridges on one side, probably from the slices overhanging 38.6 deg.
It broke off its foot at a light touch when it was taken down: the first slices only lie against a cold sloped face.

**`helixforge-cli direct-spring <out.gcode> [height]` (not printed yet)** changes both. The nozzle stands at 30 deg (overhang 22 deg) with a pitch of 17 mm, and there is no foot: a flat ring lies on the
deck as the end turn, a stem grows up out of it with a root 13 mm long, and bends over into the coil in fan-shaped slices of 0.18 to 0.30 mm. The coil cannot lie on the ring, because the leaning head needs the air below.
A tall coil gives way under the nozzle. Calculated sideways give of the tip (E 2680 MPa): 0.6 mm/N for the test coil, 5 at 75 mm height, 13 at 100, 45 at 150. The push of the nozzle has not been measured.

- Each slice is a continuous spiral, rim to middle and back out on the next one. The table stands still during a slice and turns about 0.7 deg between slices, always the same way.
- Taken from the horn and the S-pipe, which came out strong: 0.24 mm layers, 15 mm/s at most, no gaps, nozzle square to the layer. At least 6 s per slice, so it can set.
- A printed foot with a 45 deg face carries the first slices: leaning lowers the carriage 13.5 mm, and Z is kept at 0 or higher.
- Collisions are checked against the printed beads as points, because the winding check only knows shapes that are round about the table axis.

The table below was a first estimate. The full check of the 40 / 6 mm coil found 0.7 mm at a pitch of 12, so 45 deg needs a little over 12; the test uses 14 and keeps 2 mm.
Smallest coil pitch that keeps 0.8 mm to the V1 head, from an offline calculation (40 deg / 50 deg, head leaning to +X):

| Mean diameter, wire | Pitch at 40 deg | Pitch at 50 deg | Rate of one free coil, PLA |
|---|---|---|---|
| 27, 3 mm | 8.5 | 7.0 | 0.5 N/mm |
| 30, 5 mm | 10.5 | 9.0 | 2.9 N/mm |
| 40, 6 mm | 11.0 | 10.0 | 2.5 N/mm |
| 50, 8 mm | 13.5 | 12.0 | 4.1 N/mm |
| 60, 10 mm | 14.5 | 13.5 | 5.7 N/mm |

(Rate: round-wire formula, E 2680 MPa from the data sheet, Poisson 0.35 assumed.) So coils need 4 to 5.5 mm of air between them, and closed end coils are out.
Unsolved: a free coil gives way under the nozzle, which is what the test coil is for. Ties straight down to the coil below cannot be printed: the leaning sock reaches
3 mm below the tip. If they are needed, they have to stand outside the coil and reach in from the side. Layer lines cross the wire, which should make it weaker than wound beads. Nothing has been printed this way yet.
