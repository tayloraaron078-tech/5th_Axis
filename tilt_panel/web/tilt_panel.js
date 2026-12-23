// Tilt (B) / turntable (C) panels, big view and Moonraker websocket client. Logic: tilt_logic.js.
// Page hooks: #panels (axis panels, ?axis=B or ?axis=C shows one), #cams and #estop (view.html only).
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
  let readyTimer = null;
  let panels = [];
  const render = () => panels.forEach((p) => p.render());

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
      loadCams();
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
        const text = line.replace(/^(\/\/|!!)\s*/, '');
        if (text !== line) panels.forEach((p) => { if (text.startsWith(p.ax.prefix)) p.say(text, line.startsWith('!!')); });
        break;
      }
    }
  }

  function setConn (c) {
    conn = Object.assign({}, conn, c);
    render();
  }

  // ------------------------------------------------------------------ one axis panel
  const GAUGE = {
    // seen from the front
    B: { cx: 50, cy: 22, L: 52, svg: `
      <path class="arc" d="M 4 22 A 46 46 0 0 0 96 22"/>
      <line class="bed" x1="2" y1="80" x2="98" y2="80"/>
      <text x="3" y="77" class="lbl">&#8722;X</text>
      <text x="97" y="77" class="lbl" text-anchor="end">+X</text>` },
    // seen from above, front of the printer at the bottom
    C: { cx: 50, cy: 38, L: 30, svg: `
      <circle class="arc" cx="50" cy="38" r="36"/>
      <text x="50" y="81" class="lbl" text-anchor="middle">front</text>` }
  };

  const TEMPLATE = (ax, g) => `
  <header>
    <span data-el="dot" class="dot bad"></span>
    <strong>${ax.title} <span data-el="axis"></span></strong>
    <span data-el="homed" class="chip">--</span>
    <span data-el="pstate" class="chip">--</span>
    <span data-el="busy" class="busy"></span>
  </header>
  <section class="readout">
    <svg data-el="gauge" class="gauge" viewBox="0 0 100 82" aria-hidden="true">${g.svg}
      <line data-el="ghost" class="ghost" x1="${g.cx}" y1="${g.cy}"/>
      <line data-el="needle" class="needle" x1="${g.cx}" y1="${g.cy}"/>
      <circle class="pivot" cx="${g.cx}" cy="${g.cy}" r="4"/>
      <circle data-el="tip" class="tip" r="2.6"/>
    </svg>
    <div class="numbers">
      <div class="big" title="Live position (what the motor is doing now)">
        <span data-el="live">--</span><span class="deg">&deg;</span>
        <span data-el="moving" class="moving" hidden>moving</span>
      </div>
      <div class="small">
        <span title="Commanded: end of the move queue">cmd <b data-el="cmd">--</b>&deg;</span>
        <span data-el="row-gcode" hidden title="G-code angle (offset applied)">G-code <b data-el="gcode">--</b>&deg;</span>
        <span title="Commanded Z">Z <b data-el="z">--</b></span>
      </div>
    </div>
  </section>
  <section data-el="jog" class="jog" aria-label="Jog ${ax.title}"></section>
  <section class="row">
    <input data-el="angle" type="text" inputmode="decimal" placeholder="angle&deg;" aria-label="${ax.title}: go to angle" autocomplete="off">
    <button data-el="go" type="button">Go</button>
    <button data-el="home" type="button" title="${ax.prefix}_HOME">Home</button>
    <button data-el="zero" class="zero" type="button" title="Make the current angle 0 until the next homing">Set 0</button>
  </section>
  <section data-el="force-row" class="force" hidden>
    <label><input data-el="force" type="checkbox"> Force</label>
    <span data-el="zwarn"></span>
  </section>
  <div data-el="blockers" class="blockers" hidden></div>
  <div data-el="msg" class="msg"></div>`;

  function createPanel (key) {
    const ax = L.AXES[key];
    const g = GAUGE[key];
    const root = document.createElement('main');
    root.className = 'panel';
    root.innerHTML = TEMPLATE(ax, g);
    const el = {};
    root.querySelectorAll('[data-el]').forEach((e) => { el[e.dataset.el] = e; });
    let inFlight = 0;
    let homingInFlight = false;
    let zeroArmed = null;
    let view = L.deriveState(status, conn, ax);

    async function send (kind, value) {
      if (inFlight >= MAX_IN_FLIGHT) return say('Busy: wait for the queued moves', true);
      const force = el.force.checked;
      const script = L.buildCommand(kind, value, force, ax);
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
        if (force && kind !== 'jog') el.force.checked = false;
        render();
      }
    }

    function say (text, isError) {
      el.msg.textContent = text;
      el.msg.className = 'msg' + (isError ? ' err' : '');
      el.msg.title = text;
    }

    function render () {
      const v = view = L.deriveState(status, conn, ax);

      el.dot.className = 'dot ' + (conn.connected ? (v.ready ? 'ok' : 'warn') : 'bad');
      el.dot.title = conn.connected ? ('Klipper: ' + v.klippyState) : 'Moonraker: not connected';
      el.axis.textContent = v.axis;
      el.live.textContent = L.fmtAngle(v.live);
      el.cmd.textContent = L.fmtAngle(v.commanded);
      el.z.textContent = v.z === null ? '--' : v.z.toFixed(2);
      el['row-gcode'].hidden = Math.abs(v.offset) < 0.0005;
      el.gcode.textContent = L.fmtAngle(v.gcode);

      const homed = el.homed;
      if (!v.ready) { homed.textContent = '--'; homed.className = 'chip'; }
      else if (homingInFlight) { homed.textContent = 'Homing...'; homed.className = 'chip warn'; }
      else if (v.homed) { homed.textContent = 'Homed'; homed.className = 'chip ok'; }
      else if (status[ax.state] && status[ax.state].homed && !v.registered) {
        homed.textContent = 'Homing...'; homed.className = 'chip warn';
      } else { homed.textContent = 'Not homed'; homed.className = 'chip bad'; }

      el.pstate.textContent = v.printState;
      el.pstate.className = 'chip' + (v.printing ? ' warn' : '');
      el.moving.hidden = !v.moving;

      // gauge
      const tl = L.tipPoint(v.live, g.cx, g.cy, g.L);
      const tc = L.tipPoint(v.commanded, g.cx, g.cy, g.L);
      el.needle.setAttribute('x2', tl.x.toFixed(2));
      el.needle.setAttribute('y2', tl.y.toFixed(2));
      el.tip.setAttribute('cx', tl.x.toFixed(2));
      el.tip.setAttribute('cy', tl.y.toFixed(2));
      el.ghost.setAttribute('x2', tc.x.toFixed(2));
      el.ghost.setAttribute('y2', tc.y.toFixed(2));
      el.gauge.classList.toggle('unknown', v.live === null);

      // controls
      const busy = inFlight >= MAX_IN_FLIGHT;
      el.jog.querySelectorAll('button').forEach((b) => { b.disabled = !v.canMove || busy; });
      el.go.disabled = !v.canMove || busy;
      el.angle.disabled = !v.canMove;
      el.home.disabled = !v.canHome || busy;
      el.zero.disabled = !v.canMove || busy;
      el['force-row'].hidden = !(v.canHome && !v.zSafe);
      if (v.zSafe) el.force.checked = false;
      el.zwarn.textContent = v.zWarning || '';
      el.blockers.textContent = v.blockers.join(' · ');
      el.blockers.hidden = v.blockers.length === 0;
      el.busy.textContent = inFlight ? ('queued ' + inFlight) : '';
    }

    function goTo () {
      const r = L.parseAngle(el.angle.value, view.cfg);
      if (!r.ok) return say(r.error, true);
      send('move', r.value);
    }

    function disarmZero () {
      clearTimeout(zeroArmed);
      zeroArmed = null;
      el.zero.textContent = 'Set 0';
      el.zero.classList.remove('armed');
    }

    const addJog = (d) => {
      const b = document.createElement('button');
      b.type = 'button';
      b.textContent = (d > 0 ? '+' : '−') + Math.abs(d);
      b.title = 'Jog ' + key + ' ' + (d > 0 ? '+' : '') + d + '°';
      b.className = d > 0 ? 'pos' : 'neg';
      b.addEventListener('click', () => send('jog', d));
      el.jog.appendChild(b);
    };
    [...ax.steps].reverse().forEach((s) => addJog(-s));
    ax.steps.forEach((s) => addJog(s));
    el.go.addEventListener('click', goTo);
    el.angle.addEventListener('keydown', (e) => { if (e.key === 'Enter') goTo(); });
    el.home.addEventListener('click', () => send('home'));
    el.zero.addEventListener('click', () => {
      if (zeroArmed) {
        disarmZero();
        return send('zero');
      }
      el.zero.textContent = 'Confirm?';
      el.zero.classList.add('armed');
      say('Click Confirm to make the current angle ' + key + ' = 0 (until the next homing)');
      zeroArmed = setTimeout(disarmZero, 4000);
    });
    return { ax, root, render, say };
  }

  // ------------------------------------------------------------------ cameras (view.html)
  let camsLoaded = false;

  async function loadCams () {
    const box = $('cams');
    if (!box || camsLoaded) return;
    camsLoaded = true;
    try {
      const [w, o] = await Promise.all([rpc('server.webcams.list'), rpc('printer.objects.list')]);
      const cams = L.camerasFrom(w.webcams, o.objects);
      box.replaceChildren(...cams.map(cameraTile));
      if (!cams.length) box.innerHTML = '<div class="none">No cameras found in Fluidd\'s camera list.</div>';
    } catch (e) {
      camsLoaded = false;             // tried again at the next (re)connect
    }
  }

  function cameraTile (cam) {
    const tile = document.createElement('div');
    tile.className = 'cam';
    const img = document.createElement('img');
    img.alt = cam.name;
    img.title = 'Click: this camera only / all cameras';
    const off = document.createElement('div');
    off.className = 'off';
    off.textContent = cam.name + ': no picture, trying again';
    off.hidden = true;
    const load = () => { img.src = cam.url + (cam.url.includes('?') ? '&' : '?') + 't=' + Date.now(); };
    img.addEventListener('load', () => { off.hidden = true; });
    img.addEventListener('error', () => { off.hidden = false; setTimeout(load, 3000); });
    img.addEventListener('click', () => {
      const box = tile.parentElement;
      const solo = !box.classList.contains('solo');
      box.classList.toggle('solo', solo);
      box.querySelectorAll('.cam').forEach((c) => c.classList.toggle('main', solo && c === tile));
    });
    const btns = document.createElement('div');
    btns.className = 'btns';
    cam.buttons.forEach(([label, script]) => {
      const b = document.createElement('button');
      b.type = 'button';
      b.textContent = label;
      b.title = script;
      b.addEventListener('click', () => rpc('printer.gcode.script', { script }).catch((e) => note(L.errorText(e))));
      btns.appendChild(b);
    });
    tile.append(img, off, btns);
    load();
    return tile;
  }

  function note (text) {
    if ($('note')) $('note').textContent = text;
  }

  // ------------------------------------------------------------------ start
  function init () {
    const only = (params.get('axis') || '').toUpperCase();
    panels = (L.AXES[only] ? [only] : Object.keys(L.AXES)).map(createPanel);
    $('panels').append(...panels.map((p) => p.root));
    if ($('estop')) {
      $('estop').addEventListener('click', () => {
        rpc('printer.emergency_stop')
          .then(() => note('Emergency stop sent. Restart the firmware in Fluidd to continue.'))
          .catch((e) => note('EMERGENCY STOP NOT SENT: ' + L.errorText(e)));
      });
    }
    render();
    connect();
  }

  document.addEventListener('DOMContentLoaded', init);
})();
