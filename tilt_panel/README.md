# Tilt (B) and turntable (C) panel for Fluidd

Shows the tilt head's B angle **live** in Fluidd, about 4 times a second, during prints too. It also controls
B: jog ±0.1/1/5/15°, go to an angle, home, and set the current angle as 0. All moves are safe by default.

| Moving to 60° (live 24.49, commanded 60) | During a print (read-only, live trails the queue) |
|---|---|
| ![moving](docs/panel_moving.jpg) | ![printing](docs/panel_printing.jpg) |

*(Screenshots from the mock Moonraker in `tests/`, at the size of a Fluidd camera card.)*

**Turntable (C), added 2026-12-23.** The same card now shows B and C side by side (stacked when narrow; `/tilt/?axis=C` shows
one). C uses the same checks through the `TABLE_*` macros below. It needs `[manual_stepper turntable]`, `_TABLE_STATE` and
`HOME_TABLE` from `../tilt_head_build/printer_octopus.cfg`. C is not wrapped at 360: 370 = one turn + 10.

**Big view: `http://<printer>/tilt/view.html`** (link at the top of the card). A full window with every MJPEG camera from Fluidd's
list, both axis panels, the camera Wide / Close-up buttons and an emergency stop (it has no confirmation). Click a camera to show only that one.

## How it works, and why this way

**No Klipper module and no Klipper/Fluidd changes.** Checked against Klipper's current source (2026-12-11): once
`HOME_TILT` runs `MANUAL_STEPPER STEPPER=tilt GCODE_AXIS=B`, stock Klipper already reports B. It reports it in:

| Status field | What it is |
|---|---|
| `gcode_move.axis_map['B']` | index `i` of B (4 on this printer) |
| `motion_report.live_position[i]` | **live** B: where the motor is right now (Fluidd's live X/Y/Z come from the same field) |
| `toolhead.position[i]` | commanded B: the end of the move queue, up to ~1 s ahead during a print |
| `gcode_move.gcode_position[i]` | G-code B |

`motion_report` finds manual-stepper move queues by name, which is why live B works. `manual_stepper` itself has
**no** `get_status`, and Fluidd draws only X/Y/Z. So the job is a UI, not a Klipper extension:

- **`klipper/tilt_panel.cfg`**: macros `TILT_JOG`, `TILT_MOVE`, `TILT_HOME`, `TILT_SET_ZERO` and `TILT_STATUS`.
  All the safety checks are here, on the host. A browser can't bypass them, and they work from the console too.
- **`web/`**: a small static page (three files, no build, no libraries). It subscribes to the fields above over
  Moonraker's websocket and sends the macros with `printer.gcode.script`.
- **nginx** serves the page at `http://<printer>/tilt/`, from the same server and origin as Fluidd. It uses Fluidd's
  `/websocket` proxy with the same access rules. Fluidd shows the page in its **camera card** (camera type
  "iframe"; still supported in Fluidd as of 2026-12-10).

Options considered:

- **A Klipper extras module** (`klippy/extras/tilt_status.py`): not needed, because stock status already has commanded
  and live B. A module would add a file inside `~/klipper`. Moonraker then marks the Klipper repo dirty, and an update
  could drop the file.
- **Moonraker file serving**: can't host the page. It serves config files with `Content-Disposition: attachment`,
  so an iframe would download the page instead of showing it.
- **Fluidd fork**: you would rebuild and re-merge it on every Fluidd release, and lose Fluidd's one-click updates.
  Not worth it.
- **`SET_DISPLAY_TEXT` fallback** (`klipper/tilt_display_fallback.cfg`, optional): shows "B 12.3 deg" in Fluidd's
  status line once a second. Read-only, and it overwrites M117 messages from print files.
- **"Klipper for CNC"** (naikymen's fork): replaces Klipper's toolhead to add axes. Its only UI feature prints status
  to the console. Mainline Klipper now has extra G-code axes, so there is nothing to borrow.

**Surviving updates:** Klipper, Moonraker and Fluidd files are not touched. Your config folder holds only a
symlink, and the nginx site gets a single `include` line. Fluidd updates replace `~/fluidd`, not the nginx site. A
KIAUH *reinstall* of Fluidd rewrites the site file: run `bash install.sh` again.

## What the panel shows

- **Large number:** live B. **cmd:** commanded B (a dashed ghost line on the gauge). **Z:** commanded Z.
  "moving" appears while live ≠ commanded.
- Chips: **Homed / Not homed / Homing...** (from `_TILT_STATE.homed`, and B must be registered as an axis), and the
  print state.
- The dot is green when Moonraker is connected and Klipper is ready. The panel reconnects by itself after a
  Klipper/Moonraker restart.
- While B is not registered (before homing, and during `HOME_TILT`) the angle shows `--`: Klipper has no B to report.

## Safety rules (enforced in `_TILT_PANEL_GUARD`)

| Rule | Override |
|---|---|
| Nothing moves while a print is **printing or paused**. Reading the angle and `TILT_STATUS` still work. | none |
| Jog / Go / Set 0 need B homed (`_TILT_STATE.homed`) and registered as G-code axis B | Home first |
| Moves and homing are refused when Z is not homed, or commanded Z < `safe_z` (10) | `FORCE=1` (the panel's Force box; appears only when needed) |
| Targets outside `min_b..max_b` (−90..90) are refused; single jogs are capped at `max_jog` (30°) | edit the variables |

`TILT_SET_ZERO` doesn't move anything, so it skips the Z check.

## Install (on the Klipper host, by you)

Needs only what's already there: bash, git, nginx (from KIAUH), sudo. **No new packages.**

1. Put this folder on the host. Either clone the repo (this also enables the update_manager entry below):
   ```
   cd ~ && git clone https://github.com/tayloraaron078-tech/5th_Axis.git
   ```
   or copy the `tilt_panel/` folder anywhere under your home folder.
2. Run the installer:
   ```
   bash ~/5th_Axis/tilt_panel/install.sh
   ```
   It links `~/printer_data/config/tilt_panel.cfg` to `klipper/tilt_panel.cfg` and writes
   `/etc/nginx/snippets/tilt_panel.conf`. It also adds one line to `/etc/nginx/sites-available/fluidd`, before
   `location / {`:
   ```
       include /etc/nginx/snippets/tilt_panel.conf;  # tilt_panel
   ```
   It makes a backup of the site file, runs `nginx -t`, and reloads nginx only if the test passes. If it fails,
   everything is put back. It never edits `printer.cfg` or `moonraker.conf`.
3. Add to **printer.cfg** (after the tilt section), then `FIRMWARE_RESTART`:
   ```
   [include tilt_panel.cfg]
   ```
4. Add to **moonraker.conf**, then restart Moonraker:
   ```
   [webcam tilt_panel]
   service: iframe
   stream_url: /tilt/
   aspect_ratio: 4:3
   icon: mdiAngleAcute
   ```
   The Cameras card in Fluidd gets a "tilt_panel" entry. With several cameras, pick it in the card's camera menu,
   or open `http://<printer>/tilt/` in its own tab or window.
5. Optional (only if you cloned the repo), also in **moonraker.conf**:
   ```
   [update_manager tilt_panel]
   type: git_repo
   path: ~/5th_Axis
   origin: https://github.com/tayloraaron078-tech/5th_Axis.git
   primary_branch: main
   is_system_service: False
   managed_services: klipper
   ```
   Updates then show in Fluidd's Software Updates. Klipper restarts after an update, and Moonraker won't update
   during a print. Don't edit `tilt_panel.cfg` in Fluidd if you use this: the edit lands in the clone and makes it
   "dirty". Change settings with `SET_GCODE_VARIABLE` or a copy (see below).

**Uninstall:** remove the `[include tilt_panel.cfg]` line (FIRMWARE_RESTART) and the `[webcam tilt_panel]` /
`[update_manager tilt_panel]` sections, then run `bash uninstall.sh`. The script refuses to run while printer.cfg still
includes the file, because Klipper would not start.

## Settings

Variables in `[gcode_macro _TILT_PANEL]` (`klipper/tilt_panel.cfg`): `stepper` ('tilt'), `axis` ('B'),
`home_macro` ('HOME_TILT'), `safe_z` (10), `min_b`/`max_b` (−90/90), `max_jog` (30), `speed` (20°/s).

- To change one until the next restart: `SET_GCODE_VARIABLE MACRO=_TILT_PANEL VARIABLE=safe_z VALUE=15`.
- To change one permanently: edit the file. If you use update_manager, copy it to a plain
  `tilt_panel.cfg` instead of the symlink and include that copy.

`speed` matters: a B-only `G1` is **not** limited by `max_velocity` (Klipper uses the F value as is, limited only
by `[manual_stepper] accel`). That's why panel moves use a fixed, modest speed.

## G-code commands (also usable from the console or macros)

| Command | Does |
|---|---|
| `TILT_STATUS` | prints live, commanded and G-code B, and homed. Always allowed |
| `TILT_JOG DELTA=<deg> [FORCE=1]` | relative move from the commanded B |
| `TILT_MOVE ANGLE=<deg> [FORCE=1]` | absolute move (machine B) |
| `TILT_HOME [FORCE=1]` | runs `HOME_TILT` after the checks |
| `TILT_SET_ZERO` | the current position becomes B = 0 until the next homing. It also prints the `HOME_TILT variable_trip` value that would home to this same zero, so you can make it permanent |
| `TABLE_STATUS`, `TABLE_JOG`, `TABLE_MOVE`, `TABLE_HOME`, `TABLE_SET_ZERO` | the same for the turntable (C). Settings in `_TABLE_PANEL`: limits ±720, jogs up to 90, 30°/s. Past ±720 (after a print), home the table: C starts at 0 again |

Notes found while building this:
- **Klipper ignores `G92 B…`**: its G92 handles only X/Y/Z/E, and `SET_GCODE_OFFSET` is the same. So
  `TILT_SET_ZERO` re-zeroes the stepper instead (unregister axis → `SET_POSITION=0` → register again). G-code
  files can't rely on `G92 B0` either.
- **Re-registering B** (`HOME_TILT`, `TILT_SET_ZERO`) resets any G-code offset on B.

## Testing (off the printer)

All tests run on any PC with Python 3.10+ and Node 18+. They need a **separate** Klipper clone (`KLIPPER_SRC`):
never point them at the printer's `~/klipper`. Test-only packages: `jinja2` (Klipper already uses it) and
`websockets` (for the mock), installed in a throwaway venv.

```
git clone --depth 1 https://github.com/Klipper3d/klipper.git /tmp/klipper-src
python3 -m venv /tmp/tp-venv && /tmp/tp-venv/bin/pip install jinja2 websockets
export KLIPPER_SRC=/tmp/klipper-src
/tmp/tp-venv/bin/python tests/test_tilt_panel_macros.py     # 38 macro tests
/tmp/tp-venv/bin/python tests/test_mock_moonraker.py        # 5 end-to-end websocket tests (~1 min)
node --test tests/tilt_logic.test.js                        # 14 panel-logic tests
bash tests/test_install.sh                                  # install/uninstall in a sandbox
```

- `tests/klipper_lite.py` loads Klipper's **real** `gcode.py`, `gcode_macro.py` and `gcode_move.py`. So the macros
  are parsed, templated and run exactly as Klipper does it, including G1/G90, SAVE/RESTORE_GCODE_STATE, axis_map
  and error handling. Only the motion hardware is simulated: the toolhead queue, `MANUAL_STEPPER` incl.
  `GCODE_AXIS` and endstop moves, the tilt switch, `motion_report` and `print_stats`.
- The macro tests use **your real `HOME_TILT` / `_TILT_STATE` / M84 / M18** from `../tilt_head_build/printer_octopus.cfg`
  (set `PRINTER_CFG` to test another one; it needs the turntable sections too).
- `tests/mock_moonraker.py` is a mock Moonraker (websocket JSON-RPC + the panel at `/tilt/`) on top of that
  simulator, in real time. Open `http://127.0.0.1:7130/tilt/` and drive the panel. Mock-only commands:
  `MOCK_PRINT [SECONDS=60] [AMPLITUDE=20]` (a print that sweeps B), `MOCK_PRINT STOP=1`, `MOCK_RESTART`.

**Also run on the printer host (2026-12-11), in a throwaway `~/tilt_panel_sim/` folder.** Klipper, `~/printer_data`,
nginx and the services were left untouched.
- The macro tests pass with the host's Python 3.14 + **Jinja2 2.11.3** and **Klipper c9559fa0**, against the
  **live** printer.cfg.
- The install test passes with real Linux symlinks.
- **Real `klippy.py` in batch mode** (with the board's own `klipper.dict`) loads a copy of the live config with
  `tilt_panel.cfg` and `tilt_display_fallback.cfg` included. It runs every macro, gives the expected commanded B
  (19.9 → −20 → Set 0 → 3.0), and emits step commands on PA6. Every refusal message is correct.
- The **real nginx** accepts the snippet inside a copy of the live Fluidd site, and serves `/tilt/` files with the
  right content types. This used a separate test instance on 127.0.0.1.

Not covered yet: the live nginx and Moonraker, a real Fluidd iframe, real step timing and the real switch. See the
checklist below.

## On the real printer: test in this order

Hand on the power switch for the first moves.

1. `bash install.sh`. Expect `nginx -t` OK. Then open `http://<printer>/tilt/`: the page loads with a green dot (Fluidd
   still loads as before).
2. Add `[include tilt_panel.cfg]` and FIRMWARE_RESTART. Klipper starts. `TILT_STATUS` with B unhomed prints
   "not registered". Panel: Not homed, `--`.
3. `G28` (it lifts Z 20 and homes the tilt). Panel: Homed, B 0.00. Check that `TILT_STATUS` live B is 0.000.
4. Jog +0.1, +1, +5, +15, then the negatives. Check that the head moves the expected way (+ = tip toward +X) and
   the gauge matches.
5. Go to 20, then −20. Watch the number count during the move ("moving" shows). Then go to 0.
6. Lower Z below 10 (`G1 Z5`). Jog is refused with the safe-Z message and the Force box appears. Force + jog +1
   works. Raise Z back to 20 or more.
7. `M84`. Panel: Not homed, controls off. Home tilt from the panel (Z must be homed and ≥ 10, or use Force).
8. Set 0 at a small angle (e.g. after a +2 jog). The message gives the trip value. Then `G28` again: B goes back
   to the true homing zero.
9. Print a short 4-axis file (e.g. `armtest`). The angle updates during the print, live trails cmd, and every
   button is disabled.
10. Add `[webcam tilt_panel]` and restart Moonraker. Check the panel inside Fluidd's camera card (and on your phone).
11. Optional: `[update_manager tilt_panel]`. Check that Software Updates lists it as clean, not "dirty".
12. Optional: `tilt_display_fallback.cfg`. Check "B x.x deg" on Fluidd's status card.

## Known limits

- B shows `--` during `HOME_TILT` (B is unregistered while it homes); the chip shows "Homing...".
- If Moonraker requires a login (`force_logins`), the panel can't sign in by itself. Trusted-client access (the
  KIAUH default for a LAN) works.
- The card has no "stop" button: use Fluidd's emergency stop, or the one in the big view.
- "Set 0" lasts until the next homing. Making it permanent means changing `HOME_TILT variable_trip` (the message
  gives the value).
