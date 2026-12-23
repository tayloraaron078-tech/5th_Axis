"""Mock Moonraker for the tilt panel, backed by klipper_lite (real Klipper
G-code/macro code, simulated motion in real time).

    KLIPPER_SRC=/path/to/klipper-clone python mock_moonraker.py [--port 7130]
    open http://127.0.0.1:7130/tilt/

Serves ../web at /tilt/ (like the nginx location) and Moonraker's websocket
JSON-RPC at /websocket:
  server.connection.identify, server.info, printer.objects.subscribe,
  printer.objects.query, printer.objects.list, printer.gcode.script,
  printer.emergency_stop, server.webcams.list (two still test pictures)
  notify_status_update (every 250 ms, changed fields only), notify_gcode_response,
  notify_klippy_ready / notify_klippy_disconnected
Extra mock-only G-code (type in the panel's console or send via script):
  MOCK_PRINT [SECONDS=60] [AMPLITUDE=20]   fake print that sweeps B like gen4axis files
  MOCK_PRINT STOP=1
  MOCK_RESTART                             klippy disconnect, back to ready after 3 s
                                           (motors off, B and XYZ unhomed)
Needs the Python package 'websockets' (test machine only, not the printer).
"""
import argparse
import asyncio
import json
import logging
import math
import mimetypes
import os
import sys
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import klipper_lite as kl  # noqa: E402

from websockets.asyncio.server import serve  # noqa: E402
from websockets.datastructures import Headers  # noqa: E402
from websockets.http11 import Response  # noqa: E402

WEB_DIR = os.path.normpath(os.path.join(HERE, "..", "web"))
PANEL_CFG = os.path.join(HERE, "..", "klipper", "tilt_panel.cfg")
PRINTER_CFG = os.environ.get(
    "PRINTER_CFG", os.path.join(HERE, "..", "..", "tilt_head_build", "printer_octopus.cfg"))

logging.basicConfig(level=logging.WARNING)


class Webhooks:
    def __init__(self):
        self.state = "ready"
        self.message = "Printer is ready"

    def get_status(self, eventtime):
        return {"state": self.state, "state_message": self.message}


def to_json(v):
    return json.loads(json.dumps(v))   # tuples (Coord) -> lists, like Moonraker


class MockMoonraker:
    def __init__(self, z=20.0, tilt_homed=False):
        self.printer = self._make_printer()
        self.printer.home_xyz(z)
        if tilt_homed:
            self.printer.run("HOME_TILT\nM400")
        self.clients = {}
        self.loop = None
        self.print_thread = None
        self.print_stop = threading.Event()

    def _make_printer(self):
        p = kl.Printer([PRINTER_CFG, PANEL_CFG], realtime=True)
        p.lookup_object("manual_stepper tilt").switch_at = \
            p.status("gcode_macro HOME_TILT")["trip"]
        p.objects["webhooks"] = Webhooks()
        gcode = p.lookup_object("gcode")
        gcode.register_command("MOCK_PRINT", self.cmd_MOCK_PRINT)
        gcode.register_command("MOCK_RESTART", self.cmd_MOCK_RESTART)
        for m in ("CAM_WIDE", "CAM_CLOSEUP", "CAM_WIDE2", "CAM_CLOSEUP2"):
            gcode.register_command(m, lambda gcmd: gcmd.respond_info("mock " + gcmd.get_command()))
        p.lookup_object("gcode").output_callbacks.append(self._on_output)
        return p

    # ---------------------------------------------------------- klipper side
    def _on_output(self, line):
        if self.loop:
            self.loop.call_soon_threadsafe(
                self._broadcast, "notify_gcode_response", [line])

    def query(self, objects):
        out = {}
        for name, fields in objects.items():
            if name not in self.printer.objects:
                continue                      # Klipper skips unknown objects
            st = to_json(self.printer.status(name))
            out[name] = st if not fields else {f: st[f] for f in fields if f in st}
        return out

    def cmd_MOCK_PRINT(self, gcmd):
        if gcmd.get_int("STOP", 0):
            self.print_stop.set()
            return
        if self.print_thread and self.print_thread.is_alive():
            raise gcmd.error("MOCK_PRINT already running")
        secs = gcmd.get_float("SECONDS", 60.0)
        amp = gcmd.get_float("AMPLITUDE", 20.0)
        self.print_stop.clear()
        self.print_thread = threading.Thread(
            target=self._print_worker, args=(secs, amp), daemon=True)
        self.print_thread.start()

    def _print_worker(self, secs, amp):
        p = self.printer
        ps = p.lookup_object("print_stats")
        tl = p.timeline
        with p.reactor.mutex():
            p.run("_CHECK_TILT_READY\nG90\nG1 Z20 F600")
            ps.state = "printing"
        t_end = time.monotonic() + secs
        k = 0
        try:
            while time.monotonic() < t_end and not self.print_stop.is_set():
                if tl.queue_end - p.clock.now() > 1.0:   # keep ~1 s queued, like a real print
                    time.sleep(0.05)
                    continue
                with p.reactor.mutex():
                    x = 150 + 30 * math.sin(k * 0.05)
                    b = amp * math.sin(k * 0.03)
                    p.run("G1 X%.3f B%.3f F1800" % (x, b))
                k += 1
        finally:
            with p.reactor.mutex():
                p.run("G1 B0 F1200\nM400")
                ps.state = "cancelled" if self.print_stop.is_set() else "complete"

    def cmd_MOCK_RESTART(self, gcmd):
        def worker():
            time.sleep(0.2)
            wh = self.printer.objects["webhooks"]
            wh.state = "startup"
            self.loop.call_soon_threadsafe(self._broadcast, "notify_klippy_disconnected", [])
            time.sleep(3)
            new = self._make_printer()
            new.home_xyz(20)
            new.lookup_object("toolhead").homed_axes = ""
            self.printer = new
            self.loop.call_soon_threadsafe(self._broadcast, "notify_klippy_ready", [])
        threading.Thread(target=worker, daemon=True).start()

    # ---------------------------------------------------------- moonraker side
    def _broadcast(self, method, params):
        msg = json.dumps({"jsonrpc": "2.0", "method": method, "params": params})
        for c in list(self.clients.values()):
            asyncio.ensure_future(self._safe_send(c, msg))

    async def _safe_send(self, client, msg):
        try:
            await client["ws"].send(msg)
        except Exception:
            self.clients.pop(id(client), None)

    async def status_pusher(self):
        while True:
            await asyncio.sleep(0.25)
            if self.printer.objects["webhooks"].state != "ready":
                continue
            for c in list(self.clients.values()):
                subs = c.get("subs")
                if not subs:
                    continue
                now = self.query(subs)
                diff = {}
                for name, fields in now.items():
                    last = c["last"].get(name, {})
                    changed = {k: v for k, v in fields.items() if last.get(k) != v}
                    if changed:
                        diff[name] = changed
                    c["last"][name] = fields
                if diff:
                    await self._safe_send(c, json.dumps({
                        "jsonrpc": "2.0", "method": "notify_status_update",
                        "params": [diff, time.monotonic()]}))

    async def handle_rpc(self, client, req):
        method = req.get("method")
        params = req.get("params") or {}
        if method == "server.connection.identify":
            return {"connection_id": id(client)}
        if method == "server.info":
            return {"klippy_connected": True,
                    "klippy_state": self.printer.objects["webhooks"].state,
                    "components": [], "warnings": [], "moonraker_version": "mock"}
        if method == "server.webcams.list":
            return {"webcams": [
                {"name": "tilt_panel", "enabled": True, "service": "iframe", "stream_url": "/tilt/"},
                {"name": "printer_cam2", "enabled": True, "service": "mjpegstreamer",
                 "stream_url": "/mockcam/2?action=stream"},
                {"name": "printer_cam", "enabled": True, "service": "mjpegstreamer",
                 "stream_url": "/mockcam/1?action=stream"}]}
        if self.printer.objects["webhooks"].state != "ready":
            raise RpcError(503, "Klippy Disconnected")
        if method == "printer.objects.list":
            return {"objects": list(self.printer.objects) + [
                "gcode_macro " + m for m in ("CAM_WIDE", "CAM_CLOSEUP", "CAM_WIDE2", "CAM_CLOSEUP2")]}
        if method == "printer.emergency_stop":
            self.printer.objects["webhooks"].state = "shutdown"
            self._broadcast("notify_klippy_shutdown", [])
            return "ok"
        if method in ("printer.objects.subscribe", "printer.objects.query"):
            objects = params.get("objects") or {}
            st = self.query(objects)
            if method.endswith("subscribe"):
                client["subs"] = objects
                client["last"] = json.loads(json.dumps(st))
            return {"eventtime": time.monotonic(), "status": st}
        if method == "printer.gcode.script":
            script = params.get("script", "")
            printer = self.printer
            try:
                await asyncio.to_thread(printer.lookup_object("gcode").run_script, script)
            except kl.kgcode.CommandError as e:
                raise RpcError(400, str(e))
            return "ok"
        raise RpcError(404, "Method not found: %s" % method)

    async def ws_handler(self, ws):
        client = {"ws": ws, "subs": None, "last": {}}
        self.clients[id(client)] = client
        try:
            async for raw in ws:
                req = json.loads(raw)
                asyncio.ensure_future(self._answer(client, req))
        finally:
            self.clients.pop(id(client), None)

    async def _answer(self, client, req):
        rid = req.get("id")
        try:
            result = await self.handle_rpc(client, req)
            resp = {"jsonrpc": "2.0", "result": result, "id": rid}
        except RpcError as e:
            resp = {"jsonrpc": "2.0", "error": {"code": e.code, "message": e.msg}, "id": rid}
        await self._safe_send(client, json.dumps(resp))

    def http(self, connection, request):
        path = request.path.split("?")[0]
        if path == "/websocket":
            return None
        if path.startswith("/mockcam/"):
            body = ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1920 1080" width="1920" height="1080">'
                    '<rect width="1920" height="1080" fill="#345"/><text x="960" y="600" fill="#fff" font-size="160" '
                    'text-anchor="middle">camera %s</text></svg>' % path[-1:]).encode()
            return Response(200, "OK", Headers([
                ("Content-Type", "image/svg+xml"), ("Content-Length", str(len(body)))]), body)
        if path in ("/", "/tilt"):
            return Response(302, "Found", Headers([("Location", "/tilt/")]), b"")
        if path.startswith("/tilt/"):
            rel = path[len("/tilt/"):] or "index.html"
            full = os.path.normpath(os.path.join(WEB_DIR, rel))
            if full.startswith(WEB_DIR) and os.path.isfile(full):
                with open(full, "rb") as f:
                    body = f.read()
                ctype = mimetypes.guess_type(full)[0] or "application/octet-stream"
                if ctype.startswith("text/") or ctype.endswith("javascript"):
                    ctype += "; charset=utf-8"
                return Response(200, "OK", Headers([
                    ("Content-Type", ctype), ("Content-Length", str(len(body))),
                    ("Cache-Control", "no-cache")]), body)
        return Response(404, "Not Found", Headers([("Content-Length", "9")]), b"Not Found")

    async def serve(self, host, port):
        self.loop = asyncio.get_running_loop()
        async with serve(self.ws_handler, host, port, process_request=self.http):
            pusher = asyncio.ensure_future(self.status_pusher())
            print("mock moonraker: http://%s:%d/tilt/" % (host, port), flush=True)
            try:
                await asyncio.Future()
            finally:
                pusher.cancel()


class RpcError(Exception):
    def __init__(self, code, msg):
        super().__init__(msg)
        self.code, self.msg = code, msg


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--host", default="127.0.0.1")
    ap.add_argument("--port", type=int, default=7130)
    ap.add_argument("--z", type=float, default=20.0, help="starting Z (homed)")
    ap.add_argument("--tilt-homed", action="store_true")
    a = ap.parse_args()
    mimetypes.add_type("text/javascript", ".js")
    mimetypes.add_type("text/css", ".css")
    asyncio.run(MockMoonraker(a.z, a.tilt_homed).serve(a.host, a.port))


if __name__ == "__main__":
    main()
