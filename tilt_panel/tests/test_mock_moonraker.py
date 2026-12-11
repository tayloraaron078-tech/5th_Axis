"""End-to-end protocol test: a websocket client doing exactly what the panel
does (identify, server.info, subscribe to tilt_logic.js SUBSCRIBE, send
printer.gcode.script) against mock_moonraker.py.

    KLIPPER_SRC=/path/to/klipper-clone python test_mock_moonraker.py
"""
import asyncio
import json
import logging
import os
import re
import socket
import sys
import time
import unittest

logging.disable(logging.CRITICAL)
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import mock_moonraker as mm  # noqa: E402
from websockets.asyncio.client import connect  # noqa: E402


def subscribe_payload():
    """Read SUBSCRIBE from the panel's tilt_logic.js so the test can't drift."""
    with open(os.path.join(HERE, "..", "web", "tilt_logic.js"), encoding="utf-8") as f:
        src = f.read()
    body = re.search(r"const SUBSCRIBE = \{(.*?)\n  \};", src, re.S).group(1)
    body = body.replace("[STATE_MACRO]", "'gcode_macro _TILT_STATE'")
    body = body.replace("[PANEL_MACRO]", "'gcode_macro _TILT_PANEL'")
    body = re.sub(r"(\n\s*)([a-z_]+):", r'\1"\2":', body).replace("'", '"')
    return json.loads("{" + body + "}")


def free_port():
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]
    s.close()
    return port


class Client:
    def __init__(self, ws):
        self.ws = ws
        self.id = 0
        self.status = {}
        self.updates = []         # (time, live B or None)
        self.responses = []
        self.waiters = {}
        self.reader = asyncio.ensure_future(self._read())

    async def _read(self):
        async for raw in self.ws:
            msg = json.loads(raw)
            if "id" in msg and msg["id"] in self.waiters:
                self.waiters.pop(msg["id"]).set_result(msg)
            elif msg.get("method") == "notify_status_update":
                for k, v in msg["params"][0].items():
                    self.status.setdefault(k, {}).update(v)
                self.updates.append((time.monotonic(), self.live_b()))
            elif msg.get("method") == "notify_gcode_response":
                self.responses.append(msg["params"][0])

    async def call(self, method, params=None):
        self.id += 1
        fut = asyncio.get_running_loop().create_future()
        self.waiters[self.id] = fut
        await self.ws.send(json.dumps({"jsonrpc": "2.0", "method": method,
                                       "params": params or {}, "id": self.id}))
        return await asyncio.wait_for(fut, 30)

    def live_b(self):
        i = self.status.get("gcode_move", {}).get("axis_map", {}).get("B")
        lp = self.status.get("motion_report", {}).get("live_position", [])
        return lp[i] if i is not None and len(lp) > i else None

    def homed(self):
        return self.status.get("gcode_macro _TILT_STATE", {}).get("homed")


class MockMoonrakerTest(unittest.IsolatedAsyncioTestCase):
    async def asyncSetUp(self):
        self.port = free_port()
        self.mock = mm.MockMoonraker(z=20.0)
        self.server = asyncio.ensure_future(self.mock.serve("127.0.0.1", self.port))
        for _ in range(50):
            try:
                self.ws = await connect("ws://127.0.0.1:%d/websocket" % self.port)
                break
            except OSError:
                await asyncio.sleep(0.05)
        self.c = Client(self.ws)
        await self.c.call("server.connection.identify", {"client_name": "test"})
        info = await self.c.call("server.info")
        self.assertEqual(info["result"]["klippy_state"], "ready")
        res = await self.c.call("printer.objects.subscribe", {"objects": subscribe_payload()})
        for k, v in res["result"]["status"].items():
            self.c.status[k] = v

    async def asyncTearDown(self):
        self.mock.print_stop.set()
        await self.ws.close()
        self.server.cancel()

    async def gcode(self, script):
        return await self.c.call("printer.gcode.script", {"script": script})

    async def wait_for(self, pred, timeout=15):
        t0 = time.monotonic()
        while time.monotonic() - t0 < timeout:
            if pred():
                return
            await asyncio.sleep(0.05)
        self.fail("condition not met in %.0f s" % timeout)

    async def test_subscribe_has_everything_the_panel_reads(self):
        st = self.c.status
        for obj in ("webhooks", "print_stats", "toolhead", "gcode_move", "motion_report",
                    "gcode_macro _TILT_STATE", "gcode_macro _TILT_PANEL"):
            self.assertIn(obj, st)
        self.assertEqual(st["gcode_macro _TILT_PANEL"]["safe_z"], 10.0)
        self.assertNotIn("B", st["gcode_move"]["axis_map"])
        self.assertFalse(self.c.homed())

    async def test_home_then_live_updates_during_a_move(self):
        r = await self.gcode("TILT_JOG DELTA=1")
        self.assertIn("B is not homed", r["error"]["message"])
        r = await self.gcode("TILT_HOME")
        self.assertEqual(r.get("result"), "ok")
        await self.wait_for(lambda: self.c.homed() and self.c.live_b() is not None)
        self.assertAlmostEqual(self.c.live_b(), 0.0, places=2)

        n0 = len(self.c.updates)
        t0 = time.monotonic()
        r = await self.gcode("TILT_MOVE ANGLE=60")      # ~3.1 s at 20 deg/s
        self.assertEqual(r.get("result"), "ok")
        await self.wait_for(lambda: abs((self.c.live_b() or 0) - 60) < 0.01)
        moving = [b for (t, b) in self.c.updates[n0:] if b is not None and 0.5 < b < 59.5]
        elapsed = time.monotonic() - t0
        rate = len(moving) / elapsed
        print("\n  live B samples during a 60 deg move: %d in %.1f s (%.1f/s): %s"
              % (len(moving), elapsed, rate, ", ".join("%.1f" % b for b in moving)))
        self.assertGreaterEqual(rate, 2.5)              # 'a few times a second'
        self.assertEqual(moving, sorted(moving))        # monotonic, no jumps back

    async def test_refused_during_print_but_angle_still_live(self):
        await self.gcode("TILT_HOME")
        await self.wait_for(lambda: self.c.homed())
        r = await self.gcode("MOCK_PRINT SECONDS=20 AMPLITUDE=20")
        self.assertEqual(r.get("result"), "ok")
        await self.wait_for(lambda: self.c.status["print_stats"]["state"] == "printing")
        for cmd in ("TILT_JOG DELTA=1", "TILT_MOVE ANGLE=5 FORCE=1", "TILT_HOME FORCE=1",
                    "TILT_SET_ZERO"):
            r = await self.gcode(cmd)
            self.assertIn("a print is printing", r["error"]["message"], cmd)
        n0 = len(self.c.updates)
        await asyncio.sleep(3)
        seen = [b for (t, b) in self.c.updates[n0:] if b is not None]
        self.assertGreater(len(seen), 8)                 # still streaming
        self.assertGreater(max(seen) - min(seen), 2.0)   # and B is moving
        self.assertLessEqual(max(abs(b) for b in seen), 20.01)
        r = await self.gcode("TILT_STATUS")
        self.assertEqual(r.get("result"), "ok")
        await self.wait_for(lambda: any("B live" in x for x in self.c.responses))
        await self.gcode("MOCK_PRINT STOP=1")
        await self.wait_for(lambda: self.c.status["print_stats"]["state"] == "cancelled")
        r = await self.gcode("TILT_JOG DELTA=1")
        self.assertEqual(r.get("result"), "ok")

    async def test_safe_z_and_force(self):
        await self.gcode("TILT_HOME")
        await self.gcode("G1 Z5 F600")
        r = await self.gcode("TILT_JOG DELTA=5")
        self.assertIn("below safe Z", r["error"]["message"])
        r = await self.gcode("TILT_JOG DELTA=5 FORCE=1")
        self.assertEqual(r.get("result"), "ok")
        await self.wait_for(lambda: abs((self.c.live_b() or 0) - 5) < 0.01)

    async def test_set_zero_message(self):
        await self.gcode("TILT_HOME")
        await self.gcode("TILT_MOVE ANGLE=-4")
        r = await self.gcode("TILT_SET_ZERO")
        self.assertEqual(r.get("result"), "ok")
        await self.wait_for(lambda: any("variable_trip" in x for x in self.c.responses))
        await self.wait_for(lambda: self.c.live_b() is not None and abs(self.c.live_b()) < 0.001)


if __name__ == "__main__":
    unittest.main(verbosity=2)
