# CR-10S Pro 30-pin ribbon → Robin Nano breakout map

**Source:** community KiCad netlist for a CR-10S Pro ribbon breakout board (SkullKill/cr-10s-pro-mods,
`RibbonCable_MB_BreakdownBoard.net`, 2019, master branch). It is **not** Creality documentation, and
**pin 1's position on your cable isn't stated anywhere**. Confirm with a multimeter (section 2) before
anything gets power.

**MAP FINAL 2026-11-25: every pin measured on this printer.** **Orientation confirmed 2026-11-25:** the X motor coils measured on pins 21+22 and 23+24 (3.5 Ω each), exactly
where the map puts them, so the pin numbers below are the right way round. Extruder coils, thermistor and
heater also verified the same day. Still to check: X endstop, probe pins and fan polarity.

Pins count the standard IDC way: the 2 × 15 plug, pin 1 marked by a small ▲ on the plug, odd pins on one
row and even pins on the other. Rainbow ribbon usually follows the resistor colour code from pin 1
(brown, red, orange, yellow, green, blue, violet, grey, white, black, then repeat), but check that.

## 1. Pin map

| Ribbon pin(s) | What it is on YOUR gantry board (measured 2026-11-25) | Robin Nano port | Notes |
|---|---|---|---|
| 1 | Spare: reaches only its solder point on the back of the gantry header | *(unused)* | **Changed 2026-11-26:** the Q5 probe has 3 wires (red V, white S, black G, plus an LED), so it gets **its own 3-wire cable** straight to Z- instead. Pin 1 stays spare. |
| 2, 4 | 5 V (netlist) | **Leave unconnected** | The Robin Nano's chip runs at 3.3 V; leaving 5 V off means nothing on the gantry board can push 5 V into its inputs. |
| 3 | **GND** (beeps to the sensor port's middle pin, with 10 and 12) | Spare ground | The netlist called this the filament sensor; not on this board. |
| 5 | Hotend thermistor | **TH1** (one leg) | Other leg = GND (pin 12). Verified: 107 kΩ at room temp. |
| 6 | Spare: only its header solder point | **Z+ S** (tilt endstop signal) | Solder a wire to pin 6's point. Verified: open to 12 and to 2. |
| 7, 9 | **Fan + (24 V), shared by both fans**, tied on the gantry board | 7 → **FAN +** | Verified. Pin 9 can stay unconnected (same wire as 7). |
| 8 | Part-cooling fan − (K-FAN plug, blue) | **FAN −** | Verified. Klipper switches this fan. |
| 10 | Hotend fan − (FAN plug, black). **Appears tied to GND** (beeps to the sensor port's middle pin with 3 and 12) | **Any GND** | So the hotend fan runs **always on** whenever the printer has power, like stock. Don't wire it to HE1. Verified: 10 to 12 reads 0–0.7 Ω (= connected). |
| 11 | X endstop signal | **X- S** | Verified: opens and closes to pin 12. |
| 12 | **GND** (common) | G pins of X-, Z-, Z+, TH1 | One wire out, spliced to each plug's ground. |
| 13–16 | Go to the gantry board's **E2** motor plug (unused) | **E1-MOT** (tilt motor) | **The tilt motor plugs into E2. No new cable.** Find its coil pairs with the meter once it's connected. |
| 17–20 | Extruder motor | **E0-MOT** | Verified: coils 17+18 and 19+20. Wire in order 17, 18, 19, 20. |
| 21–24 | X motor | **X-MOT** | Verified: coils 21+22 and 23+24. Wire in order 21, 22, 23, 24. |
| 25, 26, 27 | Heater − | **HE0 −** | All three together. Verified: 19 Ω to pin 28 (≈ 30 W at 24 V). |
| 28, 29, 30 | **24 V**: heater + and also the sensor port's right pin | **HE0 +** | All three together. |

**Old bed-sensor port (3-pin) on the gantry board:** left pin = nothing (no trace), middle = GND, right =
**24 V**. **Never plug the Q5 probe or any 3.3/5 V part into it.** The old inductive sensor is retired; leave
the port empty.

## 2. Check it with a multimeter first (everything powered off)

Unplug the ribbon from the **old board only**. Leave the gantry end plugged in with the X and extruder motors
connected. Probe into the holes of the ribbon's loose plug; a sewing pin or thin wire helps.

1. **Count the wires: there must be 30.** If not, stop and send me a photo.
2. **Motor coils (orientation check):** set the meter to ohms.
   - Pins **21–24** should form **two pairs** of a few ohms each (1–4 Ω): one coil each. Write down the pairs.
   - Pins **17–20**: the same, for the extruder.
   - If you find those pairs on pins **7–10 and 11–14** instead, the plug is the other way round. Then every pin
     number above is flipped (pin *n* is really pin 31 − *n*).
3. **Heater wires:** pins 25, 26, 27 read about 0 Ω to each other; so do 28, 29, 30.
4. **X endstop:** pin 11 to pin 12 changes (open ↔ short) when you press the X switch by hand.
Checks 1–4 done 2026-11-25. The rest use the meter's **continuity beep**, with one probe in the ribbon's
loose plug and the other touching the metal of a gantry-board plug. No photo of the board is needed.

5. **Check A — fan polarity** (fans stay plugged in). Push a probe tip into the back of each fan plug, beside
   its **red** wire, and find which ribbon pin beeps: 7, 8, 9 or 10. That pin is the fan's **+**. Also note which
   fan it is (heat-sink fan or part-cooling fan).
6. **Check B — sensor port.** Unplug the old bed sensor from the gantry board. Touch each of that port's metal
   pins in turn and find which of ribbon pins 13–16 beeps. Write it down as "port pin 1 → ribbon pin __" and so
   on, counting port pins from one end.
7. **Check C — tilt-endstop route.** Find which gantry-board plug (if any) ribbon pin **1** beeps to, and the
   same for pin **6** (probably the PT100 plug). With nothing plugged into those plugs, pins 1 and 6 should read
   **open** to pin 12. If either shows a resistance, tell me the value.

Results of A–C (2026-11-25): fans mapped (see table); 13–16 don't reach the sensor port; 1 and 6 reach no
plug, only their solder points on the back of the ribbon header.

Check D done 2026-11-25 (sensor port: left none, middle GND, right 24 V; 13–16 → E2). See the table.

9. **Check E — last one.** Meter on **ohms** (not beep):
   - Pin **1** to pin 12, pin **1** to pin 2, pin **6** to pin 12, pin **6** to pin 2. All four should read
     **open** (OL). Any number means something on the gantry board touches that wire, so tell me the value.
   - Pin **10** to pin **12**: should read about **0 Ω** (confirms the hotend fan's − is ground).

## Plug order on the Robin Nano (2026-11-25)

- **Motors (4-pin plugs):** each coil pair must sit side by side. Plug pins 1→4: X = 21, 22, 23, 24;
  extruder = 17, 18, 19, 20; tilt = 13, 14, 15, 16 (**tilt pairs not measured yet**: once the tilt motor is
  plugged into E2, check that 13+14 and 15+16 read a few ohms; if the pairs are 13+15 and 14+16, swap 14 and 15).
  Which end of the plug counts as pin 1 doesn't matter: reversing it only reverses direction, fixed in the config.
- **Part fan:** pin 7 → FAN **+**, pin 8 → FAN **−** (polarity matters).
- **Heater:** 25–27 to one HE0 terminal, 28–30 to the other. Polarity doesn't matter.
- **Thermistor:** TH1 is a 2-pin plug. **Direction matters here** (corrected 2026-11-26): pin 12 → TH1's **GND** pin,
  pin 5 → TH1's **signal** pin. Pin 12 is also grounded at the gantry board (through 3 and 10 to the board), so
  if it lands on the signal pin, the signal is shorted to ground and Klipper reads ~480 °C. Find TH1's GND pin
  with the meter: it beeps to the board's power-input − terminal; the other pin is the signal.
- **Grounds:** pins 3, 10 and 12 are all the same ground at the gantry board, and every G on the Robin Nano is
  one ground inside the board. So no splicing: pin 12 → TH1 GND, pin 3 → X- G, pin 10 → **Z+ G** (changed
  2026-11-26: Z- G now takes the probe cable's black wire). Pin 10 still matters: it carries the always-on hotend
  fan's return current, so it keeps that current off the thermistor's ground.
- **Heater re-check 2026-11-25:** 25–27 beep together, 28–30 beep together, 17 Ω across (was 19; normal meter
  variation, ≈ 34 W at 24 V).
- **Endstops:** signal pin (11 or 6) → the port's **S**. Nothing from the ribbon on **V**.
- **Probe (own cable, not the ribbon):** red → **Z- V**, white → **Z- S**, black → **Z- G**. Use flexible stranded wire,
  follow the existing head cable and ribbon with zip ties, and leave a slack loop where the head and gantry move.

## 3. Building the breakout

Cheapest, nothing to buy: **cut** the plug off the mainboard end of the ribbon (leave some slack). Split the
conductors apart, then solder or crimp them onto Robin Nano-style plugs (harvest plugs from the Q5 harness).
Heat-shrink every joint. For the heater, twist each group of three together first.

Neater, about $2: a **2 × 15 male pin header** (2.54 mm). Plug the existing ribbon plug onto it and solder
wires to the header pins. The ribbon stays intact and you can go back.
