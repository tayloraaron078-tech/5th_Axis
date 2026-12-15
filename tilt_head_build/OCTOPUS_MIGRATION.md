# Robin Nano V1.3 → BTT Octopus Pro V1.1: migration plan

Planned 2026-12-11. **Nothing bought or wired yet.** Why: the Robin Nano has 5 driver sockets and all are in use
(X, Y, Z, E0, tilt B). A rotary table (C axis) needs a 6th. The Octopus Pro has 8.
**Board changed 2026-12-11 (owner): Octopus Pro V1.1 ($69.99) instead of the plain V1.1.**

Sources: pin names from Klipper's own `config/generic-bigtreetech-octopus-pro-v1.1.cfg` (read on the host, Klipper
c9559fa0). Board facts from BTT's Octopus manual (`BIGTREETECH_Octopus_EN_updated_0719.pdf`, github.com/bigtreetech/
BIGTREETECH-OCTOPUS-V1.0) and global.bttwiki.com/Octopus.html. **The plug pin ORDER (endstops, fans, motors) is only in
BTT's pictures and was not confirmed:** check the silkscreen when the board is here (step 2 of the bring-up).

## 1. Buy list

| Item | Qty | Notes | Price |
|---|---|---|---|
| BIGTREETECH **Octopus Pro V1.1** (STM32H723) | 1 | Check the board says **Pro V1.1** and the chip is **H723**: Pro V1.0 and the plain V1.1 use other pin files, and Klipper warns that the wrong file can switch a heater on | $69.99 (owner 2026-12-11) |
| TMC2209 drivers (BTT or FYSETC, UART-capable) | 5-pack | Run every driver in **UART mode**: Klipper then sets each current in printer.cfg (no more VREF pots). With the 2 BTT TMC2209s we have: X, Y, Z, E, B, C + 1 spare. The three TMC2208s and the A4988 become spares | check (roughly $25–40 a 5-pack) |
| USB-C to USB-A cable (data) | 1 | Host PC → board. The Robin Nano's CH340 USB cable doesn't fit | — |
| Short 24 V leads (18 AWG) + ferrules | few | PSU → the board's three power inputs (logic, motor, bed) | — |

Turntable (designed separately; buy after the design fixes the sizes): metal GT2 pulleys (20T + 60/80T, NOT
printed: printed teeth are the likely cause of the B backlash), a GT2 closed loop, 2 thin bearings (e.g. 6806-2RS),
a small PEI spring-steel sheet + magnetic base. **On hand (owner):** spare Q5 NEMA17 motors (coils on 6-pin socket
pins 1+3 / 4+6: re-pin the cable like the tilt motor's) and 1 microswitch (turntable home).

## 2. Plug map (every plug on the Robin Nano today → Octopus)

All the wires already end in separate plugs on the Nano (the 30-pin ribbon is broken out), so this is a plug-by-plug
move. "Order" = the housing may need re-pinning because the two boards order the pins differently.

| Function | Now on Robin Nano (pin) | Goes to Octopus (pin) | Check |
|---|---|---|---|
| X motor (ribbon 21–24) | X-MOT | **MOTOR0** (step PF13, dir PF12, en !PF14, UART PC4) | Coil pairs must stay paired; direction fixed in config if reversed |
| Y motor | Y-MOT | **MOTOR1** (PG0, PG1, !PF15, UART PD11) | same |
| Z motors (both, in parallel) | Z-MOT (via the stock splitter) | **MOTOR2_1 + MOTOR2_2** (PF11, PG3, !PG5, UART PC6). Both sockets are wired in parallel to driver 2, so each Z motor can plug in directly, no splitter | Both motors must turn the same way (same as now) |
| Extruder (ribbon 17–20) | E0-MOT | **MOTOR4** (PF9, PF10, !PG2, UART PF2) | |
| Tilt B (ribbon 13–16 ← gantry E2) | E1-MOT | **MOTOR5** (PC13, PF0, !PF1, UART PE4) | |
| Turntable C (new) | — | **MOTOR6** (PE2, PE3, !PD4, UART PE1) | |
| spare | — | MOTOR3 (PG4, PC1, **!PA2**, UART PC7): kept for a separate Z2 later; MOTOR7 (PE6, PA14, !PE0, UART PD3) | |
| X endstop (ribbon 11 S, 3 G) | X− `^PA15` | **DIAG0** `^PG6` | **Order** |
| Y endstop | Y− `^PA12` | **DIAG1** `^PG9` | **Order** |
| Z switch (bed edge, C+NC) | PW_DET `^PA2` | **DIAG2** `^PG10` | **Order** |
| Tilt switch (C+NC) | Z+ `^PC4` | **DIAG3** `^PG11` | **Order** |
| Q5 probe (3-wire) | Z− `!PA11` | **DIAG4** `PG12` (same kind of port as now). Alternative: the optocoupled PROBE port, which needs a pull-down and maybe a 4k7 pull-up | **Order + supply voltage** |
| Filament runout | MT_DET `PA4` | **DIAG5** `PG13` | Polarity still never verified |
| Turntable home switch (new) | — | **DIAG6** `PG14` | |
| Hotend heater (ribbon 25–30) | HE0 | **HE0** `PA0` (Pro V1.1; the plain V1.1 is PA2) | Screw terminals, either way round |
| Hotend thermistor (ribbon 5 / 12) | TH1 `PC1` | **T0** `PF4` | 2-pin, either way round, unless one wire is also grounded elsewhere (the old ribbon's was): that wire → GND, or it reads ~480 °C |
| Bed thermistor | TB1 `PC0` | **TB** `PF3` | 2-pin |
| Bed MOSFET signal (external MOSFET) | H-BED `PA0` | **HB** (bed output) `PA1` | Polarity: + to the MOSFET input +. The bed output is fed by the board's BED power input, so that input needs 24 V even though only the MOSFET signal is drawn from it. Keep the external MOSFET |
| Part blower (ribbon 7 + / 8 −) | FAN `PB1` | **FAN0** `PA8` | Fan voltage jumper on **Vin (24 V)**. **Polarity:** early boards have fan + and − printed swapped; check with a meter |
| Hotend fan | (always on via the ribbon, not on the board) | unchanged | |
| 24 V power | power terminals | **all three inputs**: logic (needs > 14.1 V), motor, bed | + red / − black |
| Host USB | CH340 USB | **USB-C** | New serial id: `ls /dev/serial/by-id/` |

Freed by the move: the Nano's USART3 pins, its CH340, its SD flashing. Keep the Robin Nano and its exact config
(`host_printer.cfg` at commit 08591a6) as a working fallback.

## 3. Jumpers on the Octopus

- **Drivers:** the UART jumper pattern under every socket used (BTT manual §3.2). No DIAG (stallguard) jumpers: we
  use real switches, and two of our TMC2209s have their DIAG pins cut anyway.
- **Fans:** FAN0 jumper on Vin. Others unused for now.
- **MCU power jumper (USB power): OFF.** The board runs from the PSU; USB is data only.

## 4. Firmware

`make menuconfig` on the host (`~/klipper`), per Klipper's `generic-bigtreetech-octopus-pro-v1.1.cfg`: enable
low-level options, **STM32H723**, **128KiB bootloader**, **25 MHz crystal**, USB on PA11/PA12. **Read the chip
marking first** (must be H723). Flash: copy `out/klipper.bin` to a microSD as `firmware.bin`, then power on. The
file is renamed `FIRMWARE.CUR` when it has flashed.

## 5. printer.cfg changes

The pins change everywhere. Every other value carries over: rotation distances, homing, `_Z_SWITCH`, HOME_TILT trip,
PIDs (re-run them to be safe), mesh, and `position_endstop`, because the switch is the same. New:
`[tmc2209 …]` sections with `uart_pin` and `run_current`. Starting currents taken from today's VREFs (I_rms ≈
0.71 × VREF):

| Axis | Now | `run_current` |
|---|---|---|
| Z (2 motors on one driver) | 1.56 V → ~1.1 A total | 1.10 |
| Extruder | 0.9 V → ~0.64 A | 0.65 |
| Tilt B | 0.92 V (TMC2208) → ~0.65 A | 0.65 |
| X, Y | not recorded (Q5 TMC2208s) | 0.80 to start; check temperature and skipping |

I'll write the full new printer.cfg once the board is here and the chip is known.

## 6. Bring-up order (board on the bench first, motors unplugged)

1. Power off. Photograph the board (both sides). Read the chip; note the silkscreen order of a DIAG port, a FAN port
   and a MOTOR port.
2. Set the jumpers (§3). Re-pin any housing whose order differs (§2 "Order"). **Never let a C+NC switch's ground
   land on the port's V+ pin:** the closed switch would short V+ to ground.
3. 24 V to the board only, no plugs. Flash. Klipper connects over USB-C.
4. Thermistors in → both read room temperature. Endstops in → QUERY_ENDSTOPS flips for each switch.
5. Heaters: HE0 and the bed MOSFET; check each heats, then re-run PID.
6. Motors one at a time, short jogs; flip `dir_pin` as needed. Tilt: HOME_TILT, then gauge B0 (expect 90.0 as
   before).
7. G28 with the probe off, Z_PAPER_CHECK at 150,150 (expect ~0.00), PROBE baseline, then a planar cube, then
   `armtest.gcode` and the pipe.
