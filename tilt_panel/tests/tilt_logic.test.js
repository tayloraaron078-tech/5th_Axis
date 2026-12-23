// node --test tests/   (Node 18+; no packages)
'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const L = require('../web/tilt_logic.js');

const conn = { connected: true };

function status (over) {
  const base = {
    webhooks: { state: 'ready', state_message: 'Printer is ready' },
    print_stats: { state: 'standby' },
    toolhead: { position: [150, 150, 20, 0, 12.5], homed_axes: 'xyz' },
    gcode_move: { axis_map: { X: 0, Y: 1, Z: 2, E: 3, B: 4 },
      position: [150, 150, 20, 0, 12.5], gcode_position: [150, 150, 20, 0, 12.5] },
    motion_report: { live_position: [150, 150, 20, 0, 7.25] },
    'gcode_macro _TILT_STATE': { homed: true },
    'gcode_macro _TILT_PANEL': { axis: 'B', safe_z: 10, min_b: -90, max_b: 90, max_jog: 30, speed: 20 }
  };
  return L.mergeStatus(base, over || {});
}

test('reads live and commanded B from stock Klipper objects', () => {
  const v = L.deriveState(status(), conn);
  assert.equal(v.axisIndex, 4);
  assert.equal(v.live, 7.25);
  assert.equal(v.commanded, 12.5);
  assert.equal(v.homed, true);
  assert.equal(v.moving, true);
  assert.equal(v.canMove, true);
  assert.deepEqual(v.blockers, []);
});

test('B not registered (unhomed / homing): no angle, cannot move, can home', () => {
  const s = status({
    gcode_move: { axis_map: { X: 0, Y: 1, Z: 2, E: 3 } },
    toolhead: { position: [150, 150, 20, 0] },
    motion_report: { live_position: [150, 150, 20, 0] },
    'gcode_macro _TILT_STATE': { homed: false }
  });
  const v = L.deriveState(s, conn);
  assert.equal(v.live, null);
  assert.equal(v.commanded, null);
  assert.equal(v.canMove, false);
  assert.equal(v.canHome, true);
  assert.match(v.blockers.join(), /not homed/);
});

test('extra axis at another index (e.g. a second manual stepper first)', () => {
  const s = status({
    gcode_move: { axis_map: { X: 0, Y: 1, Z: 2, E: 3, A: 4, B: 5 } },
    toolhead: { position: [0, 0, 20, 0, 3, -45] },
    motion_report: { live_position: [0, 0, 20, 0, 3, -44] }
  });
  const v = L.deriveState(s, conn);
  assert.equal(v.live, -44);
  assert.equal(v.commanded, -45);
});

test('printing or paused: read-only, angle still shown', () => {
  for (const state of ['printing', 'paused']) {
    const v = L.deriveState(status({ print_stats: { state } }), conn);
    assert.equal(v.canMove, false);
    assert.equal(v.canHome, false);
    assert.equal(v.live, 7.25);
    assert.match(v.blockers.join(), new RegExp('a print is ' + state));
  }
  assert.equal(L.deriveState(status({ print_stats: { state: 'complete' } }), conn).canMove, true);
});

test('safe Z warnings', () => {
  let v = L.deriveState(status({ toolhead: { position: [0, 0, 5, 0, 0] } }), conn);
  assert.equal(v.zSafe, false);
  assert.match(v.zWarning, /Z 5.00 is below safe Z 10/);
  v = L.deriveState(status({ toolhead: { homed_axes: 'xy' } }), conn);
  assert.match(v.zWarning, /Z is not homed/);
  v = L.deriveState(status({ toolhead: { position: [0, 0, 10, 0, 0] } }), conn);
  assert.equal(v.zSafe, true);
  assert.equal(v.zWarning, null);
});

test('panel cfg missing or Klipper not ready', () => {
  const s = status();
  delete s['gcode_macro _TILT_PANEL'];
  let v = L.deriveState(s, conn);
  assert.equal(v.canHome, false);
  assert.match(v.blockers.join(), /tilt_panel.cfg is not included/);
  v = L.deriveState(status({ webhooks: { state: 'shutdown' } }), conn);
  assert.equal(v.ready, false);
  assert.match(v.blockers.join(), /Klipper is shutdown/);
  v = L.deriveState(status(), { connected: false });
  assert.deepEqual(v.blockers, ['Not connected to Moonraker']);
});

test('settings come from _TILT_PANEL', () => {
  const v = L.deriveState(status({ 'gcode_macro _TILT_PANEL': { safe_z: 25, max_b: 45 } }), conn);
  assert.equal(v.cfg.safe_z, 25);
  assert.equal(v.zSafe, false);
  assert.deepEqual(L.parseAngle('50', v.cfg), { ok: false, error: 'Outside -90..45 deg' });
});

test('mergeStatus merges per object, keeps other fields', () => {
  const a = { toolhead: { position: [1], homed_axes: 'xyz' } };
  const b = L.mergeStatus(a, { toolhead: { position: [2] }, print_stats: { state: 'printing' } });
  assert.deepEqual(b.toolhead, { position: [2], homed_axes: 'xyz' });
  assert.equal(b.print_stats.state, 'printing');
  assert.deepEqual(a.toolhead.position, [1]); // not mutated
});

test('commands', () => {
  assert.equal(L.buildCommand('jog', 0.1), 'TILT_JOG DELTA=0.1');
  assert.equal(L.buildCommand('jog', -15), 'TILT_JOG DELTA=-15');
  assert.equal(L.buildCommand('jog', 1, true), 'TILT_JOG DELTA=1 FORCE=1');
  assert.equal(L.buildCommand('move', 0.1 + 0.2), 'TILT_MOVE ANGLE=0.3');
  assert.equal(L.buildCommand('move', -1e-7), 'TILT_MOVE ANGLE=0');
  assert.equal(L.buildCommand('home'), 'TILT_HOME');
  assert.equal(L.buildCommand('home', undefined, true), 'TILT_HOME FORCE=1');
  assert.equal(L.buildCommand('zero', undefined, true), 'TILT_SET_ZERO');
  assert.throws(() => L.buildCommand('nope'));
});

test('parseAngle', () => {
  assert.deepEqual(L.parseAngle(' -12.5 '), { ok: true, value: -12.5 });
  assert.deepEqual(L.parseAngle('7,5'), { ok: true, value: 7.5 });
  assert.deepEqual(L.parseAngle('.5'), { ok: true, value: 0.5 });
  assert.equal(L.parseAngle('').ok, false);
  assert.equal(L.parseAngle('1e3').ok, false);
  assert.equal(L.parseAngle('12; G28').ok, false);   // no G-code injection via the box
  assert.equal(L.parseAngle('91').ok, false);
});

test('fmtAngle and gauge geometry', () => {
  assert.equal(L.fmtAngle(null), '--');
  assert.equal(L.fmtAngle(-0.001), '0.00');
  assert.equal(L.fmtAngle(-12.345), '-12.35');
  const p0 = L.tipPoint(0, 50, 22, 52);
  assert.deepEqual([p0.x, p0.y], [50, 74]);
  const p = L.tipPoint(90, 50, 22, 52);          // +B tips toward +X (right)
  assert.ok(Math.abs(p.x - 102) < 1e-9 && Math.abs(p.y - 22) < 1e-9);
  assert.ok(L.tipPoint(-20, 50, 22, 52).x < 50);
});

test('C uses its own objects, limits, index and commands', () => {
  const C = L.AXES.C;
  const s = status({
    gcode_move: { axis_map: { X: 0, Y: 1, Z: 2, E: 3, C: 4, B: 5 } },
    toolhead: { position: [0, 0, 20, 0, 370, -45] },
    motion_report: { live_position: [0, 0, 20, 0, 365, -44] },
    'gcode_macro _TABLE_STATE': { homed: true },
    'gcode_macro _TABLE_PANEL': { axis: 'C', safe_z: 10, min_c: -720, max_c: 720 }
  });
  const v = L.deriveState(s, conn, C);
  assert.deepEqual([v.axis, v.live, v.commanded, v.canMove], ['C', 365, 370, true]);
  assert.equal(L.deriveState(s, conn).live, -44);
  assert.equal(L.parseAngle('500', v.cfg).ok, true);
  assert.equal(L.parseAngle('721', v.cfg).ok, false);
  assert.equal(L.buildCommand('jog', -90, true, C), 'TABLE_JOG DELTA=-90 FORCE=1');
  assert.equal(L.buildCommand('zero', undefined, false, C), 'TABLE_SET_ZERO');
  const u = L.deriveState(status(), conn, C);        // B's homed flag must not unlock C
  assert.equal(u.canMove, false);
  assert.match(u.blockers.join(), /too old/);
});

test('cameras: streams only, in order, buttons only for installed macros', () => {
  const cams = L.camerasFrom([
    { name: 'tilt_panel', service: 'iframe', stream_url: '/tilt/' },
    { name: 'printer_cam2', service: 'mjpegstreamer', stream_url: '/webcam2/?action=stream' },
    { name: 'printer_cam', service: 'mjpegstreamer', stream_url: '/webcam/?action=stream' },
    { name: 'off', enabled: false, service: 'mjpegstreamer', stream_url: '/x' }
  ], ['gcode_macro CAM_WIDE', 'gcode_macro CAM_CLOSEUP', 'gcode_macro CAM_WIDE2']);
  assert.deepEqual(cams.map((c) => c.name), ['printer_cam', 'printer_cam2']);
  assert.deepEqual(cams[0].buttons.map((b) => b[1]), ['CAM_WIDE', 'CAM_CLOSEUP']);
  assert.deepEqual(cams[1].buttons.map((b) => b[1]), ['CAM_WIDE2']);
});

test('errorText strips Klipper "!!"', () => {
  assert.equal(L.errorText({ code: 400, message: '!! TILT jog refused: x' }), 'TILT jog refused: x');
  assert.equal(L.errorText('boom'), 'boom');
  assert.equal(L.errorText({ code: 400, message:
    "Error evaluating 'gcode_macro _TILT_PANEL_GUARD:gcode': gcode.CommandError: TILT jog refused: Z 5.00 is below safe Z 10.0.\n" }),
  'TILT jog refused: Z 5.00 is below safe Z 10.0.');
});
