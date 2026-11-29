# CR-10S Pro → MKS Robin Nano V1.3 wiring checklist

Matches `printer.cfg` draft 2 (2026-11-24). Port names are the labels printed on the Robin Nano board.
Tick each box as you go.

> **Update 2026-11-25:** the X motor, extruder motor, X endstop, hotend heater, thermistor, both fans, the probe
> and the tilt motor/endstop all reach the board through the **30-pin ribbon**. Wire those from the breakout
> map in `RIBBON_BREAKOUT.md`, which overrides the rows below for them. Two changes from this sheet:
> the **hotend fan is always on** (its − is ground at the gantry board, so it doesn't go to HE1), and the old
> bed-sensor port on the gantry board carries **24 V**, so leave it empty.
> Directly to the board, as below: power, Y motor, Y endstop, both Z motors, bed MOSFET signal, bed thermistor.

## Before you start

- [ ] **Unplug the CR-10 from the wall** and unplug the USB cable. Never wire anything with power on.
- [ ] **Never plug or unplug a motor while the board has power.** It can kill the stepper driver.
- [ ] Take a photo of the old CR-10 board with everything still plugged in, so you can trace each wire later.
- [ ] Label each wire with tape as you unplug it from the old board (X motor, Y endstop, and so on).
- [ ] Check the drivers in the Robin Nano's sockets. They should still be seated the same way they were in the Q5. Leave the E1 socket empty for now; the tilt motor comes later.

## 1. Power

| ✓ | CR-10 wire | Robin Nano port | Notes |
|---|---|---|---|
| [ ] | 24 V power supply **+ and −** | **Power input** (screw terminals) | **Check polarity twice.** Red/+ to +, black/− to −. Reversed power can destroy the board. The board takes 12–24 V, so the CR-10's 24 V is fine. |

## 2. Motors (4-pin plugs)

| ✓ | CR-10 motor | Robin Nano port | Notes |
|---|---|---|---|
| [ ] | X motor | **X-MOT** | |
| [ ] | Y motor | **Y-MOT** | |
| [ ] | Both Z motors (the Y-splitter cable) | **Z-MOT** | Both motors on one port, like stock. Turn this driver's current up a little later (see `printer.cfg` comments). |
| [ ] | Extruder motor | **E0-MOT** | |
| — | Tilt motor | E1-MOT | **Later.** Needs a 5th driver and the cradle. |

**Plug orders can differ between Creality and MKS.** With a multimeter on resistance, the two wires of each coil
read a few ohms between them (1–4 Ω); wires from different coils read nothing. Each coil's pair must sit side by
side in the plug. If a motor only buzzes or shakes when it runs later, swap the **middle two** wires of its plug.
A motor running the wrong *direction* is fixed in the config, not in the wiring.

## 3. Endstops

| ✓ | CR-10 wire | Robin Nano port | Notes |
|---|---|---|---|
| [ ] | X endstop switch | **X-** | |
| [ ] | Y endstop switch | **Y-** | |
| — | Old inductive bed sensor | *(nothing)* | Retired. The Q5 probe replaces it. |
| ✓ | Q5 microswitch probe | **Z-** (PA11 / GND / 5V) | Wired and tested 2026-11-26, own cable. Stays here. Mounting on the cradle still to do; mesh only. |
| [ ] | Bed-edge Z switch (bare microswitch, C + NC) | **PW_DET** (PA2 / GND / 5V) | **2026-11-29.** NC → PA2, C → GND, 5V left empty. Not MT_DET: that's the runout sensor. |
| [ ] | Tilt endstop (Q5 button switch, C + NC) | **Z+** (PC4 / GND / 5V) | **Own new cable (2026-11-29), not the ribbon.** NC → PC4, C → GND, 5V left empty. Ribbon pin 10 (hotend-fan return) must stay on a board GND (see note below). |

Pin order per port is from `board_docs/MKS_Robin_Nano_V1.3_PIN.pdf` (legend order, not physical end: find 5V with a meter).

**Check pin order before plugging in.** The board's endstop ports are 3-pin; read the labels next to each one
(usually S / G / V, or similar). A plain switch uses **S (signal) and G (ground) only**. Don't let a switch
connect **V to G**: pressing it would short the board's power rail. If the CR-10 plug's wires land differently,
move the pins in the plug (lift the little tab with a pin or needle) rather than forcing it.

## 4. Heaters and thermistors

| ✓ | CR-10 wire | Robin Nano port | Notes |
|---|---|---|---|
| [ ] | Hotend heater cartridge (2 wires) | **HE0** | Either way round. |
| [ ] | Hotend thermistor (2 wires) | **TH1** | **Not** either way round on this printer: ribbon pin 12 must go to TH1's GND pin (see `RIBBON_BREAKOUT.md`). |
| [ ] | Bed **external MOSFET signal input** (the 2 wires that went to the old board's bed output) | **H-BED** | Use H-BED, not HE1. The MOSFET's 2-pin control input isn't labelled, but polarity matters: copy the old board (the wire that sat on its bed output **+**, usually red, goes to H-BED **+**). Reversed, the bed just won't heat and Klipper stops with "not heating at expected rate"; swap the two wires if so. The bed's thick power wires stay on the MOSFET and the power supply, not the board. |
| [ ] | Bed thermistor (2 wires) | **TB** | Either way round. Not TH2. Find TB with the MKS V1.3 PIN.pdf if its label is hard to see. |

**Both thermistor ports need a thermistor plugged in**, or Klipper shuts down at once with the full config.
Your hotend thermistors are out right now. Until the long hotend exists, use the plan from the build notes:
the Micro Swiss heater block loose on the bench, with its heater on HE0 and the CR-10 thermistor on TH1.
**Rest it on something that can't burn** and never leave it heating unattended.

## 5. Fans

| ✓ | CR-10 wire | Robin Nano port | Notes |
|---|---|---|---|
| [ ] | Part-cooling fan | **FAN** | Check **+ / −**. Fans don't run backwards; reversed, they just don't spin, and some get damaged. |
| — | Hotend heat-sink fan | *(nothing on the board)* | **Always on.** Its − is ground at the gantry board (ribbon pin 10), so it runs whenever the printer has power. HE1 stays empty. |
| [ ] | Board cooling fan (if the CR-10 has one in the electronics box) | **Straight to the 24 V supply** | Always on. |

## 6. Other

| ✓ | CR-10 wire | Robin Nano port | Notes |
|---|---|---|---|
| [ ] | Filament runout sensor | **MT_DET** | 3-pin: same S / G / V check as the endstops. |
| — | CR-10 touchscreen | *(nothing)* | Won't work with this board. Use Fluidd in a browser. |
| — | Old CR-10 board | *(nothing)* | Retired. Keep it: if its drivers are socketed, one can become the tilt driver. |
| [ ] | USB cable | Robin Nano USB port → `5axis` host | |

## First power-up (motors still unplugged)

1. [ ] Unplug **all four motors** from the board for the first power-on.
2. [ ] Power on. Look and smell for anything getting hot or smoking; if so, switch off at once.
3. [ ] Load the full config (Claude will give you the commands).
4. [ ] Temperatures read room temperature (about 20–25 °C) on both the hotend and the bed.
5. [ ] `QUERY_ENDSTOPS`: X and Y read "open", then "TRIGGERED" while you hold each switch.
6. [ ] `QUERY_PROBE`: "open" untouched, "TRIGGERED" with the plunger pressed.
7. [ ] Power **off**, plug in the motors, power on, then jog each axis a few mm to check direction.

**Done 2026-11-29:** the owner spliced ribbon pin 10 into the tilt switch's C (ground) wire before the Z+
plug, so it lands on Z+ G. Original note: ribbon pin 10 was planned for Z+ G. Pin 10 carries the always-on hotend fan's return
current, so if the new tilt-switch cable takes the Z+ plug, land pin 10 on another board GND (or share the
Z+ G crimp). Don't leave it loose: the fan current would then return on pin 12 / 3, the thermistor and
X-endstop ground.
