# Kinematics

X and Z carry the head, Y carries the turntable. B tilts the head about an axis parallel to Y, C turns the part.
Klipper moves the *carriage*. The nozzle tip swings with B:

```
tip_x = X + Lx sin B
tip_z = Z + Lz (1 - cos B)
```

`Lx = Lz = 46.0 mm`, pivot to nozzle tip, V1 tilt head. Proven by the 4-axis prints: `armtest` lined up with it, and the S-pipe printed at B-90 has its legs
90.1 mm apart against 90.0 planned. At B-85 an error of 0.1 mm in Lx moves the nozzle 0.1 mm toward or away from the mandrel, so the last tenths are set
on the first bead with `SET_GCODE_OFFSET X_ADJUST`. A new head (V3) needs a new value.

- +B moves the tip toward +X. Winding uses B-85: the head body lies on the +X side of the part.
- +C turns the table counter-clockwise seen from above. Part point = R(-C) x (machine point - table centre).
- C has no end stop. Turns are counted on, never unwound, so a job reaches C-270000 or so. Free turning is an open machine check.

**Compensation is applied once, here.** The firmware has none for B or C. If it is ever added there, take it out of `kinematics.rs`.

## Inverse

Two solutions reach a tilted nozzle: B negative, or B positive with the table half a turn further. The profile's `b_side` picks the side; the nearest turn
of C is used. With the nozzle upright C is free (the singularity) and keeps its last value. A point outside the limits gives an error naming the axis.

## Speed

Klipper's `F` is the XYZ speed, or the fastest extra axis when X, Y and Z stand still. The generator works out the bead speed on the part and converts it.
The printer's own macros register B and C without speed limits, so each file registers them again with `LIMIT_VELOCITY` and `LIMIT_ACCEL` (C 90 deg/s, 300 deg/s2).
That lasts until the next registration or restart and changes no configuration file.

`sim.rs` contains a port of Klipper's look-ahead planner, including the junction rule for extra axes, and reports the peak speeds.

## Tests

20,000 random joint positions per table direction, forward -> inverse -> forward, agree within 1e-9 mm. The G-code reader has its own forward model, written separately.
