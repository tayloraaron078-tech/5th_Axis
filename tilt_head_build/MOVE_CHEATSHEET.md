# Moving the axes - cheat sheet (2026-11-29)

Directions seen from the FRONT of the printer.

| Axis | What moves | **+** | **-** | Limits |
|---|---|---|---|---|
| **X** | the head, along the gantry | head goes right | head goes left (X endstop) | -4 ... 300 |
| **Y** | **the bed** | bed comes toward you (nozzle lands further back on the bed) | bed goes away (Y endstop) | -60.4 ... 257.6 (Y0 = just behind the Z switch jaw) |
| **Z** | the gantry | up | down | -3 ... 400 |
| **B** (tilt) | the hotend | tip swings toward +X (right), CCW | tip swings toward -X (left), toward the tilt switch at ~-95 | keep within -90 ... +90 |

Verified on the printer: X, Z, B (B on 2026-11-27). Y is the usual CR-10 layout: check it on the first move.

## Homed (after G28) - normal jogging

```
G91                 ; relative moves
G1 X10 F3000        ; head 10 mm right
G1 Y-10 F3000       ; bed 10 mm away from you
G1 Z5 F300          ; gantry up 5 mm
G1 B15 F600         ; tip 15 deg toward +X (F600 is roughly 10 deg/s)
G90                 ; ALWAYS go back to absolute
```

Absolute (G90):
```
G1 B0 F600          ; head upright
G1 X150 Y150 Z25 F3000
```

## Not homed

Klipper refuses G1 on an unhomed axis.

```
FORCE_MOVE STEPPER=stepper_x DISTANCE=10 VELOCITY=10
FORCE_MOVE STEPPER=stepper_y DISTANCE=10 VELOCITY=10
FORCE_MOVE STEPPER=stepper_z DISTANCE=5 VELOCITY=3
```
FORCE_MOVE ignores endstops and limits: short moves only.

Tilt:
```
MANUAL_STEPPER STEPPER=tilt ENABLE=1
MANUAL_STEPPER STEPPER=tilt SET_POSITION=0
MANUAL_STEPPER STEPPER=tilt MOVE=10 SPEED=10    ; +10 deg from where it is now
```
If MOVE is refused after G28, the tilt is registered as B: use `G1 B`, or first
`MANUAL_STEPPER STEPPER=tilt GCODE_AXIS=` to take it back.

## Z is "out of range" after the measuring G28

While `_Z_SWITCH` has `measured: False`, G28 stops before homing Z. Klipper then
believes Z = 20 (it called the start 0 and lifted 20), wherever the gantry really is,
so it won't go below -3. Tell it the real height:

1. Measure nozzle tip to the PEI with a ruler, say 168 mm.
2. `SET_KINEMATIC_POSITION Z=168` (use your number; err LOW, never high).
3. Now Fluidd's Z is about the real height. Come down, slowing to 1 mm steps below ~20.

If you set it HIGHER than the truth, Klipper lets the nozzle go below the bed. Lower is safe.

## Watch out

- Lift to Z 20+ before tilting past ~20 deg near the bed.
- Below -90 the head meets the tilt switch, then the stop screw. Nothing stops it on the + side.
- `M84` or 10 min idle = motors off: the head can swing and the tilt counts as unhomed.
- Fluidd jog buttons are X/Y/Z only; tilt goes through the console.
- The Z switch sits on the front edge at X46.2 Y-20 (sticks up 4 mm): keep low moves away from it.
