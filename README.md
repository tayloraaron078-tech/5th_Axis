# 5th Axis: a 4-axis CR-10S Pro (with a 5th on the way)

A Creality **CR-10S Pro** rebuilt into a **4-axis printer**. A fourth axis, **B**, tilts the hotend left and
right, so the nozzle can follow sloped surfaces instead of stacking flat layers. The whole thing runs on
**Klipper**, built mostly from a gutted **FLSUN Q5** delta and parts from the bin.

<p align="center">
  <img src="tilt_head_build/tilt_switch_preview_B0.png" width="420" alt="Tilt head: pivot bracket, toothed rotor, homing switch and flag">
  <img src="tilt_head_build/tilt_pivot_preview_B0.png" width="420" alt="Tilt head at B = 0">
</p>

## Status

| | |
|---|---|
| ✅ Klipper on an MKS Robin Nano V1.3 | Board, wiring, heaters, fans and all 4 motors verified |
| ✅ Homing | Tilt on its own switch with a hard stop, X/Y on the stock endstops, Z on a switch the nozzle presses |
| ✅ Calibrated | Z endstop height, tilt zero (±0.4°), Y coordinates for the new head |
| 🔧 In progress | New toothed rotor + closed GT2 loop (3.8:1), new Bowden extruder, hotend fan, hotend PID |
| 🧪 Written, not printed yet | Non-planar G-code generator: tilted tile, S-bend pipe printed in one continuous path |
| 🗺️ Next | Probe on the tilting cradle for a bed mesh, then a 5th axis |

## How it works

- **The B axis** is a printed rotor on two 608 bearings below the X carriage, driven by a NEMA17 through a
  20T → 76T GT2 belt reduction. The **Bambu X1E hotend** rides on a swappable cradle, ~41 mm below the pivot.
  About 0.02 mm of nozzle movement per microstep.
- **Klipper** runs B as a `manual_stepper` registered as G-code axis `B` (`G1 X.. Z.. B..`). No custom
  firmware.
- **Tool-length compensation** lives in the G-code generator, not the firmware: the carriage is placed at
  `X = Xt − L·sin B`, `Z = Zt − L·(1 − cos B)`, so the *nozzle tip* lands where it should.
- **Z homes on a bed-edge switch pressed by the nozzle** (Voron style). A switch under the gantry would act
  as a hard floor, and a tilted head puts the carriage below Z0.
- **Both homing switches are wired C + NC** (normally closed), so a broken wire reads "triggered" and stops
  homing instead of crashing.

## Hardware

| | |
|---|---|
| Frame, bed, X/Y/Z, PSU | CR-10S Pro stock (both Z motors on one driver) |
| Controller | MKS Robin Nano V1.3 (STM32F407) from the FLSUN Q5, 5 socketed drivers (TMC2208 / TMC2209) |
| Host | Ubuntu Server + Klipper, Moonraker, Fluidd |
| B motor | FLSUN Q5 NEMA17, 20T pulley, printed 76T rotor, 2GT 6 mm 260 mm closed loop |
| Hotend | Bambu X1E on a printed cradle, Bowden-fed. Tilt while printing about ±20° (limited by the silicone sock) |
| Part cooling | Stock CR-10 40 mm blower in front of the hotend, printed duct |
| Z endstop | Bare microswitch on a printed bed-edge clamp |
| B endstop | Q5 button switch + adjustable M3 hard stop, printed mount and flag |
| Head wiring | The stock 30-pin gantry ribbon, every conductor re-mapped and measured |

## Repository layout

```
tilt_head_build/            ← the conversion
  printer.cfg                 Klipper config (design copy, fully commented)
  host_printer.cfg            what's actually on the printer
  macros_4axis_2026-11-29.cfg macros updated for this build
  tilt_pivot.scad             bracket, rotor, cradle, blower duct (OpenSCAD, parametric)
  tilt_switch.scad            B homing switch mount + flag + hard stop
  z_switch_bracket.scad       bed-edge Z switch clamp + knob
  board_adapter.scad          Robin Nano → CR-10 electronics box adapter
  *.stl / *.png               exported parts and previews
  nonplanar/gen4axis.py       4-axis / non-planar G-code generator (pure Python)
  RIBBON_BREAKOUT.md          30-pin ribbon map, measured on this printer
  WIRING_CHECKLIST.md         port-by-port wiring
  MOVE_CHEATSHEET.md          moving all 4 axes, and which way they go
*.cfg (top level)           the printer's config before the conversion, for reference
20251121-221329/            older config backup
```

## Using the configs

The configs are for **this** printer's wiring. Pins, directions and calibrated values (Z endstop height,
tilt `trip`, Y limits) won't be right for another machine. Treat them as a worked example.

- Board firmware: Klipper, STM32F407, **32 KiB bootloader**, 8 MHz crystal, serial on USART3 (PB11/PB10),
  250000 baud. Copy `klipper.bin` to the SD card as `Robin_nano35.bin`.
- `G28` refuses to run with the nozzle above 150 °C (it presses a plastic switch button).
- The board pin-out sheet is MKS's own: [MKS Robin Nano V1.3 PIN.pdf](https://github.com/makerbase-mks/MKS-Robin-Nano-V1.X/tree/master/hardware).

## Non-planar G-code

`tilt_head_build/nonplanar/gen4axis.py` writes G-code with B moves directly, with no slicer:

```
python gen4axis.py armtest      # calibrate the pivot-to-nozzle length
python gen4axis.py tile         # 40×40 tile with a 15° arched top, nozzle normal to the surface
python gen4axis.py pipe         # S-bend pipe, 0 → −90° → 0, one continuous path
```

Moves are split so B changes ≤ 1° per line, and anything outside the machine or tilt limits is refused.
Every file starts with `_CHECK_TILT_READY`, so it won't run unless B is homed.

## Safety

Homing a tilting head can wreck it. Fit the hard stop before the first `G28`, keep a hand on the
emergency stop, and lift Z before big tilts near the bed.

## Credits

- Ribbon pin-out starting point: the community netlist in
  [SkullKill/cr-10s-pro-mods](https://github.com/SkullKill/cr-10s-pro-mods) (corrected by measurement here).
- [Klipper](https://www.klipper3d.org/) for extra-axis `manual_stepper` support.
- Designed with Claude Code.
