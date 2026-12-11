// Tilt panel UI + Moonraker websocket client. Logic lives in tilt_logic.js.
(function () {
  'use strict';
  const L = window.TiltLogic;
  const $ = (id) => document.getElementById(id);

  // ws URL: same host as the page (nginx proxies /websocket to Moonraker, as for Fluidd).
  // Override for testing: ?ws=ws://host:7125/websocket
  const params = new URLSearchParams(location.search);
  const WS_URL = params.get('ws') ||
    ((location.protocol === 'https:' ? 'wss://' : 'ws://') + location.host + '/websocket');
  const MAX_IN_FLIGHT = 5;

  let ws = null;
  let nextId = 1;
  const pending = new Map();
  let status = {};
  let conn = { connected: false, klippyState: 'unknown' };
  let inFlight = 0;
  let homingInFlight = false;
  let readyTimer = null;
  let zeroArmed = null;
  let view = L.deriveState(status, conn);

  // ------------------------------------------------------------------ RPC
  function rpc (method, p) {
    return new Promise((resolve, reject) => {
      if (!ws || ws.readyState !== WebSocket.OPEN) return reject(new Error('Not connected'));
      const id = nextId++;
      pending.set(id, { resolve, reject });
      ws.send(JSON.stringify({ jsonrpc: '2.0', method, params: p || {}, id }));
    });
  }

  function connect () {
    setConn({ connected: false });
    try { ws = new WebSocket(WS_URL); } catch (e) { return retry(); }
    ws.onopen = async () => {
      setConn({ connected: true });
      try {
        await rpc('server.connection.identify', {
          client_name: 'tilt-panel', version: '1.0.0', type: 'web', url: 'tilt_panel'
        });
      } catch (e) { /* older Moonraker: not required */ }
      checkKlippy();
    };
    ws.onmessage = (ev) => {
      let msg;
      try { msg = JSON.parse(ev.data); } catch (e) { return; }
      if (msg.id !== undefined && pending.has(msg.id)) {
        const p = pending.get(msg.id);
        pending.delete(msg.id);
        if (msg.error) p.reject(msg.error); else p.resolve(msg.result);
        return;
      }
      onNotify(msg.method, msg.params || []);
    };
    ws.onclose = () => {
      for (const p of pending.values()) p.reject(new Error('Connection closed'));
      pending.clear();
      status = {};
      setConn({ connected: false, klippyState: 'unknown' });
      retry();
    };
    ws.onerror = () => { /* onclose follows */ };
  }

  function retry () {
    setTimeout(connect, 2000);
  }

  async function checkKlippy () {
    clearTimeout(readyTimer);
    try {
      const info = await rpc('server.info');
      setConn({ klippyState: info.klippy_state });
      if (info.klippy_state === 'ready') return subscribe();
    } catch (e) { /* retry below */ }
    readyTimer = setTimeout(checkKlippy, 2000);
  }

  async function subscribe () {
    try {
      const res = await rpc('printer.objects.subscribe', { objects: L.SUBSCRIBE });
      status = L.mergeStatus({}, res.status);
      render();
    } catch (e) {
      readyTimer = setTimeout(checkKlippy, 2000);
    }
  }

  function onNotify (method, p) {
    switch (method) {
      case 'notify_status_update':
        status = L.mergeStatus(status, p[0]);
        render();
        break;
      case 'notify_klippy_ready':
        setConn({ klippyState: 'ready' });
        subscribe();
        break;
      case 'notify_klippy_shutdown':
      case 'notify_klippy_disconnected':
        status = {};
        setConn({ klippyState: method === 'notify_klippy_shutdown' ? 'shutdown' : 'disconnected' });
        checkKlippy();
        break;
      case 'notify_gcode_response': {
        const line = String(p[0] || '');
        if (/^(\/\/|!!)\s*TILT/.test(line)) say(line.replace(/^(\/\/|!!)\s*/, ''), line.startsWith('!!'));
        break;
      }
    }
  }

  function setConn (c) {
    conn = Object.assign({}, conn, c);
    render();
  }

  // ------------------------------------------------------------------ commands
  async function send (kind, value) {
    if (inFlight >= MAX_IN_FLIGHT) return say('Busy: wait for the queued moves', true);
    const force = $('force').checked;
    const script = L.buildCommand(kind, value, force);
    inFlight++;
    if (kind === 'home') homingInFlight = true;
    render();
    say(script);
    try {
      await rpc('printer.gcode.script', { script });
      if (kind !== 'zero') say(script + ': ok');
    } catch (e) {
      say(L.errorText(e), true);
    } finally {
      inFlight--;
      if (kind === 'home') homingInFlight = false;
      if (force && kind !== 'jog') $('force').checked = false;
      render();
    }
  }

  function say (text, isError) {
    const m = $('msg');
    m.textContent = text;
    m.className = 'msg' + (isError ? ' err' : '');
    m.title = text;
  }

  // ------------------------------------------------------------------ render
  function render () {
    view = L.deriveState(status, conn);
    const v = view;

    $('dot').className = 'dot ' + (conn.connected ? (v.ready ? 'ok' : 'warn') : 'bad');
    $('dot').title = conn.connected ? ('Klipper: ' + v.klippyState) : 'Moonraker: not connected';
    $('axis').textContent = v.axis;
    $('live').textContent = L.fmtAngle(v.live);
    $('cmd').textContent = L.fmtAngle(v.commanded);
    $('z').textContent = v.z === null ? '--' : v.z.toFixed(2);
    $('row-gcode').hidden = Math.abs(v.offset) < 0.0005;
    $('gcode').textContent = L.fmtAngle(v.gcode);

    const homed = $('homed');
    if (!v.ready) { homed.textContent = '--'; homed.className = 'chip'; }
    else if (homingInFlight) { homed.textContent = 'Homing...'; homed.className = 'chip warn'; }
    else if (v.homed) { homed.textContent = 'Homed'; homed.className = 'chip ok'; }
    else if (status[L.STATE_MACRO] && status[L.STATE_MACRO].homed && !v.registered) {
      homed.textContent = 'Homing...'; homed.className = 'chip warn';
    } else { homed.textContent = 'Not homed'; homed.className = 'chip bad'; }

    const ps = $('pstate');
    ps.textContent = v.printState;
    ps.className = 'chip' + (v.printing ? ' warn' : '');
    $('moving').hidden = !v.moving;

    // gauge
    const tl = L.tipPoint(v.live === null ? 0 : v.live, 50, 22, 52);
    const tc = L.tipPoint(v.commanded === null ? 0 : v.commanded, 50, 22, 52);
    $('needle').setAttribute('x2', tl.x.toFixed(2));
    $('needle').setAttribute('y2', tl.y.toFixed(2));
    $('tip').setAttribute('cx', tl.x.toFixed(2));
    $('tip').setAttribute('cy', tl.y.toFixed(2));
    $('ghost').setAttribute('x2', tc.x.toFixed(2));
    $('ghost').setAttribute('y2', tc.y.toFixed(2));
    $('gauge').classList.toggle('unknown', v.live === null);

    // controls
    const busy = inFlight >= MAX_IN_FLIGHT;
    document.querySelectorAll('[data-jog]').forEach((b) => { b.disabled = !v.canMove || busy; });
    $('go').disabled = !v.canMove || busy;
    $('angle').disabled = !v.canMove;
    $('home').disabled = !v.canHome || busy;
    $('zero').disabled = !v.canMove || busy;
    $('force-row').hidden = !(v.canHome && !v.zSafe);
    if (v.zSafe) $('force').checked = false;
    $('zwarn').textContent = v.zWarning || '';
    $('blockers').textContent = v.blockers.join(' · ');
    $('blockers').hidden = v.blockers.length === 0;
    $('busy').textContent = inFlight ? ('queued ' + inFlight) : '';
  }

  // ------------------------------------------------------------------ wiring
  function buildJogButtons () {
    const row = $('jog');
    const steps = L.JOG_STEPS;
    const make = (d) => {
      const b = document.createElement('button');
      b.type = 'button';
      b.dataset.jog = String(d);
      b.textContent = (d > 0 ? '+' : '−') + Math.abs(d);
      b.title = 'Jog ' + view.axis + ' ' + (d > 0 ? '+' : '') + d + '°';
      b.className = d > 0 ? 'pos' : 'neg';
      b.addEventListener('click', () => send('jog', d));
      row.appendChild(b);
    };
    [...steps].reverse().forEach((s) => make(-s));
    steps.forEach((s) => make(s));
  }

  function goTo () {
    const r = L.parseAngle($('angle').value, view.cfg);
    if (!r.ok) return say(r.error, true);
    send('move', r.value);
  }

  function init () {
    buildJogButtons();
    $('go').addEventListener('click', goTo);
    $('angle').addEventListener('keydown', (e) => { if (e.key === 'Enter') goTo(); });
    $('home').addEventListener('click', () => send('home'));
    $('zero').addEventListener('click', () => {
      const btn = $('zero');
      if (zeroArmed) {
        clearTimeout(zeroArmed);
        zeroArmed = null;
        btn.textContent = 'Set 0';
        btn.classList.remove('armed');
        return send('zero');
      }
      btn.textContent = 'Confirm?';
      btn.classList.add('armed');
      say('Click Confirm to make the current angle B = 0 (until the next homing)');
      zeroArmed = setTimeout(() => {
        zeroArmed = null;
        btn.textContent = 'Set 0';
        btn.classList.remove('armed');
      }, 4000);
    });
    render();
    connect();
  }

  document.addEventListener('DOMContentLoaded', init);
})();
