// Tilt panel logic: no DOM, so it can be unit-tested with node --test.
// Reads only stock Klipper status objects (see klipper/tilt_panel.cfg header).
(function (root) {
  'use strict';

  const PANEL_MACRO = 'gcode_macro _TILT_PANEL';
  const STATE_MACRO = 'gcode_macro _TILT_STATE';

  // Moonraker printer.objects.subscribe payload. null = all fields.
  const SUBSCRIBE = {
    webhooks: ['state', 'state_message'],
    print_stats: ['state'],
    toolhead: ['position', 'homed_axes'],
    gcode_move: ['gcode_position', 'position', 'axis_map'],
    motion_report: ['live_position'],
    [STATE_MACRO]: ['homed'],
    [PANEL_MACRO]: null
  };

  const DEFAULT_CFG = {
    axis: 'B', safe_z: 10, min_b: -90, max_b: 90, max_jog: 30, speed: 20
  };

  const JOG_STEPS = [0.1, 1, 5, 15];

  // Moonraker sends only changed fields; merge them per object.
  function mergeStatus (status, update) {
    const out = Object.assign({}, status);
    for (const [name, fields] of Object.entries(update || {})) {
      out[name] = Object.assign({}, out[name] || {}, fields || {});
    }
    return out;
  }

  function num (v) {
    return (typeof v === 'number' && Number.isFinite(v)) ? v : null;
  }

  function deriveState (status, conn) {
    status = status || {};
    conn = conn || {};
    const panel = status[PANEL_MACRO];
    const cfg = Object.assign({}, DEFAULT_CFG);
    if (panel) {
      for (const k of Object.keys(DEFAULT_CFG)) {
        if (panel[k] !== undefined && panel[k] !== null) cfg[k] = panel[k];
      }
    }
    const axis = String(cfg.axis || 'B').toUpperCase();
    const gm = status.gcode_move || {};
    const th = status.toolhead || {};
    const mr = status.motion_report || {};
    const idx = (gm.axis_map && Number.isInteger(gm.axis_map[axis])) ? gm.axis_map[axis] : null;
    const at = (arr) => (idx !== null && Array.isArray(arr) && arr.length > idx) ? num(arr[idx]) : null;

    const registered = idx !== null;
    const commanded = at(th.position);
    const live = at(mr.live_position);
    const gcode = at(gm.gcode_position);
    const tiltState = status[STATE_MACRO];
    const homed = !!(tiltState && tiltState.homed) && registered;
    const printState = (status.print_stats && status.print_stats.state) || 'unknown';
    const printing = printState === 'printing' || printState === 'paused';
    const klippyState = (status.webhooks && status.webhooks.state) || conn.klippyState || 'unknown';
    const ready = !!conn.connected && klippyState === 'ready';
    const homedAxes = th.homed_axes || '';
    const zHomed = homedAxes.indexOf('z') >= 0;
    const z = Array.isArray(th.position) ? num(th.position[2]) : null;
    const zSafe = zHomed && z !== null && z >= cfg.safe_z;

    const blockers = [];
    if (!conn.connected) blockers.push('Not connected to Moonraker');
    else if (klippyState !== 'ready') blockers.push('Klipper is ' + klippyState);
    else {
      if (!panel) blockers.push('tilt_panel.cfg is not included in printer.cfg');
      if (!tiltState) blockers.push('[gcode_macro _TILT_STATE] not found');
      if (printing) blockers.push('Read-only: a print is ' + printState);
    }
    const canHome = ready && !!panel && !printing;
    const canMove = canHome && homed;
    if (canHome && !homed) blockers.push(registered ? 'B is not homed' : 'B is not homed (home it first)');

    let zWarning = null;
    if (canHome && !zSafe) {
      zWarning = zHomed
        ? 'Z ' + (z === null ? '?' : z.toFixed(2)) + ' is below safe Z ' + cfg.safe_z + ': moves need Force'
        : 'Z is not homed: moves need Force (check the head is clear)';
    }

    return {
      cfg, axis, axisIndex: idx, registered, live, commanded, gcode,
      offset: (commanded !== null && gcode !== null) ? commanded - gcode : 0,
      homed, printState, printing, klippyState, ready, panelInstalled: !!panel,
      zHomed, z, zSafe, zWarning, canHome, canMove, blockers,
      moving: live !== null && commanded !== null && Math.abs(live - commanded) > 0.005
    };
  }

  function fmtNum (v) {
    // short, no trailing zeros, never exponent notation
    return String(Number(Number(v).toFixed(4)));
  }

  function buildCommand (kind, value, force) {
    const f = force ? ' FORCE=1' : '';
    switch (kind) {
      case 'jog': return 'TILT_JOG DELTA=' + fmtNum(value) + f;
      case 'move': return 'TILT_MOVE ANGLE=' + fmtNum(value) + f;
      case 'home': return 'TILT_HOME' + f;
      case 'zero': return 'TILT_SET_ZERO';
      case 'status': return 'TILT_STATUS';
      default: throw new Error('unknown command ' + kind);
    }
  }

  // Client-side pre-check for the Go-to box. The host re-checks everything.
  function parseAngle (text, cfg) {
    cfg = cfg || DEFAULT_CFG;
    const s = String(text == null ? '' : text).trim().replace(',', '.');
    if (!/^[-+]?(\d+\.?\d*|\.\d+)$/.test(s)) return { ok: false, error: 'Enter an angle in degrees' };
    const v = parseFloat(s);
    if (v < cfg.min_b || v > cfg.max_b) {
      return { ok: false, error: 'Outside ' + cfg.min_b + '..' + cfg.max_b + ' deg' };
    }
    return { ok: true, value: v };
  }

  function fmtAngle (v, digits) {
    if (v === null || v === undefined) return '--';
    const d = digits === undefined ? 2 : digits;
    const s = v.toFixed(d);
    return (s === (-0).toFixed(d) || /^-0\.?0*$/.test(s)) ? (0).toFixed(d) : s;
  }

  // Nozzle drawing: pivot at (cx, cy), tip L below at B = 0, +B tips toward +X.
  function tipPoint (angleDeg, cx, cy, L) {
    const r = (angleDeg || 0) * Math.PI / 180;
    return { x: cx + L * Math.sin(r), y: cy + L * Math.cos(r) };
  }

  // Moonraker reports errors from printer.gcode.script as JSON-RPC errors.
  function errorText (err) {
    if (!err) return 'Unknown error';
    const m = (typeof err === 'string') ? err : (err.message || JSON.stringify(err));
    // Klipper wraps action_raise_error as
    // "Error evaluating 'gcode_macro X:gcode': gcode.CommandError: <msg>"
    return m.replace(/^!!\s*/, '')
      .replace(/^Error evaluating '[^']*':\s*(\w+\.)?CommandError:\s*/, '')
      .trim();
  }

  const api = {
    SUBSCRIBE, DEFAULT_CFG, JOG_STEPS, PANEL_MACRO, STATE_MACRO,
    mergeStatus, deriveState, buildCommand, parseAngle, fmtAngle, tipPoint, errorText
  };
  if (typeof module !== 'undefined' && module.exports) module.exports = api;
  else root.TiltLogic = api;
})(typeof window !== 'undefined' ? window : globalThis);
