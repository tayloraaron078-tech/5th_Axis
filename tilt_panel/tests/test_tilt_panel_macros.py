"""Unit tests for klipper/tilt_panel.cfg, run through Klipper's real G-code,
macro and gcode_move code (see klipper_lite.py).

    KLIPPER_SRC=/path/to/klipper-clone python -m unittest -v test_tilt_panel_macros

PRINTER_CFG picks the printer.cfg whose HOME_TILT / _TILT_STATE / M84 are
used (default: ../../tilt_head_build/printer_octopus.cfg in this repo).
"""
import logging
import os
import sys
import unittest

logging.disable(logging.CRITICAL)   # refused commands log errors; expected here

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import klipper_lite as kl  # noqa: E402

PANEL_CFG = os.path.join(HERE, "..", "klipper", "tilt_panel.cfg")
FALLBACK_CFG = os.path.join(HERE, "..", "klipper", "tilt_display_fallback.cfg")
PRINTER_CFG = os.environ.get(
    "PRINTER_CFG", os.path.join(HERE, "..", "..", "tilt_head_build", "printer_octopus.cfg"))


def trip_of(printer):
    return printer.status("gcode_macro HOME_TILT")["trip"]


class Base(unittest.TestCase):
    extra_cfg = ()

    def setUp(self):
        self.p = kl.Printer([PRINTER_CFG, PANEL_CFG] + list(self.extra_cfg))
        # make the simulated switch sit where this printer.cfg's trip says, so a
        # correct HOME_TILT makes B 0 truly vertical
        self.tilt = self.p.lookup_object("manual_stepper tilt")
        self.tilt.switch_at = trip_of(self.p)

    def ready(self, z=20.0):
        self.p.home_xyz(z)
        self.p.run("HOME_TILT")
        self.p.run("M400")

    def b(self, what="toolhead"):
        i = self.p.status("gcode_move")["axis_map"]["B"]
        if what == "live":
            return self.p.status("motion_report")["live_position"][i]
        if what == "gcode":
            return self.p.status("gcode_move")["gcode_position"][i]
        return self.p.status("toolhead")["position"][i]

    def assertRefused(self, script, *fragments):
        with self.assertRaises(kl.kgcode.CommandError) as cm:
            self.p.run(script)
        for frag in fragments:
            self.assertIn(frag, str(cm.exception))
        return str(cm.exception)


class StockKlipperReportsB(Base):
    """What the panel relies on, with no Klipper module."""

    def test_b_not_reported_before_homing(self):
        self.p.home_xyz()
        self.assertNotIn("B", self.p.status("gcode_move")["axis_map"])
        self.assertEqual(len(self.p.status("motion_report")["live_position"]), 4)

    def test_b_in_all_three_positions_after_home_tilt(self):
        self.ready()
        gm = self.p.status("gcode_move")
        self.assertEqual(gm["axis_map"]["B"], 4)
        self.assertEqual(self.p.status("toolhead")["extra_axes"]["manual_stepper tilt"], 4)
        self.assertAlmostEqual(self.b(), 0.0)
        self.assertAlmostEqual(self.b("live"), 0.0)
        self.assertAlmostEqual(self.tilt.physical(), 0.0, places=1)  # truly vertical
        self.assertTrue(self.p.status("gcode_macro _TILT_STATE")["homed"])

    def test_live_lags_commanded_during_a_move(self):
        self.ready()
        self.p.run("TILT_MOVE ANGLE=60")        # 60 deg at 20 deg/s = ~3 s
        self.assertAlmostEqual(self.b(), 60.0)  # commanded jumps to the end
        self.p.clock.advance(1.0)
        live = self.b("live")
        self.assertGreater(live, 5.0)
        self.assertLess(live, 55.0)             # live is mid-move
        self.p.run("M400")
        self.assertAlmostEqual(self.b("live"), 60.0)


class Jog(Base):
    def test_jog_steps(self):
        self.ready()
        for d, expect in [(0.1, 0.1), (1, 1.1), (5, 6.1), (15, 21.1), (-15, 6.1),
                          (-5, 1.1), (-1, 0.1), (-0.1, 0.0)]:
            self.p.run("TILT_JOG DELTA=%s" % d)
            self.assertAlmostEqual(self.b(), expect, places=3)
        self.p.run("M400")
        self.assertAlmostEqual(self.b("live"), 0.0, places=3)

    def test_jog_restores_relative_mode_and_speed(self):
        self.ready()
        self.p.run("G91\nG1 F1234")
        self.p.run("TILT_JOG DELTA=2")
        gm = self.p.status("gcode_move")
        self.assertFalse(gm["absolute_coordinates"])
        self.assertAlmostEqual(gm["speed"], 1234.0)
        self.assertAlmostEqual(self.b(), 2.0)

    def test_g92_b_is_ignored_by_klipper(self):
        # Klipper's G92 only handles X/Y/Z/E (checked in gcode_move.py), so
        # G-code B always equals machine B. TILT_SET_ZERO re-zeroes the stepper
        # instead. If Klipper ever adds G92 B, the panel already converts.
        self.ready()
        self.p.run("G92 B10")
        self.p.run("TILT_JOG DELTA=1")
        self.assertAlmostEqual(self.b(), 1.0)
        self.assertAlmostEqual(self.b("gcode"), 1.0)

    def test_jog_limits(self):
        self.ready()
        self.p.run("TILT_MOVE ANGLE=85")
        self.assertRefused("TILT_JOG DELTA=15", "outside -90.0..90.0")
        self.assertAlmostEqual(self.b(), 85.0)
        self.assertRefused("TILT_JOG DELTA=31", "max_jog")

    def test_jog_refused_unhomed(self):
        self.p.home_xyz()
        self.assertRefused("TILT_JOG DELTA=1", "B is not homed")

    def test_jog_refused_after_motors_off(self):
        self.ready()
        self.p.run("M84")
        self.assertFalse(self.p.status("gcode_macro _TILT_STATE")["homed"])
        self.assertRefused("TILT_JOG DELTA=1", "B is not homed")


class SafeZ(Base):
    def test_refused_below_safe_z(self):
        self.ready(z=20)
        self.p.run("G1 Z5 F600")
        self.assertRefused("TILT_JOG DELTA=1", "Z 5.00 is below safe Z 10.0")
        self.assertRefused("TILT_MOVE ANGLE=10", "below safe Z")
        self.assertAlmostEqual(self.b(), 0.0)

    def test_force_overrides_safe_z(self):
        self.ready(z=20)
        self.p.run("G1 Z5 F600")
        self.p.run("TILT_JOG DELTA=1 FORCE=1")
        self.assertAlmostEqual(self.b(), 1.0)

    def test_exactly_safe_z_is_allowed(self):
        self.ready(z=20)
        self.p.run("G1 Z10 F600")
        self.p.run("TILT_JOG DELTA=1")
        self.assertAlmostEqual(self.b(), 1.0)

    def test_z_unhomed_refused(self):
        self.ready()
        self.p.lookup_object("toolhead").homed_axes = "xy"
        self.assertRefused("TILT_JOG DELTA=1", "Z is not homed")
        self.p.run("TILT_JOG DELTA=1 FORCE=1")

    def test_home_needs_safe_z(self):
        self.p.home_xyz(z=2)
        self.assertRefused("TILT_HOME", "below safe Z")
        self.assertFalse(self.p.status("gcode_macro _TILT_STATE")["homed"])
        self.p.run("TILT_HOME FORCE=1")
        self.assertTrue(self.p.status("gcode_macro _TILT_STATE")["homed"])

    def test_safe_z_setting_is_used(self):
        self.ready(z=20)
        self.p.run("SET_GCODE_VARIABLE MACRO=_TILT_PANEL VARIABLE=safe_z VALUE=25")
        self.assertRefused("TILT_JOG DELTA=1", "below safe Z 25.0")


class DuringPrint(Base):
    def test_everything_but_status_refused_while_printing(self):
        self.ready()
        for state in ("printing", "paused"):
            self.p.lookup_object("print_stats").state = state
            for cmd in ("TILT_JOG DELTA=1", "TILT_JOG DELTA=1 FORCE=1",
                        "TILT_MOVE ANGLE=5 FORCE=1", "TILT_HOME FORCE=1",
                        "TILT_SET_ZERO"):
                self.assertRefused(cmd, "a print is " + state)
            out = self.p.run("TILT_STATUS")
            self.assertIn("B live", out[0])
        self.assertAlmostEqual(self.b(), 0.0)

    def test_allowed_after_print(self):
        self.ready()
        for state in ("complete", "cancelled", "error", "standby"):
            self.p.lookup_object("print_stats").state = state
            self.p.run("TILT_JOG DELTA=1")


class HomeAndZero(Base):
    def test_tilt_home_from_anywhere(self):
        self.p.home_xyz()
        self.tilt.offset = 40.0     # head left at physical +40 before power-up
        self.p.run("TILT_HOME")
        self.p.run("M400")
        self.assertAlmostEqual(self.tilt.physical(), 0.0, places=1)
        self.assertAlmostEqual(self.b("live"), 0.0)

    def test_tilt_home_twice(self):
        self.ready()
        self.p.run("TILT_MOVE ANGLE=20")
        self.p.run("TILT_HOME")
        self.assertAlmostEqual(self.tilt.physical(), 0.0, places=1)

    def test_set_zero(self):
        self.ready()
        self.p.run("TILT_MOVE ANGLE=-12.5")
        out = self.p.run("TILT_SET_ZERO")
        trip = trip_of(self.p)
        self.assertIn("variable_trip: %.3f" % (trip + 12.5), out[0])
        self.assertAlmostEqual(self.b(), 0.0)
        self.assertAlmostEqual(self.b("live"), 0.0)
        self.assertAlmostEqual(self.tilt.physical(), -12.5, places=3)  # motor didn't move
        self.assertTrue(self.p.status("gcode_macro _TILT_STATE")["homed"])
        self.p.run("TILT_JOG DELTA=2")
        self.p.run("M400")
        self.assertAlmostEqual(self.tilt.physical(), -10.5, places=3)

    def test_suggested_trip_really_homes_to_that_zero(self):
        self.ready()
        self.p.run("TILT_MOVE ANGLE=3")
        out = self.p.run("TILT_SET_ZERO")
        new_trip = float(out[0].split("variable_trip: ")[1].split()[0])
        self.p.run("SET_GCODE_VARIABLE MACRO=HOME_TILT VARIABLE=trip VALUE=%r" % new_trip)
        self.p.run("TILT_MOVE ANGLE=30")
        self.p.run("TILT_HOME")
        self.p.run("M400")
        self.assertAlmostEqual(self.tilt.physical(), 3.0, places=1)

    def test_set_zero_refused_unhomed(self):
        self.p.home_xyz()
        self.assertRefused("TILT_SET_ZERO", "B is not homed")

    def test_set_zero_allowed_below_safe_z(self):
        self.ready()
        self.p.run("G1 Z1 F600")
        self.p.run("TILT_SET_ZERO")      # no motion, so no Z check

    def test_check_tilt_ready_still_works(self):
        self.ready()
        self.p.run("TILT_SET_ZERO")
        self.p.run("_CHECK_TILT_READY")
        self.p.run("G1 B5 F600")          # generated prints still use G1 B
        self.assertAlmostEqual(self.b(), 5.0)


class Table(Base):
    """Turntable (C): same guard and move macros as the tilt."""
    def setUp(self):
        super().setUp()
        self.t = self.p.lookup_object("manual_stepper turntable")

    def table_ready(self, z=20.0):
        self.ready(z)
        self.p.run("TABLE_HOME\nM400")

    def c(self, what="toolhead"):
        i = self.p.status("gcode_move")["axis_map"]["C"]
        if what == "live":
            return self.p.status("motion_report")["live_position"][i]
        return self.p.status("toolhead")["position"][i]

    def test_home_lands_on_the_same_edge_from_anywhere(self):
        for start in (0.0, 100.0, 249.0, 252.0, 256.0, 359.0):   # 252 = already on the bump
            self.p.home_xyz()
            self.p.run("MANUAL_STEPPER STEPPER=turntable GCODE_AXIS=")
            self.p.run("MANUAL_STEPPER STEPPER=turntable SET_POSITION=0")
            self.t.offset = start
            self.p.run("TABLE_HOME\nM400")
            self.assertAlmostEqual(self.t.physical() % 360, 250.0, places=1, msg=start)
            self.assertAlmostEqual(self.c(), 0.0)
            self.assertTrue(self.p.status("gcode_macro _TABLE_STATE")["homed"])

    def test_dead_switch_stops_and_stays_unhomed(self):
        self.table_ready()
        self.t.switch_at = None
        self.assertRefused("TABLE_HOME", "No trigger")
        self.assertFalse(self.p.status("gcode_macro _TABLE_STATE")["homed"])
        self.assertRefused("TABLE_JOG DELTA=1", "C is not homed")

    def test_jog_and_move_do_not_touch_the_tilt(self):
        self.table_ready()
        self.p.run("TILT_MOVE ANGLE=20")
        self.p.run("TABLE_JOG DELTA=90\nTABLE_JOG DELTA=-15")
        self.assertAlmostEqual(self.c(), 75.0)
        self.p.run("TABLE_MOVE ANGLE=-180\nM400")
        self.assertAlmostEqual(self.c("live"), -180.0)
        self.assertAlmostEqual(self.b(), 20.0)
        self.p.run("TILT_JOG DELTA=1")
        self.assertAlmostEqual(self.c(), -180.0)

    def test_rehoming_either_axis_keeps_the_other(self):
        self.table_ready()
        self.p.run("TABLE_MOVE ANGLE=30\nTILT_HOME\nM400")     # B is re-registered after C
        self.assertAlmostEqual(self.c("live"), 30.0)
        self.p.run("TILT_MOVE ANGLE=-10\nTABLE_HOME\nM400")
        self.assertAlmostEqual(self.b("live"), -10.0)
        self.assertAlmostEqual(self.c("live"), 0.0)

    def test_g1_b_and_c_together(self):
        self.table_ready()
        self.p.run("G1 X160 B10 C45 F1200\nM400")
        self.assertAlmostEqual(self.b("live"), 10.0)
        self.assertAlmostEqual(self.c("live"), 45.0)

    def test_limits(self):
        self.table_ready()
        self.assertRefused("TABLE_JOG DELTA=91", "max_jog")
        self.assertRefused("TABLE_MOVE ANGLE=721", "outside -720.0..720.0", "_TABLE_PANEL")

    def test_safe_z_and_force(self):
        self.table_ready()
        self.p.run("G1 Z5 F600")
        for cmd in ("TABLE_JOG DELTA=1", "TABLE_MOVE ANGLE=1", "TABLE_HOME"):
            self.assertRefused(cmd, "TABLE", "below safe Z")
        self.p.run("TABLE_JOG DELTA=1 FORCE=1")
        self.assertAlmostEqual(self.c(), 1.0)

    def test_refused_during_a_print(self):
        self.table_ready()
        self.p.lookup_object("print_stats").state = "printing"
        for cmd in ("TABLE_JOG DELTA=1 FORCE=1", "TABLE_MOVE ANGLE=5 FORCE=1",
                    "TABLE_HOME FORCE=1", "TABLE_SET_ZERO"):
            self.assertRefused(cmd, "a print is printing")
        self.assertIn("C live", self.p.run("TABLE_STATUS")[0])

    def test_motors_off_unhomes_both(self):
        for cmd in ("M84", "M18"):
            self.table_ready()
            self.p.run(cmd)
            self.assertRefused("TABLE_JOG DELTA=1", "C is not homed")
            self.assertRefused("TILT_JOG DELTA=1", "B is not homed")

    def test_suggested_trip_homes_to_that_zero(self):
        self.table_ready()
        self.p.run("TABLE_MOVE ANGLE=400\nM400")
        want = self.t.physical() % 360
        out = self.p.run("TABLE_SET_ZERO")
        self.assertAlmostEqual(self.c(), 0.0)
        trip = float(out[0].split("variable_trip: ")[1].split()[0])
        self.assertAlmostEqual(trip, -40.0, places=2)
        self.p.run("SET_GCODE_VARIABLE MACRO=HOME_TABLE VARIABLE=trip VALUE=%r" % trip)
        self.p.run("TABLE_JOG DELTA=77\nTABLE_HOME\nM400")
        self.assertAlmostEqual(self.t.physical() % 360, want, places=1)
        self.assertAlmostEqual(self.c("live"), 0.0)


class Misc(Base):
    def test_settings_macro(self):
        out = self.p.run("_TILT_PANEL")
        self.assertIn("safe Z 10.0", out[0])

    def test_move_needs_angle(self):
        self.ready()
        self.assertRefused("TILT_MOVE", "ANGLE=<degrees> is required")

    def test_status_unhomed(self):
        self.p.home_xyz()
        out = self.p.run("TILT_STATUS")
        self.assertIn("not registered", out[0])


class Fallback(Base):
    extra_cfg = (FALLBACK_CFG,)

    def test_display_text(self):
        self.p.objects["display_status"] = DisplayStatus(self.p)
        self.p.run("_TILT_DISPLAY_UPDATE")
        self.assertEqual(self.p.objects["display_status"].message, "B -- (not homed)")
        self.ready()
        self.p.run("TILT_MOVE ANGLE=12.34")
        self.p.run("M400")
        self.p.run("_TILT_DISPLAY_UPDATE")
        self.assertEqual(self.p.objects["display_status"].message, "B 12.3 deg")


class DisplayStatus:
    def __init__(self, printer):
        self.message = None
        printer.lookup_object("gcode").register_command("SET_DISPLAY_TEXT", self.cmd)

    def cmd(self, gcmd):
        self.message = gcmd.get("MSG", None)

    def get_status(self, eventtime):
        return {"message": self.message, "progress": 0.0}


if __name__ == "__main__":
    unittest.main()
