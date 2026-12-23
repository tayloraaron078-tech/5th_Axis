"""klipper_lite: a small Klipper stand-in for testing the tilt panel off the printer.

It loads Klipper's REAL G-code layer from a Klipper checkout:
  klippy/gcode.py               command parsing, mux commands, errors, responses
  klippy/extras/gcode_macro.py  Jinja templates, variables, SET_GCODE_VARIABLE, rename_existing
  klippy/extras/gcode_move.py   G1/G90/G92, SAVE/RESTORE_GCODE_STATE, axis_map, gcode_position
and fakes only what needs hardware:
  toolhead          move queue timing, homed_axes, extra axes (add/remove like Klipper)
  manual_stepper    MANUAL_STEPPER (ENABLE, SET_POSITION, MOVE, STOP_ON_ENDSTOP, GCODE_AXIS)
                    and a physical tilt with an endstop switch
  motion_report     live_position, computed from the queued moves at "now"
  print_stats       state only
The status objects have the same shape as Klipper's get_status().

Klipper source: set KLIPPER_SRC to a Klipper checkout (the folder holding klippy/).
Not the printer's ~/klipper: use a separate clone.
"""
import configparser
import contextlib
import math
import os
import sys
import threading
import time

KLIPPER_SRC = os.environ.get("KLIPPER_SRC")


def _load_klipper():
    if not KLIPPER_SRC:
        raise RuntimeError("Set KLIPPER_SRC to a Klipper checkout (folder containing klippy/)")
    klippy = os.path.join(KLIPPER_SRC, "klippy")
    if not os.path.isfile(os.path.join(klippy, "gcode.py")):
        raise RuntimeError("KLIPPER_SRC=%s has no klippy/gcode.py" % KLIPPER_SRC)
    if klippy not in sys.path:
        sys.path.insert(0, klippy)
    import gcode as kgcode                      # noqa: E402
    from extras import gcode_macro, gcode_move  # noqa: E402
    return kgcode, gcode_macro, gcode_move


kgcode, kgcode_macro, kgcode_move = _load_klipper()


class ConfigError(Exception):
    pass


# ---------------------------------------------------------------- clock / reactor
class Clock:
    """Virtual clock for unit tests, or real time for the mock Moonraker."""
    def __init__(self, realtime=False):
        self.realtime = realtime
        self._t0 = time.monotonic()
        self._virtual = 0.0

    def now(self):
        if self.realtime:
            return time.monotonic() - self._t0
        return self._virtual

    def wait_until(self, t):
        if self.realtime:
            d = t - self.now()
            if d > 0:
                time.sleep(d)
        else:
            self._virtual = max(self._virtual, t)

    def advance(self, dt):
        self.wait_until(self.now() + dt)


class Reactor:
    def __init__(self, clock):
        self.clock = clock
        self._lock = threading.RLock()

    def monotonic(self):
        return self.clock.now()

    def mutex(self):
        return self._lock

    @contextlib.contextmanager
    def assert_no_pause(self):
        yield


# ---------------------------------------------------------------- motion
def trapezoid(dist, v, a):
    """Return (duration, f) where f(t) is the distance covered at time t."""
    dist = abs(dist)
    if dist <= 0.0:
        return 0.0, (lambda t: 0.0)
    if a <= 0:
        a = 1e9
    if dist < v * v / a:            # never reaches cruise speed
        vp = math.sqrt(dist * a)
        ta, tc = vp / a, 0.0
    else:
        vp = v
        ta, tc = v / a, (dist - v * v / a) / v
    total = 2 * ta + tc

    def f(t):
        if t <= 0:
            return 0.0
        if t >= total:
            return dist
        if t < ta:
            return 0.5 * a * t * t
        d_acc = 0.5 * a * ta * ta
        if t < ta + tc:
            return d_acc + vp * (t - ta)
        td = t - ta - tc
        return d_acc + vp * tc + vp * td - 0.5 * a * td * td
    return total, f


class Timeline:
    """Queued moves per named axis ('x','y','z','manual_stepper tilt')."""
    def __init__(self, clock):
        self.clock = clock
        self.queue_end = 0.0
        self.segments = {}        # axis -> list of (t0, t1, p0, p1, f, dist)
        self.rest = {}            # axis -> position before the first segment

    def start_time(self):
        return max(self.queue_end, self.clock.now())

    def add(self, t0, duration, f, dist, moves):
        """moves: {axis: (p0, p1)}; all axes follow the same profile."""
        t1 = t0 + duration
        for axis, (p0, p1) in moves.items():
            self.segments.setdefault(axis, []).append((t0, t1, p0, p1, f, dist))
            del self.segments[axis][:-200]      # keep it small
        self.queue_end = max(self.queue_end, t1)
        return t1

    def set_rest(self, axis, pos):
        """Position jump without motion (SET_POSITION): only valid after the queue drains."""
        self.segments[axis] = []
        self.rest[axis] = pos

    def position(self, axis, t):
        segs = self.segments.get(axis) or []
        pos = self.rest.get(axis, 0.0)
        for (t0, t1, p0, p1, f, dist) in segs:
            if t < t0:
                break
            if t >= t1 or dist <= 0:
                pos = p1
            else:
                pos = p0 + (p1 - p0) * (f(t - t0) / dist)
        return pos


class FakeExtruder:
    def get_name(self):
        return "extruder"

    def get_axis_gcode_id(self):
        return "E"


class Toolhead:
    max_velocity = 300.0
    max_accel = 1000.0

    def __init__(self, printer):
        self.printer = printer
        self.Coord = kgcode.Coord
        self.commanded_pos = [0.0, 0.0, 0.0, 0.0]
        self.extra_axes = [FakeExtruder()]
        self.homed_axes = ""
        gcode = printer.lookup_object("gcode")
        gcode.register_command("M400", self.cmd_M400)
        gcode.register_command("G4", self.cmd_G4)

    # Klipper toolhead API used by gcode_move / manual_stepper
    def get_position(self):
        return list(self.commanded_pos)

    def set_position(self, newpos, homing_axes=""):
        self.commanded_pos[:len(newpos)] = newpos
        for i, name in enumerate("xyz"):
            self.printer.timeline.set_rest(name, self.commanded_pos[i])
        self.homed_axes = "".join(sorted(set(self.homed_axes + homing_axes)))
        self.printer.send_event("toolhead:set_position")

    def get_extra_axes(self):
        return [None, None, None] + self.extra_axes

    def add_extra_axis(self, ea, axis_pos):
        self.extra_axes.append(ea)
        self.commanded_pos.append(axis_pos)
        self.printer.send_event("toolhead:update_extra_axes")

    def remove_extra_axis(self, ea):
        if ea not in self.extra_axes:
            return
        idx = self.extra_axes.index(ea) + 3
        self.commanded_pos.pop(idx)
        self.extra_axes.pop(idx - 3)
        self.printer.send_event("toolhead:update_extra_axes")

    def move(self, newpos, speed):
        start = self.commanded_pos
        axes_d = [e - s for s, e in zip(start, newpos)]
        xyz_d = math.sqrt(sum(d * d for d in axes_d[:3]))
        if xyz_d > 1e-9:
            dist, v, a = xyz_d, min(speed, self.max_velocity), self.max_accel
        else:
            dist = max([abs(d) for d in axes_d[3:]] or [0.0])
            v, a = speed, 1e9
        moves = {}
        for i, name in enumerate("xyz"):
            if axes_d[i]:
                moves[name] = (start[i], newpos[i])
        for idx in range(4, len(newpos)):
            ea = self.extra_axes[idx - 3]
            ea.check_move(newpos[idx])
            if axes_d[idx]:
                ratio = abs(axes_d[idx]) / dist if dist else 1.0
                if ea.accel and xyz_d <= 1e-9:
                    a = min(a, ea.accel / ratio)
                moves[ea.get_name()] = (start[idx], newpos[idx])
        if dist <= 0:
            self.commanded_pos = list(newpos)
            return
        duration, f = trapezoid(dist, v, a)
        tl = self.printer.timeline
        tl.add(tl.start_time(), duration, f, dist, moves)
        self.commanded_pos = list(newpos)
        for idx in range(4, len(newpos)):
            self.extra_axes[idx - 3].commanded_pos = newpos[idx]

    def wait_moves(self):
        self.printer.clock.wait_until(self.printer.timeline.queue_end)

    def dwell(self, delay):
        tl = self.printer.timeline
        tl.queue_end = tl.start_time() + max(0.0, delay)

    def flush_step_generation(self):
        pass

    def cmd_M400(self, gcmd):
        self.wait_moves()

    def cmd_G4(self, gcmd):
        self.dwell(gcmd.get_float("P", 0.0, minval=0.0) / 1000.0)

    def motors_off(self):
        self.homed_axes = ""

    def get_status(self, eventtime):
        return {
            "homed_axes": self.homed_axes,
            "position": self.Coord(self.commanded_pos),
            "extra_axes": {ea.get_name(): i + 3 for i, ea in enumerate(self.extra_axes)},
            "print_time": self.printer.timeline.queue_end,
            "estimated_print_time": self.printer.clock.now(),
            "max_velocity": self.max_velocity,
            "max_accel": self.max_accel,
        }


class ManualStepper:
    """MANUAL_STEPPER for one stepper, with a physical tilt and endstop switch.

    physical angle = coordinate + offset. SET_POSITION changes the offset (the
    motor does not move). The switch is pressed while physical <= switch_at, and
    releases above switch_at + hysteresis. switch_at = -91.55 means a correct
    HOME_TILT (trip -91.55) makes B 0 truly vertical.
    """
    def __init__(self, printer, name, velocity, accel, switch_at=-91.55,
                 hysteresis=0.3, start_physical=0.0, hard_stop=-96.0):
        self.printer = printer
        self.name = "manual_stepper " + name
        self.short = name
        self.velocity = velocity
        self.accel = accel
        self.commanded_pos = 0.0
        self.offset = start_physical
        self.switch_at = switch_at
        self.hysteresis = hysteresis
        self.hard_stop = hard_stop
        self.enabled = False
        self.axis_gcode_id = None
        self.pos_min = self.pos_max = None
        self.printer.timeline.set_rest(self.name, 0.0)
        gcode = printer.lookup_object("gcode")
        gcode.register_mux_command("MANUAL_STEPPER", "STEPPER", name,
                                   self.cmd_MANUAL_STEPPER)

    def get_name(self):
        return self.name

    def get_axis_gcode_id(self):
        return self.axis_gcode_id

    def physical(self):
        return self.commanded_pos + self.offset

    def switch_pressed(self, physical):
        return physical <= self.switch_at

    def check_move(self, pos):
        if ((self.pos_min is not None and pos < self.pos_min)
                or (self.pos_max is not None and pos > self.pos_max)):
            raise self.printer.command_error("Move out of range")
        if pos + self.offset < self.hard_stop:
            raise AssertionError("tilt driven into the hard stop at physical %.2f"
                                 % (pos + self.offset))

    def _queue(self, target, speed):
        tl = self.printer.timeline
        dist = abs(target - self.commanded_pos)
        duration, f = trapezoid(dist, speed, self.accel or 1e9)
        tl.add(tl.start_time(), duration, f, dist,
               {self.name: (self.commanded_pos, target)})
        self.commanded_pos = target

    def cmd_MANUAL_STEPPER(self, gcmd):
        gcode = self.printer.lookup_object("gcode")
        toolhead = self.printer.lookup_object("toolhead")
        gaxis = gcmd.get("GCODE_AXIS", None)
        if gaxis is not None:
            gaxis = gaxis.upper()
            if self.axis_gcode_id is not None:
                if gaxis:
                    raise gcmd.error("Must unregister axis first")
                toolhead.remove_extra_axis(self)
                self.axis_gcode_id = None
                return
            if not gaxis:
                return
            if len(gaxis) != 1 or not gaxis.isupper() or gaxis in "XYZEFN":
                raise gcmd.error("Not a valid GCODE_AXIS")
            self.axis_gcode_id = gaxis
            toolhead.add_extra_axis(self, self.commanded_pos)
            return
        if self.axis_gcode_id is not None:
            raise gcmd.error("Must unregister from gcode axis first")
        enable = gcmd.get_int("ENABLE", None)
        if enable is not None:
            self.enabled = bool(enable)
        setpos = gcmd.get_float("SET_POSITION", None)
        if setpos is not None:
            toolhead.wait_moves()
            phys = self.physical()
            self.commanded_pos = setpos
            self.offset = phys - setpos
            self.printer.timeline.set_rest(self.name, setpos)
        speed = gcmd.get_float("SPEED", self.velocity, above=0.0)
        homing = gcmd.get("STOP_ON_ENDSTOP", None)
        if homing is not None:
            is_try = homing.startswith("try_")
            homing = homing[is_try * 4:]
            inverted = homing.startswith("inverted_")
            homing = homing[inverted * 9:]
            if homing not in ("probe", "home"):
                raise gcmd.error("Unknown STOP_ON_ENDSTOP request")
            movepos = gcmd.get_float("MOVE")
            self._homing_move(movepos, speed, inverted, not is_try, gcmd)
        elif gcmd.get_float("MOVE", None) is not None:
            if not self.enabled:
                pass  # Klipper enables on move via stepper_enable; fine here
            target = gcmd.get_float("MOVE")
            self.check_move(target)
            self._queue(target, speed)
            toolhead.wait_moves() if gcmd.get_int("SYNC", 1) else None

    def endstop_hit(self, physical, inverted):
        if inverted:
            return physical > self.switch_at + self.hysteresis
        return self.switch_pressed(physical)

    def _homing_move(self, movepos, speed, inverted, check, gcmd):
        toolhead = self.printer.lookup_object("toolhead")
        toolhead.wait_moves()
        start = self.commanded_pos
        step = 0.01 if movepos >= start else -0.01
        n = int(abs(movepos - start) / 0.01)
        trigger = None
        for k in range(n + 1):
            c = start + step * k
            p = c + self.offset
            if p < self.hard_stop:
                raise AssertionError("tilt driven into the hard stop during homing")
            if self.endstop_hit(p, inverted):
                trigger = c
                break
        if trigger is None:
            trigger = movepos
            if check:
                self._queue(trigger, speed)
                toolhead.wait_moves()
                raise gcmd.error("No trigger on %s after full movement" % self.name)
        self._queue(trigger, speed)
        toolhead.wait_moves()


class Turntable(ManualStepper):
    """Endless table with one bump: the switch is pressed while the physical angle
    (mod 360) is within bump_width after switch_at. switch_at=None: never pressed."""
    def __init__(self, printer, name, velocity, accel, switch_at=250.0, bump_width=5.0):
        super().__init__(printer, name, velocity, accel, switch_at=switch_at,
                         hard_stop=-math.inf)
        self.bump_width = bump_width

    def switch_pressed(self, physical):
        return (self.switch_at is not None
                and (physical - self.switch_at) % 360 <= self.bump_width)

    def endstop_hit(self, physical, inverted):
        return self.switch_pressed(physical) != inverted


class MotionReport:
    STATUS_REFRESH_TIME = 0.250

    def __init__(self, printer):
        self.printer = printer

    def get_status(self, eventtime):
        toolhead = self.printer.lookup_object("toolhead")
        tl = self.printer.timeline
        t = self.printer.clock.now()
        extra = toolhead.get_extra_axes()
        live = [0.0] * len(extra)
        for i, name in enumerate("xyz"):
            live[i] = tl.position(name, t)
        for idx, ea in enumerate(extra):
            if ea is None or idx == 3:
                continue
            live[idx] = tl.position(ea.get_name(), t)
        return {"live_position": kgcode.Coord(live), "live_velocity": 0.0,
                "live_extruder_velocity": 0.0, "steppers": [], "trapq": []}


class PrintStats:
    def __init__(self):
        self.state = "standby"

    def get_status(self, eventtime):
        return {"state": self.state, "filename": "", "message": ""}


# ---------------------------------------------------------------- config / printer
class ConfigWrapper:
    error = ConfigError

    def __init__(self, printer, fileconfig, section):
        self.printer = printer
        self.fileconfig = fileconfig
        self.section = section

    def get_printer(self):
        return self.printer

    def get_name(self):
        return self.section

    _sentinel = object()

    def get(self, option, default=_sentinel):
        if self.fileconfig.has_option(self.section, option):
            return self.fileconfig.get(self.section, option)
        if default is self._sentinel:
            raise ConfigError("Option '%s' in section '%s' must be specified"
                              % (option, self.section))
        return default

    def getfloat(self, option, default=_sentinel):
        v = self.get(option, default)
        return float(v) if v is not None else v

    def get_prefix_options(self, prefix):
        return [o for o in self.fileconfig.options(self.section)
                if o.startswith(prefix)]


def read_config(paths):
    """Parse like Klipper: RawConfigParser(strict=False, inline comments ; #)."""
    fc = configparser.RawConfigParser(strict=False, inline_comment_prefixes=(";", "#"))
    for p in paths:
        with open(p, encoding="utf-8") as f:
            data = f.read()
        # Klipper drops the auto-generated SAVE_CONFIG block the same way
        # (at the start of a line: a comment may mention the marker)
        data = data.split("\n#*# <---------------------- SAVE_CONFIG")[0]
        fc.read_string(data, source=p)
    return fc


class Printer:
    """Loads [gcode_macro *] and [manual_stepper *] from the given config files."""
    config_error = ConfigError
    command_error = kgcode.CommandError

    def __init__(self, config_paths, realtime=False, start_args=None,
                 skip_macros=(), tilt_kwargs=None):
        self.clock = Clock(realtime)
        self.reactor = Reactor(self.clock)
        self.timeline = Timeline(self.clock)
        self.objects = {}
        self.handlers = {}
        self.start_args = start_args or {}
        self.output = []
        self.shutdown_msg = None

        gcode = kgcode.GCodeDispatch(self)
        self.objects["gcode"] = gcode
        gcode.output_callbacks.append(self.output.append)
        self.objects["toolhead"] = Toolhead(self)
        self.objects["print_stats"] = PrintStats()
        self.objects["motion_report"] = MotionReport(self)
        gcode.register_command("M84", self._cmd_motors_off)
        gcode.register_command("M18", self._cmd_motors_off)
        gcode.register_command("SET_KINEMATIC_POSITION", self._cmd_set_kin_pos)

        fc = read_config(config_paths)
        self.fileconfig = fc
        gm_cfg = ConfigWrapper(self, fc, "gcode_macro")
        self.objects["gcode_macro"] = kgcode_macro.PrinterGCodeMacro(gm_cfg)
        self.objects["gcode_move"] = kgcode_move.GCodeMove(
            ConfigWrapper(self, fc, "gcode_move"))
        for section in fc.sections():
            parts = section.split()
            if parts[0] == "manual_stepper" and len(parts) == 2:
                cw = ConfigWrapper(self, fc, section)
                table = parts[1] == "turntable"
                kw = {} if table else dict(tilt_kwargs or {})
                self.objects[section] = (Turntable if table else ManualStepper)(
                    self, parts[1], cw.getfloat("velocity", 5.0),
                    cw.getfloat("accel", 0.0), **kw)
            elif parts[0] == "gcode_macro" and len(parts) == 2:
                if parts[1] in skip_macros:
                    continue
                self.objects[section] = kgcode_macro.GCodeMacro(
                    ConfigWrapper(self, fc, section))
        self.send_event("klippy:connect")
        self.send_event("klippy:ready")

    # --- Klipper printer API
    def get_reactor(self):
        return self.reactor

    def get_start_args(self):
        return self.start_args

    def lookup_object(self, name, default=ConfigError):
        if name in self.objects:
            return self.objects[name]
        if default is ConfigError:
            raise ConfigError("Unknown config object '%s'" % (name,))
        return default

    def lookup_objects(self, module=None):
        if module is None:
            return list(self.objects.items())
        prefix = module + " "
        return [(n, o) for n, o in self.objects.items()
                if n == module or n.startswith(prefix)]

    def load_object(self, config, section, default=ConfigError):
        return self.lookup_object(section, default)

    def register_event_handler(self, event, callback):
        self.handlers.setdefault(event, []).append(callback)

    def send_event(self, event, *params):
        return [cb(*params) for cb in self.handlers.get(event, [])]

    def invoke_shutdown(self, msg):
        self.shutdown_msg = msg

    def is_shutdown(self):
        return self.shutdown_msg is not None

    def get_state_message(self):
        return ("Printer is ready", "ready")

    # --- fake builtins
    def _cmd_motors_off(self, gcmd):
        self.lookup_object("toolhead").wait_moves()
        self.lookup_object("toolhead").motors_off()
        for name, ms in self.lookup_objects("manual_stepper"):
            ms.enabled = False

    def _cmd_set_kin_pos(self, gcmd):
        th = self.lookup_object("toolhead")
        pos = th.get_position()
        for i, a in enumerate("XYZ"):
            pos[i] = gcmd.get_float(a, pos[i])
        th.set_position(pos, homing_axes="xyz")

    # --- helpers for tests / mock
    def run(self, script):
        """Run G-code like Moonraker's printer.gcode.script: raises on error."""
        gcode = self.lookup_object("gcode")
        start = len(self.output)
        gcode.run_script(script)
        out = self.output[start:]
        unknown = [o for o in out if "Unknown command" in o]
        if unknown:
            raise AssertionError("Unknown command(s): %s" % unknown)
        if self.shutdown_msg:
            raise AssertionError("Klipper would shut down: %s" % self.shutdown_msg)
        return out

    def status(self, name):
        """Like Moonraker's view of an object (deep copy via the real wrapper)."""
        wrapper = kgcode_macro.GetStatusWrapper(self)
        return wrapper[name]

    def home_xyz(self, z=20.0):
        self.run("SET_KINEMATIC_POSITION X=150 Y=150 Z=%.3f" % z)
