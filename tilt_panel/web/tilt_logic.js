// Tilt (B) and turntable (C) panel logic: no DOM, so it can be unit-tested with node --test.
// Reads only stock Klipper status objects (see klipper/tilt_panel.cfg header).
(function (root) {
  'use strict';

  const PANEL_MACRO = 'gcode_macro _TILT_PANEL';
  const STATE_MACRO = 'gcode_macro _TILT_STATE';
  const TABLE_PANEL_MACRO = 'gcode_macro _TABLE_PANEL';
  const TABLE_STATE_MACRO = 'gcode_macro _TABLE_STATE';

  // Moonraker printer.objects.subscribe payload. null = all fields.
  const SUBSCRIBE = {
    webhooks: ['state', 'state_message'],
    print_stats: ['state'],
    toolhead: ['position', 'homed_axes'],
    gcode_move: ['gcode_position', 'position', 'axis_map'],
    motion_report: ['live_position'],
    [STATE_MACRO]: ['homed'],
    [PANEL_MACRO]: null,
    [TABLE_STATE_MACRO]: ['homed'],
    [TABLE_PANEL_MACRO]: null
  };

  const DEFAULT_CFG = {
    axis: 'B', safe_z: 10, min_b: -90, max_b: 90, max_jog: 30, speed: 20
  };

  const JOG_STEPS = [0.1, 1, 5, 15];

  // One entry per panel. prefix = first word of the macros and of their messages.
  const AXES = {
    B: { title: 'Tilt', prefix: 'TILT', panel: PANEL_MACRO, state: STATE_MACRO, defaults: DEFAULT_CFG, steps: JOG_STEPS },
    C: {
      title: 'Table', prefix: 'TABLE', panel: TABLE_PANEL_MACRO, state: TABLE_STATE_MACRO,
      defaults: { axis: 'C', safe_z: 10, min_c: -720, max_c: 720, max_jog: 90, speed: 30 },
      steps: [1, 5, 15, 90]
    }
  };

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

  function deriveState (status, conn, ax) {
    ax = ax || AXES.B;
    status = status || {};
    conn = conn || {};
    const panel = status[ax.panel];
    const cfg = Object.assign({}, ax.defaults);
    if (panel) {
      for (const k of Object.keys(ax.defaults)) {
        if (panel[k] !== undefined && panel[k] !== null) cfg[k] = panel[k];
      }
    }
    const axis = String(cfg.axis).toUpperCase();
    const gm = status.gcode_move || {};
    const th = status.toolhead || {};
    const mr = status.motion_report || {};
    const idx = (gm.axis_map && Number.isInteger(gm.axis_map[axis])) ? gm.axis_map[axis] : null;
    const at = (arr) => (idx !== null && Array.isArray(arr) && arr.length > idx) ? num(arr[idx]) : null;

    const registered = idx !== null;
    const commanded = at(th.position);
    const live = at(mr.live_position);
    const gcode = at(gm.gcode_position);
    const axState = status[ax.state];
    const homed = !!(axState && axState.homed) && registered;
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
      if (!panel) {
        blockers.push(status[PANEL_MACRO]
          ? 'the installed tilt_panel.cfg is too old: no [' + ax.panel + ']'
          : 'tilt_panel.cfg is not included in printer.cfg');
      }
      if (!axState) blockers.push('[' + ax.state + '] not found');
      if (printing) blockers.push('Read-only: a print is ' + printState);
    }
    const canHome = ready && !!panel && !printing;
    const canMove = canHome && homed;
    if (canHome && !homed) blockers.push(axis + ' is not homed');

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

  function buildCommand (kind, value, force, ax) {
    const p = (ax || AXES.B).prefix;
    const f = force ? ' FORCE=1' : '';
    switch (kind) {
      case 'jog': return p + '_JOG DELTA=' + fmtNum(value) + f;
      case 'move': return p + '_MOVE ANGLE=' + fmtNum(value) + f;
      case 'home': return p + '_HOME' + f;
      case 'zero': return p + '_SET_ZERO';
      case 'status': return p + '_STATUS';
      default: throw new Error('unknown command ' + kind);
    }
  }

  // Client-side pre-check for the Go-to box. The host re-checks everything.
  function parseAngle (text, cfg) {
    cfg = cfg || DEFAULT_CFG;
    const s = String(text == null ? '' : text).trim().replace(',', '.');
    if (!/^[-+]?(\d+\.?\d*|\.\d+)$/.test(s)) return { ok: false, error: 'Enter an angle in degrees' };
    const v = parseFloat(s);
    const a = String(cfg.axis || 'B').toLowerCase();
    const lo = cfg['min_' + a];
    const hi = cfg['max_' + a];
    if (v < lo || v > hi) {
      return { ok: false, error: 'Outside ' + lo + '..' + hi + ' deg' };
    }
    return { ok: true, value: v };
  }

  function fmtAngle (v, digits) {
    if (v === null || v === undefined) return '--';
    const d = digits === undefined ? 2 : digits;
    const s = v.toFixed(d);
    return (s === (-0).toFixed(d) || /^-0\.?0*$/.test(s)) ? (0).toFixed(d) : s;
  }

  // Point at distance L from (cx, cy), straight down at 0, turning counterclockwise on screen.
  // B, seen from the front: +B tips toward +X. C, seen from above: 0 = front, + = counterclockwise.
  function tipPoint (angleDeg, cx, cy, L) {
    const r = (angleDeg || 0) * Math.PI / 180;
    return { x: cx + L * Math.sin(r), y: cy + L * Math.cos(r) };
  }

  // Cameras for the big view: Fluidd's own list, minus embedded pages like this panel.
  // printer_cam -> CAM_WIDE / CAM_CLOSEUP, printer_cam2 -> CAM_WIDE2 / CAM_CLOSEUP2 (if installed).
  function camerasFrom (webcams, objects) {
    const have = new Set((objects || []).map((o) => o.toUpperCase()));
    return (webcams || [])
      .filter((w) => w.enabled !== false && /^mjpegstreamer/.test(w.service) && w.stream_url)
      .sort((a, b) => a.name.localeCompare(b.name))
      .map((w) => {
        const n = (/\d+$/.exec(w.name) || [''])[0];
        return {
          name: w.name,
          url: w.stream_url,
          buttons: [['Wide', 'CAM_WIDE' + n], ['Close-up', 'CAM_CLOSEUP' + n]]
            .filter((b) => have.has('GCODE_MACRO ' + b[1]))
        };
      });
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
    SUBSCRIBE, DEFAULT_CFG, JOG_STEPS, PANEL_MACRO, STATE_MACRO, AXES,
    camerasFrom, mergeStatus, deriveState, buildCommand, parseAngle, fmtAngle, tipPoint, errorText
  };
  if (typeof module !== 'undefined' && module.exports) module.exports = api;
  else root.TiltLogic = api;
})(typeof window !== 'undefined' ? window : globalThis);
