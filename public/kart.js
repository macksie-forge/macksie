'use strict';
/* TukTukKart — one ridiculous kart, one track, three seats, one driver.
   Solo prototype: you work every seat (Driver drives, Navigator reads
   routes with M, Mechanic spends boost with Space). Real three-member Kin
   multiplayer arrives only through the documented, consent-based invitation
   protocol (docs/KART-MULTIPLAYER.md) — never pretend teammates.
   Physics (stepKart) is pure and unit-tested; rendering is canvas 2D. */
(function (root, factory) {
  if (typeof module !== 'undefined' && module.exports) module.exports = factory();
  else root.TukTukKart = factory();
}(typeof self !== 'undefined' ? self : this, function () {

  // Track: ring road (rounded-rect loop) + a narrow shortcut bridge.
  var TRACK = {
    cx: 480, cy: 300,
    outer: { hx: 350, hy: 190, r: 140 },
    inner: { hx: 258, hy: 98, r: 48 },
    roadHalf: 46,
    bridge: { x0: 468, x1: 492, y0: 122, y1: 478 },
    start: { x: 380, y: 478, heading: 0 },
    gates: [
      { x: 480, y: 112, r: 52 },  // top straight
      { x: 828, y: 300, r: 56 },  // far right
      { x: 620, y: 478, r: 52 },  // bottom straight
      { x: 480, y: 478, r: 44 },  // lantern line (finish)
    ],
  };
  function sdfRoundBox(px, py, hx, hy, r) {
    const qx = Math.abs(px) - (hx - r), qy = Math.abs(py) - (hy - r);
    const ax = Math.max(qx, 0), ay = Math.max(qy, 0);
    return Math.hypot(ax, ay) + Math.min(Math.max(qx, qy), 0) - r;
  }
  function onRoad(x, y) {
    const lx = x - TRACK.cx, ly = y - TRACK.cy;
    if (x >= TRACK.bridge.x0 && x <= TRACK.bridge.x1 && y >= TRACK.bridge.y0 && y <= TRACK.bridge.y1) return true;
    const outsideInner = sdfRoundBox(lx, ly, TRACK.inner.hx, TRACK.inner.hy, TRACK.inner.r) > 0;
    const insideOuter = sdfRoundBox(lx, ly, TRACK.outer.hx, TRACK.outer.hy, TRACK.outer.r) < 0;
    return outsideInner && insideOuter;
  }
  function newKart() {
    return {
      x: TRACK.start.x, y: TRACK.start.y, heading: TRACK.start.heading,
      speed: 0, boost: 100, boosting: false,
      phase: 'ready', // ready|countdown|racing|finished
      countdown: 0, time: 0, nextGate: 0, laps: 0,
    };
  }
  // input: {steer:-1..1, gas:bool, brake:bool, boost:bool}. dt seconds.
  // Returns event strings for the frame: e.g. ['gate','lap','finish'].
  function stepKart(k, input, dt) {
    const ev = [];
    if (k.phase === 'countdown') {
      k.countdown -= dt;
      if (k.countdown <= 0) { k.phase = 'racing'; ev.push('go'); }
      return ev;
    }
    if (k.phase !== 'racing') return ev;
    k.time += dt;
    const wantBoost = !!(input.boost && k.boost > 1);
    k.boosting = wantBoost;
    if (wantBoost) k.boost = Math.max(0, k.boost - 42 * dt);
    else k.boost = Math.min(100, k.boost + 9 * dt);
    const road = onRoad(k.x, k.y);
    const grip = road ? 1 : 0.42; // grass drags — stay on the stones
    const maxSpd = (wantBoost ? 340 : 235) * grip;
    if (input.gas) k.speed = Math.min(maxSpd, k.speed + (wantBoost ? 300 : 185) * grip * dt);
    else if (input.brake) k.speed = Math.max(input.gas ? k.speed : -70, k.speed - 320 * dt);
    else k.speed -= Math.sign(k.speed) * Math.min(Math.abs(k.speed), (road ? 60 : 160) * dt);
    const turn = 2.5 * (k.speed >= 0 ? 1 : -1) * Math.min(1, Math.abs(k.speed) / 120);
    k.heading += (input.steer || 0) * turn * dt;
    k.x += Math.cos(k.heading) * k.speed * dt;
    k.y += Math.sin(k.heading) * k.speed * dt;
    k.x = Math.max(20, Math.min(940, k.x));
    k.y = Math.max(20, Math.min(580, k.y));
    const g = TRACK.gates[k.nextGate];
    if (g && Math.hypot(k.x - g.x, k.y - g.y) < g.r) {
      k.nextGate++;
      ev.push('gate');
      if (k.nextGate >= TRACK.gates.length) {
        k.laps++;
        k.phase = 'finished';
        ev.push('finish');
      }
    }
    return ev;
  }
  function fmtTime(sec) {
    const m = Math.floor(sec / 60), s = sec - m * 60;
    return m + ':' + (s < 10 ? '0' : '') + s.toFixed(1);
  }

  // Documented multiplayer interface (not implemented in this milestone).
  // Real Kin multiplayer will speak these messages over an authenticated
  // channel, with explicit per-seat consent. This object is the contract;
  // nothing in the solo game sends or receives a single packet.
  var NetProtocol = {
    version: 1,
    join: 'kin.kart.invite',    // {kinId, seat, code} — Dispatch invitation, consent required
    claim: 'kin.kart.claim',    // {code, seat} — a consented member takes a seat
    input: 'kin.kart.input',    // {seat, steer, gas, brake, boost, t} — 10Hz, server-reconciled
    state: 'kin.kart.state',    // {karts, time} — host broadcast, solo build ignores it
    implemented: false,
  };

  return { TRACK: TRACK, onRoad: onRoad, newKart: newKart, stepKart: stepKart, fmtTime: fmtTime, NetProtocol: NetProtocol };
}));

/* ---------- page driver (browser only; node require() stops above) ---------- */
(function () {
  if (typeof window === 'undefined' || typeof document === 'undefined') return;
  const canvas = document.getElementById('kart');
  if (!canvas || !window.TukTukKart) return;
  const K = window.TukTukKart;
  const ctx = canvas.getContext('2d');
  const W = 960, H = 600;
  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  const kart = K.newKart();
  const input = { steer: 0, gas: false, brake: false, boost: false, nav: false };
  const keys = {};
  let skid = [];

  const timeEl = document.querySelector('[data-time]');
  const lapEl = document.querySelector('[data-lap]');
  const bestEl = document.querySelector('[data-best]');
  const statusEl = document.querySelector('[data-kart-status]');
  const startBtn = document.querySelector('[data-start]');
  const againBtn = document.querySelector('[data-again]');
  const boostBar = document.querySelector('[data-boostbar]');
  function best() { try { return localStorage.getItem('macksie-kart-best'); } catch { return null; } }
  function showBest() { const b = best(); if (bestEl) bestEl.textContent = 'House record: ' + (b || '—'); }
  showBest();

  function say(t) { if (statusEl) statusEl.textContent = t; }
  function start() {
    Object.assign(kart, K.newKart());
    kart.phase = 'countdown'; kart.countdown = 3;
    startBtn.hidden = true; againBtn.hidden = true;
    say('Lanterns lighting…');
  }
  startBtn.addEventListener('click', start);
  againBtn.addEventListener('click', start);

  window.addEventListener('keydown', (e) => {
    const k = e.key.toLowerCase();
    if (e.target && /input|textarea|select/i.test(e.target.tagName)) return;
    if (['arrowup', 'arrowdown', 'arrowleft', 'arrowright', ' '].includes(k)) e.preventDefault();
    if (k === 'm' && !e.repeat) { input.nav = !input.nav; return; }
    if (k === 'enter' && kart.phase !== 'racing' && kart.phase !== 'countdown') { start(); return; }
    keys[k] = true;
  });
  window.addEventListener('keyup', (e) => { keys[e.key.toLowerCase()] = false; });
  document.querySelectorAll('.kart-touch [data-k]').forEach((b) => {
    const k = b.dataset.k;
    const on = (e) => { e.preventDefault(); setTouch(k, true); };
    const off = (e) => { e.preventDefault(); setTouch(k, false); };
    b.addEventListener('pointerdown', on);
    b.addEventListener('pointerup', off);
    b.addEventListener('pointercancel', off);
    b.addEventListener('pointerleave', off);
  });
  const touch = { left: false, right: false, gas: false, brake: false, boost: false };
  function setTouch(k, v) { touch[k] = v; }
  function poll() {
    input.steer = ((keys.a || keys.arrowleft || touch.left) ? -1 : 0) + ((keys.d || keys.arrowright || touch.right) ? 1 : 0);
    input.gas = !!(keys.w || keys.arrowup || touch.gas);
    input.brake = !!(keys.s || keys.arrowdown || touch.brake);
    input.boost = !!(keys[' '] || touch.boost);
    try {
      const pads = navigator.getGamepads ? navigator.getGamepads() : [];
      for (const g of pads) {
        if (!g || !g.connected) continue;
        if (Math.abs(g.axes[0] || 0) > 0.25) input.steer = g.axes[0];
        const gas = (g.buttons[7] && g.buttons[7].value) || 0, brk = (g.buttons[6] && g.buttons[6].value) || 0;
        if (gas > 0.2) input.gas = true;
        if (brk > 0.2) input.brake = true;
        if (g.buttons[0] && g.buttons[0].pressed) input.boost = true;
      }
    } catch {}
  }

  function fit() {
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const r = canvas.getBoundingClientRect();
    canvas.width = Math.round(r.width * dpr);
    canvas.height = Math.round(r.width * (H / W) * dpr);
    ctx.setTransform(canvas.width / W, 0, 0, canvas.height / H, 0, 0);
  }
  window.addEventListener('resize', fit);

  let last = 0, running = true;
  function frame(t) {
    if (!running) return;
    requestAnimationFrame(frame);
    const dt = Math.min(0.05, (t - last) / 1000 || 0.016);
    last = t;
    if (document.hidden) return;
    poll();
    const ev = K.stepKart(kart, input, dt);
    for (const e of ev) {
      if (e === 'go') say('GO — gates in order, then the lantern line!');
      if (e === 'gate') say('Gate ' + kart.nextGate + ' of 4.');
      if (e === 'finish') {
        say('Finished in ' + K.fmtTime(kart.time) + '. The clock keeps no rank over anyone.');
        try {
          const b = best();
          if (!b || kart.time < parseFloat(b.split('|')[0])) localStorage.setItem('macksie-kart-best', kart.time.toFixed(1) + '|' + K.fmtTime(kart.time));
        } catch {}
        showBest();
        againBtn.hidden = false;
        startBtn.hidden = false;
      }
    }
    if (kart.phase === 'countdown') say('Lanterns lighting… ' + Math.ceil(kart.countdown));
    if (kart.boosting && !reduced && Math.abs(kart.speed) > 40) {
      skid.push({ x: kart.x - Math.cos(kart.heading) * 16, y: kart.y - Math.sin(kart.heading) * 16, life: 0.5 });
    }
    draw(dt);
    if (timeEl) timeEl.textContent = K.fmtTime(kart.time);
    if (lapEl) lapEl.textContent = kart.phase === 'finished' ? 'Finished' : 'Gates ' + kart.nextGate + ' of 4';
    if (boostBar) boostBar.style.width = Math.round(kart.boost) + '%';
  }

  function drawTrack() {
    const T = K.TRACK;
    // grass
    ctx.fillStyle = '#080a10'; ctx.fillRect(0, 0, W, H);
    // road ring
    ctx.beginPath();
    ctx.roundRect(T.cx - T.outer.hx, T.cy - T.outer.hy, T.outer.hx * 2, T.outer.hy * 2, T.outer.r);
    ctx.fillStyle = '#191224'; ctx.fill();
    ctx.beginPath();
    ctx.roundRect(T.cx - T.inner.hx, T.cy - T.inner.hy, T.inner.hx * 2, T.inner.hy * 2, T.inner.r);
    ctx.fillStyle = '#080a10'; ctx.fill();
    // shortcut bridge
    ctx.fillStyle = '#1c132c';
    ctx.fillRect(T.bridge.x0, T.bridge.y0, T.bridge.x1 - T.bridge.x0, T.bridge.y1 - T.bridge.y0);
    ctx.strokeStyle = '#3b206a'; ctx.lineWidth = 2;
    ctx.strokeRect(T.bridge.x0, T.bridge.y0, T.bridge.x1 - T.bridge.x0, T.bridge.y1 - T.bridge.y0);
    // start/finish lantern line
    ctx.fillStyle = '#e9a2bc';
    for (let i = 0; i < 6; i++) ctx.fillRect(468 + (i % 2) * 12, 466 + Math.floor(i / 2) * 12, 12, 12);
    // gates
    T.gates.forEach((g, i) => {
      const done = i < kart.nextGate;
      ctx.strokeStyle = done ? '#8f6ec8' : '#de7199';
      ctx.lineWidth = 3;
      ctx.setLineDash(i === 3 ? [] : [8, 6]);
      ctx.beginPath(); ctx.arc(g.x, g.y, g.r, 0, Math.PI * 2); ctx.stroke();
      ctx.setLineDash([]);
      ctx.fillStyle = done ? '#8f6ec8' : '#e9a2bc';
      ctx.font = '600 20px system-ui,serif'; ctx.textAlign = 'center'; ctx.textBaseline = 'middle';
      ctx.fillText(String(i + 1), g.x, g.y - g.r - 14);
    });
    if (input.nav) {
      // Navigator overlay: route, shortcut, next gate. Information, not control.
      ctx.strokeStyle = 'rgba(228,217,255,.75)'; ctx.lineWidth = 3; ctx.setLineDash([12, 8]);
      ctx.beginPath();
      ctx.roundRect(T.cx - (T.outer.hx + T.inner.hx) / 2, T.cy - (T.outer.hy + T.inner.hy) / 2, T.outer.hx + T.inner.hx, T.outer.hy + T.inner.hy, 90);
      ctx.stroke(); ctx.setLineDash([]);
      const g = T.gates[Math.min(kart.nextGate, T.gates.length - 1)];
      const a = Math.atan2(g.y - kart.y, g.x - kart.x);
      ctx.strokeStyle = '#edb4c9'; ctx.lineWidth = 3;
      ctx.beginPath(); ctx.moveTo(kart.x, kart.y);
      ctx.lineTo(kart.x + Math.cos(a) * 60, kart.y + Math.sin(a) * 60); ctx.stroke();
    }
  }
  function drawKart() {
    const k = kart;
    ctx.save();
    ctx.translate(k.x, k.y);
    ctx.rotate(k.heading);
    // shadow
    ctx.fillStyle = 'rgba(0,0,0,.45)';
    ctx.beginPath(); ctx.ellipse(0, 2, 20, 10, 0, 0, Math.PI * 2); ctx.fill();
    // three wheels (absurd and proud)
    ctx.fillStyle = '#07080d';
    [[10, -10], [10, 10], [-12, 0]].forEach(([wx, wy]) => {
      ctx.beginPath(); ctx.arc(wx, wy, 5, 0, Math.PI * 2); ctx.fill();
      ctx.strokeStyle = '#3b206a'; ctx.lineWidth = 1.5; ctx.stroke();
    });
    // tuk-tuk body: brass-yellow cab, black trim
    ctx.fillStyle = '#c97f4d';
    ctx.strokeStyle = '#0a0c14'; ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.moveTo(18, -9); ctx.lineTo(6, -11); ctx.lineTo(-14, -9); ctx.lineTo(-14, 9); ctx.lineTo(6, 11); ctx.lineTo(18, 9);
    ctx.closePath(); ctx.fill(); ctx.stroke();
    // canopy + tassels
    ctx.fillStyle = '#8a1f26';
    ctx.fillRect(-14, -11, 12, 22);
    ctx.fillStyle = '#e9a2bc';
    for (let i = -8; i <= 8; i += 4) { ctx.beginPath(); ctx.arc(-14, i, 1.6, 0, Math.PI * 2); ctx.fill(); }
    // headlamp
    ctx.fillStyle = k.boosting ? '#f2f0f7' : '#edb4c9';
    ctx.beginPath(); ctx.arc(18, 0, 3.4, 0, Math.PI * 2); ctx.fill();
    if (k.boosting) {
      ctx.fillStyle = 'rgba(255,201,138,.7)';
      ctx.beginPath(); ctx.moveTo(-16, -6); ctx.lineTo(-30 - Math.random() * 8, 0); ctx.lineTo(-16, 6); ctx.closePath(); ctx.fill();
    }
    ctx.restore();
    // skid marks
    skid = skid.filter((s) => (s.life -= 1 / 60) > 0);
    ctx.fillStyle = 'rgba(23,29,48,.6)';
    for (const s of skid) { ctx.beginPath(); ctx.arc(s.x, s.y, 2.4, 0, Math.PI * 2); ctx.fill(); }
  }
  function draw(dt) {
    void dt;
    ctx.clearRect(0, 0, W, H);
    drawTrack();
    drawKart();
    if (kart.phase === 'ready') {
      ctx.fillStyle = 'rgba(10,13,24,.55)'; ctx.fillRect(0, 0, W, H);
      ctx.fillStyle = '#eeecf2'; ctx.font = '600 34px system-ui,serif'; ctx.textAlign = 'center';
      ctx.fillText('TukTukKart', W / 2, H / 2 - 40);
      ctx.font = '17px system-ui,serif'; ctx.fillStyle = '#c4afb7';
      ctx.fillText('Pass the gates in order. Cross the lantern line.', W / 2, H / 2);
      ctx.fillText('Arrows / WASD drive · Space boosts · M shows routes.', W / 2, H / 2 + 30);
    }
    if (kart.phase === 'countdown') {
      ctx.fillStyle = '#edb4c9'; ctx.font = '600 72px system-ui,serif'; ctx.textAlign = 'center';
      ctx.fillText(String(Math.ceil(kart.countdown)), W / 2, H / 2);
    }
  }

  document.querySelector('[data-kart-menu]').addEventListener('click', () => {
    document.querySelector('[data-kart-help]').hidden = false;
  });
  document.querySelector('[data-kart-help-close]').addEventListener('click', () => {
    document.querySelector('[data-kart-help]').hidden = true;
  });
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) { running = false; }
    else { running = true; last = performance.now(); requestAnimationFrame(frame); }
  });
  fit();
  requestAnimationFrame((t) => { last = t; requestAnimationFrame(frame); });
  try { window.__kart = { kart, input, start }; } catch {}
})();
