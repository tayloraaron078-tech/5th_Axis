# CR-10S Pro tilt-head build: session notes

Last updated: 2026-11-24 (session 2: review fixes in `printer.cfg` draft 2, cannibalize both printers). Plan doc: "CR-10S Pro tilt-head conversion plan" (Claude doc).
Config draft in this folder: `printer.cfg`. Don't confuse it with the old backup `printer.cfg` one folder up.

## Where we stopped

- Ubuntu Server installed and Klipper installed on the new host (2026-11-24). Klipper c9559fa0 (2026-11-20) has GCODE_AXIS; HOME_TILT unregister-first fix confirmed needed.
- **Robin Nano connected to Klipper over USB (2026-11-25)**, still in the Q5. Serial
  `/dev/serial/by-id/usb-1a86_USB_Serial-if00-port0`. Needed a reflash with the **32KiB** bootloader (48KiB
  didn't run). Host is on `connection_test.cfg`; the old config is in `printer.cfg.bak`.
- Next: move the board to the CR-10 and rewire (steps 4–5 below). Nothing rewired yet.
- Q5 and CR-10 both partly torn down. The thermistors are out of both.

## Decisions made

| Topic | Decision |
|---|---|
| Extra axis | One tilt axis (B). Pivot parallel to Y, swinging left/right. About ±60° usable for printing. |
| Reversibility | **Not a goal (changed 2026-11-24).** Neither printer needs to go back to stock. Both are parts donors: cut, drill and strip whatever helps. **Buy as little as possible.** |
| Hotend on the tilt cradle | **Owner-built long, skinny hotend (changed 2026-11-24)** for tilt clearance. May reuse X1E parts (several spares). Bowden fed. The extruder is fixed on the plate. |
| Extruder | Q5 Bowden extruder on the fixed adapter plate, short PTFE to the hotend. |
| Tilt drive | **Direct drive (changed 2026-11-24).** Q5 NEMA17 shaft is the pivot; no belt. `rotation_distance: 360` so B reads in degrees. Yoke cradle: motor shaft on one side, a donor 625 bearing on an M5 bolt on the other. Q5 20T pulley used as the shaft hub (set screw on the flat), cradle clamps around it. Balance the cradle on the pivot. |
| Controller | **One-board plan:** the Q5's MKS Robin Nano V1.3 runs the whole printer plus tilt. The CR-10's ATmega2560 retires (hard to reflash, the bootloader seems gone). |
| Bed | Already on an external MOSFET (the original burned up). The board only drives its signal, so the Robin Nano is fine. |
| Probe | **FLSUN Q5 microswitch probe** (contact switch, LED lights when pressed) replaces the CR-10 inductive sensor. Same Z- port as on the Q5. Mounts on the tilt cradle. The head **tilts to deploy it** (probe swings below the nozzle at the deploy angle). |
| Host | New Ubuntu Server with Klipper (fresh, so it has the May 2025+ extra-axis support). |

## Hardware facts confirmed

- **Q5 board:** MKS Robin Nano **V1.3**, **STM32F407VET6**. Same pin map as V1.2 (Marlin `pins_MKS_ROBIN_NANO_common.h`).
- **Drivers:** socketed. 3 white TMC2208-style (V2.0) + 1 green **A4988** with a VREF pot (identified 2026-11-25; keep it off Z, and it turns the opposite way to the TMC2208s for the same dir_pin). **5th socket (E1) empty.**
- **Q5 endstop ports in use:** X, Y, Z-, Z+. The probe (white wire) is on **Z- = PA11**.
- **CR-10 old config:** stock hotend and bed thermistors are `EPCOS 100K B57560G104F`. FTDI serial `usb-FTDI_FT232R_USB_UART_AK06Y4FN-if00-port0`, `restart_method: arduino`.
- **X1E hotend:** NTC thermistor (per Bambu's X1E FAQ). The curve is not published. Max 320°C, length 47.3 mm.

## Harvest first, buy last

Direct-drive tilt: no belt or big pulley at all.

| Need | Take it from |
|---|---|
| Shaft hub | A Q5 tower motor 20T pulley (set screw on the shaft flat; cradle clamps around the teeth) |
| Outboard pivot bearing + axle | One 625 bearing on an M5 bolt from a Q5 carriage wheel / idler, or a CR-10 V-wheel |
| Tilt endstop | A spare Q5 tower endstop switch (Z+ port) |
| Hotend fan, part fan, ducting | Q5 effector fans (24 V) or the CR-10 head fans |
| Wiring, connectors, PTFE, couplers | Both printers' harnesses and Bowden tube |
| Screws, nuts, T-nuts | Both frames |
| Reference thermistor for X1E calibration | Micro Swiss block + CR-10 EPCOS thermistor (free to use now, no revert needed) |
| Mounting plates | Q5 effector / CR-10 carriage plate (drill as needed) |

**Probably still need to buy (cheap):**
- [ ] 1 × **TMC2208 StepStick, standalone** for E1 (tilt). **Must buy:** the CR-10 board's drivers are soldered on, not socketed (seen in owner's photo 2026-11-25).
- [ ] A spare only if the green A4988 turns out unusable.

## Next steps, in order

1. **Finish the Ubuntu install.** Install with KIAUH: Klipper, Moonraker, Fluidd (yes to fluidd-config), moonraker-timelapse, Crowsnest (if using the camera).
2. **Move the old config over** (from `\\192.168.1.173\media\Transfer` or this folder):
   - Copy: `macros.cfg`, `variables.cfg`, `TEST_SPEED.cfg` (it's only in `20251121-221329/config/`).
   - Don't copy: `fluidd.cfg`, `timelapse.cfg` (the installers create them).
   - `moonraker.conf`: use the fresh one, then paste back in `[timelapse]` and `[update_manager timelapse]`.
   - Use **this folder's** `printer.cfg` (Robin Nano version), not the old one.
   - The mount commands for the share are in the chat; it uses `cifs-utils`.
3. **Build the Robin Nano firmware** on the new host:
   - `make menuconfig`: extra low-level options ON, STM32, **STM32F407**, **32KiB bootloader** (not 48KiB — that one never runs on this V1.3, verified 2026-11-25), **8 MHz crystal**, **Serial on USART3 PB11/PB10**, 250000 baud.
   - `make`, then copy `out/klipper.bin` to the SD card **renamed `Robin_nano35.bin`**. V1.3 users report the `update_mks_robin.py` script breaks it, so plain copy and rename.
   - Power on with the SD card in. It flashed if the file got renamed to `.CUR`.
4. **Connect and check, motors unplugged:** `ls /dev/serial/by-id/` (expect a CH340 `usb-1a86_...`). Put it in `[mcu] serial:`. Then:
   - Temps read room temperature.
   - `QUERY_ENDSTOPS` and `QUERY_PROBE` flip correctly. The probe should be "open" untouched and "TRIGGERED" when pressed. Flip `!` if backwards.
5. **Rewire the CR-10 to the Robin Nano** (map in the plan doc and in `printer.cfg` comments). Check each motor's direction with short jogs. Flip `dir_pin` `!` as needed.
6. **Calibrate the hotend thermistor** if it's the X1E one or any unknown curve (method below). Skip if the new hotend uses a known thermistor.
7. **Measure for the cradle design and send to Claude:**
   - Q5 motor label and body length
   - Long hotend: mounting hole spacing, heat sink top to nozzle tip height, **nozzle stick-out below the heater block, and distance from nozzle axis to the block's widest edge** (sets max tilt)
   - CR-10 carriage plate photo with a ruler across the holes
   - Probe bracket dimensions (L-shaped, about 32 × 24 × 24 mm)
8. Design and print plate, yoke and cradle (ASA/PETG). Then follow the bring-up phases in the plan doc.

## X1E thermistor calibration (no thermocouple needed)

PID tuning can't fix a wrong curve. It just holds a wrong temperature steadily.

**Reference-thermistor method (preferred):**
1. CR-10 thermistor back in the Micro Swiss block. Its curve is known (`EPCOS 100K B57560G104F`).
2. X1E thermistor taped against the same heater block with thermal grease, sock over it.
3. Meter on the X1E thermistor leads. Set 100 / 150 / 200 / 250°C in Klipper, wait about 3 min each, read the resistance.
4. Also record the cold resistance plus room temperature.
5. Fill in `[thermistor x1e]` in `printer.cfg` (25 / 150 / 250 points), set `sensor_type: x1e`.
6. Cross-check: 63/37 solder melts at 183°C (SAC305 at about 217°C).
7. Then `PID_CALIBRATE HEATER=extruder TARGET=240`.

Note: the reference method needs a working heater and Klipper on the Micro Swiss. Since nothing goes back to stock, just run the Micro Swiss heater block loose on the bench from the new board (HE0 + TH1).

## Things to verify / open questions

- CR-10 board drivers: soldered on (answered 2026-11-25), so buy the tilt driver. Its X/E/head wiring runs through a ribbon cable to a daughter board on the head; Y, Z motors and bed/power go to the board directly.
- Green driver is an A4988, in the **E0** socket (extruder) (answered 2026-11-25). Fine there; extruder direction may need flipping.
- Q5 motor size: full NEMA17 or short body? Direct drive needs only ~0.03 Nm for a 150 g cradle 20 mm off-axis, so either should hold; balance the cradle anyway.
- Both PSUs 24 V? (Only matters if running two.)
- Long-hotend heater: measure the cold resistance. Watts = 24² ÷ Ω (about 12 Ω means about 48 W).
- Does Klipper accept the probe's tilt move (`activate_gcode: G1 B-70`) during Z homing? If not, deploy manually before `G28 Z`.
- How Klipper scales F when B moves together with X/Z.
- Pivot-to-nozzle length L (needed for the tool-length compensation post-processor).
- Probe deploy angle and probe offsets (measure after the cradle is built).

## Tilt clearance (why the long hotend)

The heater block corner swings down toward the print as the head tilts. Max tilt before it touches the
surface at nozzle level ≈ atan(stick-out ÷ axis-to-edge). Stock hotend (~4 mm stick-out, ~8 mm half-width)
gives ~27°. For ±60° you need stick-out ≥ 1.73 × the half-width (e.g. ≥ 14 mm below a 16 mm-wide block),
counting the sock, fan duct and probe too.

## Build order

1. Normal printing at B = 0. 2. Hand-written tilt tests (real clearance, L, compensation).
3. Slicing: post-processor that splits B moves into short segments, then a 4-axis / non-planar source.

## Key formulas

- Tilt `rotation_distance` = 360 (direct drive). Resolution 0.11°/microstep at 16×; ±0.1° microstep error ≈ ±0.05 mm at L = 30 mm.
- Tool length compensation (B positive = tip toward +X, Z calibrated at B=0):
  `X = Xt − L·sin(B)`, `Z = Zt − L·(1 − cos B)`
  Example: L = 30 mm at B = 45° gives X −21.2 mm, Z −8.8 mm.
