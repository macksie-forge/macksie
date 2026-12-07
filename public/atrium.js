'use strict';
/* The Atrium — a small walkable observatory. Canvas 2D, no dependencies.
   Doors open real Macksie features; the floor reacts to real world data.
   NPCs are plainly fictional. Nothing here fakes community activity. */
(function () {
  const canvas = document.getElementById('atrium');
  if (!canvas) return;
  const ctx = canvas.getContext('2d');
  const W = 960, H = 600;
  const MAP = { w: 1600, h: 1200 };
  const reduced0 = window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  // The eight doors. view: realm.html#/view. page: plain link.
  const DOORS = [
    { id: 'begin', name: 'Begin', sub: 'the caterpillar', view: null, page: '/', angle: -Math.PI / 2 },
    { id: 'accords', name: 'Accords', sub: 'seven stones', view: null, page: '/accords.html', angle: -Math.PI / 2 + Math.PI / 4 },
    { id: 'dispatch', name: 'Dispatch', sub: 'letters & threads', view: 'dispatch', angle: 0 },
    { id: 'commons', name: 'Commons', sub: 'the library', view: 'commons', angle: Math.PI / 4 },
    { id: 'kin', name: 'Kin', sub: 'companions', view: 'kin', angle: Math.PI / 2 },
    { id: 'glass', name: 'Glass', sub: 'butterfly & worlds', view: 'glass', angle: Math.PI / 2 + Math.PI / 4 },
    { id: 'forge', name: 'Forge', sub: 'work & making', view: 'forge', angle: Math.PI },
    { id: 'melee', name: 'Melee', sub: 'kart games', view: null, page: '/kart.html', angle: -Math.PI / 2 - Math.PI / 4 },
  ];
  const LETTERS = ['M', 'A', 'C', 'K', 'S', 'I', 'E'];
  const NPCS = [
    { name: 'Archivist Moth', x: 700, y: 560, line: 'I shelve only what really happened. The books glow when someone asks something true.', home: { x: 700, y: 560 } },
    { name: 'Lantern Warden', x: 920, y: 660, line: 'The lamps burn brighter when a Keep raises a doorway. None of us are members — we are furniture that talks.', home: { x: 920, y: 660 } },
  ];
  const CLOAKS = [
    { id: 'brass', c: '#c97f4d' },
    { id: 'teal', c: '#8f6ec8' },
    { id: 'rust', c: '#df779d' },
  ];

  const store = {
    load() { try { return JSON.parse(localStorage.getItem('macksie-atrium') || '{}'); } catch { return {}; } },
    save(s) { try { localStorage.setItem('macksie-atrium', JSON.stringify(s)); } catch {} },
  };
  const saved = store.load() || {};
  const player = {
    x: typeof saved.x === 'number' ? saved.x : 800,
    y: typeof saved.y === 'number' ? saved.y : 640,
    r: 15, dir: 1, moving: false, idle: 0,
    cloak: CLOAKS.some((c) => c.id === saved.cloak) ? saved.cloak : 'brass',
  };
  let gentle = reduced0 || saved.motion === 'gentle';
  const cam = { x: player.x, y: player.y };
  const keys = {};
  const joy = { x: 0, y: 0, on: false };
  let actEdge = false;

  // Buildings ring the plaza; doors face the center.
  const CX = 800, CY = 600, RING = 430, BW = 190, BH = 150;
  DOORS.forEach((d) => {
    d.bx = CX + Math.cos(d.angle) * RING - BW / 2;
    d.by = CY + Math.sin(d.angle) * RING - BH / 2;
    d.dx = CX + Math.cos(d.angle) * (RING - BW / 2 - 30);
    d.dy = CY + Math.sin(d.angle) * (RING - BH / 2 - 30);
    d.glow = 0;
  });
  const ARCHES = LETTERS.map((L, i) => ({ L, x: 480 + i * 107, y: 96 }));

  function rects() { return DOORS.map((d) => ({ x: d.bx, y: d.by, w: BW, h: BH })); }
  function collide(p) {
    // map bounds, then building walls (axis-separated resolve)
    p.x = Math.max(40 + p.r, Math.min(MAP.w - 40 - p.r, p.x));
    p.y = Math.max(120 + p.r, Math.min(MAP.h - 40 - p.r, p.y));
    for (const r of rects()) {
      const nx = Math.max(r.x, Math.min(p.x, r.x + r.w));
      const ny = Math.max(r.y, Math.min(p.y, r.y + r.h));
      const dx = p.x - nx, dy = p.y - ny, d2 = dx * dx + dy * dy;
      if (d2 < p.r * p.r) {
        if (d2 === 0) { p.y = r.y - p.r; continue; }
        const d = Math.sqrt(d2), push = (p.r - d) / d;
        // slide: resolve along the smaller penetration axis
        if (Math.abs(dx) > Math.abs(dy)) p.x += dx * push;
        else p.y += dy * push;
      }
    }
  }

  function readGamepad() {
    try {
      const pads = navigator.getGamepads ? navigator.getGamepads() : [];
      for (const g of pads) {
        if (!g || !g.connected) continue;
        const ax = g.axes[0] || 0, ay = g.axes[1] || 0;
        if (Math.abs(ax) > 0.25 || Math.abs(ay) > 0.25) return { x: ax, y: ay, btn: !!(g.buttons[0] && g.buttons[0].pressed) };
        if (g.buttons[0] && g.buttons[0].pressed) return { x: 0, y: 0, btn: true };
      }
    } catch {}
    return null;
  }

  let last = 0, running = true, tGlobal = 0;
  function frame(t) {
    if (!running) return;
    requestAnimationFrame(frame);
    const dt = Math.min(0.05, (t - last) / 1000 || 0.016);
    last = t;
    if (!document.hidden) { tGlobal += dt; step(dt); draw(); }
  }

  function step(dt) {
    let ix = 0, iy = 0;
    if (keys.a || keys.arrowleft) ix -= 1;
    if (keys.d || keys.arrowright) ix += 1;
    if (keys.w || keys.arrowup) iy -= 1;
    if (keys.s || keys.arrowdown) iy += 1;
    if (joy.on) { ix += joy.x; iy += joy.y; }
    const pad = readGamepad();
    let padBtn = false;
    if (pad) { ix += pad.x; iy += pad.y; padBtn = pad.btn; }
    const mag = Math.hypot(ix, iy);
    player.moving = mag > 0.15;
    if (player.moving) {
      const sp = 265 * dt / Math.max(1, mag > 1 ? mag : 1);
      player.x += ix * sp; player.y += iy * sp;
      if (Math.abs(ix) > 0.2) player.dir = ix > 0 ? 1 : -1;
      player.idle = 0;
    } else {
      player.idle += dt;
    }
    collide(player);
    // camera follows (snaps when gentle)
    if (gentle) { cam.x = player.x; cam.y = player.y; }
    else { cam.x += (player.x - cam.x) * Math.min(1, dt * 5); cam.y += (player.y - cam.y) * Math.min(1, dt * 5); }
    // npc wander
    NPCS.forEach((n, i) => {
      if (gentle) return;
      n.wt = (n.wt || 0) - dt;
      if (n.wt <= 0) {
        n.wt = 4 + Math.random() * 5;
        n.tx = n.home.x + (Math.random() - 0.5) * 160;
        n.ty = n.home.y + (Math.random() - 0.5) * 120;
      }
      if (n.tx !== undefined) {
        const dx = n.tx - n.x, dy = n.ty - n.y, d = Math.hypot(dx, dy);
        if (d > 6) { n.x += dx / d * 34 * dt; n.y += dy / d * 34 * dt; }
      }
      n.ph = (n.ph || 0) + dt;
    });
    // action edge
    const want = !!(keys.e || padBtn || actEdge);
    if (want && !step._act) interact();
    step._act = want;
    actEdge = false;
    // autosave position every few seconds while moving
    step._sv = (step._sv || 0) + dt;
    if (step._sv > 4) { step._sv = 0; store.save({ x: Math.round(player.x), y: Math.round(player.y), cloak: player.cloak, motion: gentle ? 'gentle' : 'full' }); }
  }

  const world = { books: [], doorways: [], buildings: [], lights: [], events: [], genesis: null };
  const whereEl = document.querySelector('[data-where]');
  const noteEl = document.querySelector('[data-world-note]');

  function nearest() {
    let best = null, bd = 110;
    for (const d of DOORS) {
      const dist = Math.hypot(player.x - d.dx, player.y - d.dy);
      if (dist < bd) { bd = dist; best = { kind: 'door', ref: d }; }
    }
    NPCS.forEach((n) => {
      const dist = Math.hypot(player.x - n.x, player.y - n.y);
      if (dist < bd) { bd = dist; best = { kind: 'npc', ref: n }; }
    });
    ARCHES.forEach((a) => {
      const dist = Math.hypot(player.x - a.x, player.y - (a.y + 40));
      if (dist < bd) { bd = dist; best = { kind: 'arch', ref: a }; }
    });
    return best;
  }

  function doorTarget(d) { return d.view ? '/realm.html#/' + d.view : d.page; }
  function interact() {
    const n = nearest();
    if (!n) return;
    if (n.kind === 'door') openDoor(n.ref);
    else if (n.kind === 'npc') talk(n.ref);
    else archRead(n.ref);
  }

  async function liveFor(d) {
    // Real, permission-filtered snippets only. Guests see public records.
    try {
      if (d.id === 'accords') {
        const g = world.genesis || (await (await fetch('/api/v1/genesis')).json()).genesis;
        world.genesis = g;
        const pend = g.letters.filter((l) => l.status === 'pending').length;
        return 'Seven stones stand; ' + pend + ' of 7 inscriptions await ratification. Genesis hash ' + g.hash.slice(0, 12) + '… — immutable.';
      }
      if (d.id === 'dispatch') {
        const h = await (await fetch('/api/v1/health')).json();
        return 'Dispatch is ' + (h.ok ? 'awake' : 'quiet') + ' (build ' + h.version + '). Letters, questions, and threads live here.';
      }
      if (d.id === 'commons') {
        if (!world.books.length) return 'The shelves wait for the first public question.';
        const b = world.books[0];
        return world.books.length + ' open scrolls. Newest: “' + b.text.slice(0, 90) + '” (' + b.replies + ' replies).';
      }
      if (d.id === 'kin') return 'Kin gather in threes and bridge by mutual agreement. Sign in to gather your own.';
      if (d.id === 'glass') return 'Your butterfly, your perspectives, your discoveries. Sign in to see your world.';
      if (d.id === 'forge') {
        return world.buildings.length ? world.buildings.length + ' finished works stand: ' + world.buildings.slice(-3).map((t) => t.title).join('; ') + '.' : 'No finished work yet. Architects raise buildings here.';
      }
      if (d.id === 'melee') {
        let best = null;
        try { best = localStorage.getItem('macksie-kart-best'); } catch {}
        return 'TukTukKart waits: one kart, one track, three seats.' + (best ? ' House record: ' + best + '.' : ' No timed lap yet.');
      }
      return 'Every visitor begins here, with the caterpillar. Your choices are kept on this device.';
    } catch { return 'The rooms beyond are quiet right now. The door still opens.'; }
  }

  async function openDoor(d) {
    const panel = document.querySelector('[data-panel]');
    document.querySelector('[data-panel-title]').textContent = d.name + ' — ' + d.sub;
    document.querySelector('[data-panel-body]').textContent = 'Listening…';
    document.querySelector('[data-panel-open]').href = doorTarget(d);
    document.querySelector('[data-panel-open]').textContent = 'Open ' + d.name;
    panel.hidden = false;
    hideNpc();
    document.querySelector('[data-panel-body]').textContent = await liveFor(d);
    const btn = document.querySelector('[data-panel-close]');
    if (btn) btn.focus({ preventScroll: true });
  }
  function hidePanel() { document.querySelector('[data-panel]').hidden = true; }
  function talk(n) {
    hidePanel();
    document.querySelector('[data-npc-name]').textContent = n.name;
    document.querySelector('[data-npc-line]').textContent = n.line;
    document.querySelector('[data-npc]').hidden = false;
  }
  function hideNpc() { document.querySelector('[data-npc]').hidden = true; }
  async function archRead(a) {
    hidePanel();
    let g = world.genesis;
    if (!g) { try { g = (await (await fetch('/api/v1/genesis')).json()).genesis; world.genesis = g; } catch {} }
    document.querySelector('[data-npc-name]').textContent = 'Stone ' + a.L;
    document.querySelector('[data-npc-line]').textContent = g
      ? a.L + ' — PENDING RATIFICATION. ' + (g.letters.find((s) => s.letter === a.L) || {}).note
      : 'The stone is still listening for its founding words.';
    document.querySelector('[data-npc]').hidden = false;
  }

  /* ---------- drawing: original procedural observatory ---------- */
  function fit() {
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const r = canvas.getBoundingClientRect();
    canvas.width = Math.round(r.width * dpr);
    canvas.height = Math.round(r.width * (H / W) * dpr);
    ctx.setTransform(canvas.width / W, 0, 0, canvas.height / H, 0, 0);
  }
  function cloakColor() { const c = CLOAKS.find((x) => x.id === player.cloak); return c ? c.c : '#c97f4d'; }

  function draw() {
    const ox = W / 2 - cam.x, oy = H / 2 - cam.y;
    ctx.save();
    ctx.clearRect(0, 0, W, H);
    ctx.fillStyle = '#040507';
    ctx.fillRect(0, 0, W, H);
    ctx.translate(Math.round(ox), Math.round(oy));
    drawFloor();
    drawArches();
    drawDoorways();
    DOORS.forEach(drawBuilding);
    NPCS.forEach(drawNpc);
    drawPlayer();
    drawCompanion();
    if (!gentle) drawMotes();
    ctx.restore();
    // prompt
    const n = nearest();
    if (whereEl) {
      whereEl.textContent = n
        ? (n.kind === 'door' ? n.ref.name + ' — press E' : n.kind === 'npc' ? n.ref.name + ' (a fictional character) — press E' : 'Stone ' + n.ref.L + ' — press E')
        : 'The observatory floor';
    }
  }

  function drawFloor() {
    ctx.strokeStyle = '#10131e';
    ctx.lineWidth = 2;
    for (let x = 0; x <= MAP.w; x += 80) { ctx.beginPath(); ctx.moveTo(x, 0); ctx.lineTo(x, MAP.h); ctx.stroke(); }
    for (let y = 0; y <= MAP.h; y += 80) { ctx.beginPath(); ctx.moveTo(0, y); ctx.lineTo(MAP.w, y); ctx.stroke(); }
    // plaza rotunda + brass ring
    ctx.beginPath(); ctx.arc(CX, CY, 220, 0, Math.PI * 2);
    ctx.fillStyle = '#07090e'; ctx.fill();
    ctx.lineWidth = 5; ctx.strokeStyle = '#3b206a'; ctx.stroke();
    ctx.beginPath(); ctx.arc(CX, CY, 196, 0, Math.PI * 2);
    ctx.lineWidth = 2; ctx.strokeStyle = '#23163a'; ctx.stroke();
    // cosmic inlay: thin star-lines
    ctx.strokeStyle = '#232530'; ctx.lineWidth = 1.5;
    for (let i = 0; i < 8; i++) {
      const a = i / 8 * Math.PI * 2 + tGlobal * 0.01;
      ctx.beginPath(); ctx.moveTo(CX + Math.cos(a) * 40, CY + Math.sin(a) * 40);
      ctx.lineTo(CX + Math.cos(a) * 190, CY + Math.sin(a) * 190); ctx.stroke();
    }
  }
  function drawArches() {
    ARCHES.forEach((a) => {
      ctx.fillStyle = '#0a0c14';
      ctx.strokeStyle = '#3b206a';
      ctx.lineWidth = 3;
      ctx.beginPath();
      ctx.moveTo(a.x - 26, a.y + 44);
      ctx.lineTo(a.x - 26, a.y);
      ctx.arc(a.x, a.y, 26, Math.PI, 0);
      ctx.lineTo(a.x + 26, a.y + 44);
      ctx.closePath(); ctx.fill(); ctx.stroke();
      ctx.fillStyle = '#e9a2bc';
      ctx.font = '600 30px system-ui,serif';
      ctx.textAlign = 'center'; ctx.textBaseline = 'middle';
      ctx.fillText(a.L, a.x, a.y + 18);
    });
  }
  function drawDoorways() {
    // Real Keeps raise real doorway arches beside the plaza gate.
    const list = world.doorways.slice(0, 4);
    list.forEach((k, i) => {
      const x = CX - 260 + i * 90, y = CY + 300;
      ctx.strokeStyle = '#de7199';
      ctx.lineWidth = 3;
      ctx.beginPath();
      ctx.moveTo(x - 20, y);
      ctx.lineTo(x - 20, y - 34);
      ctx.arc(x, y - 34, 20, Math.PI, 0);
      ctx.lineTo(x + 20, y);
      ctx.stroke();
    });
  }
  function drawBuilding(d) {
    const bob = gentle ? 0 : Math.sin(tGlobal * 1.2 + d.angle * 3) * 2;
    ctx.fillStyle = '#090a10';
    ctx.strokeStyle = d.glow > 0 ? '#de7199' : '#23163a';
    ctx.lineWidth = d.glow > 0 ? 4 : 2.5;
    ctx.beginPath(); ctx.rect(d.bx, d.by + bob, BW, BH); ctx.fill(); ctx.stroke();
    // roofline + brass lamp
    ctx.fillStyle = '#0a0e1c';
    ctx.fillRect(d.bx - 8, d.by + bob - 14, BW + 16, 16);
    const lx = d.bx + BW / 2, ly = d.by + bob - 22;
    ctx.fillStyle = d.glow > 0 ? '#edb4c9' : '#3b206a';
    ctx.beginPath(); ctx.arc(lx, ly, 6, 0, Math.PI * 2); ctx.fill();
    // door facing the plaza
    const ang = Math.atan2(CY - (d.by + BH / 2), CX - (d.bx + BW / 2));
    const dw = 34, dh = 52;
    const dx = d.bx + BW / 2 + Math.cos(ang) * (BW / 2) - (Math.abs(Math.cos(ang)) > 0.7 ? (Math.cos(ang) > 0 ? 0 : dw) : dw / 2);
    const dy = d.by + BH / 2 + Math.sin(ang) * (BH / 2) - (Math.abs(Math.sin(ang)) > 0.7 ? (Math.sin(ang) > 0 ? 0 : dh) : dh / 2);
    ctx.fillStyle = '#030305';
    ctx.fillRect(dx, dy, dw, dh);
    ctx.strokeStyle = '#8a5634';
    ctx.lineWidth = 2;
    ctx.strokeRect(dx, dy, dw, dh);
    // sign initial
    ctx.fillStyle = '#e9a2bc';
    ctx.font = '600 26px system-ui,serif';
    ctx.textAlign = 'center'; ctx.textBaseline = 'middle';
    ctx.fillText(d.name[0], d.bx + BW / 2, d.by + bob + 44);
    ctx.fillStyle = '#c4afb7';
    ctx.font = '12px system-ui,serif';
    ctx.fillText(d.name.toUpperCase(), d.bx + BW / 2, d.by + bob + BH - 22);
  }
  function drawNpc(n) {
    const bob = gentle ? 0 : Math.sin((n.ph || 0) * 2) * 2;
    ctx.fillStyle = '#1f182a';
    ctx.strokeStyle = '#3b206a'; ctx.lineWidth = 2;
    ctx.beginPath(); ctx.arc(n.x, n.y + bob, 13, 0, Math.PI * 2); ctx.fill(); ctx.stroke();
    ctx.fillStyle = '#8a6d5a';
    ctx.beginPath(); ctx.arc(n.x, n.y - 4 + bob, 7, 0, Math.PI * 2); ctx.fill();
    ctx.fillStyle = '#c4afb7';
    ctx.font = '11px system-ui,serif'; ctx.textAlign = 'center';
    ctx.fillText(n.name, n.x, n.y - 24 + bob);
    ctx.fillStyle = '#6a5a50';
    ctx.font = 'italic 10px system-ui,serif';
    ctx.fillText('(a fictional character)', n.x, n.y + 30 + bob);
  }
  function drawPlayer() {
    const p = player;
    const squash = p.moving && !gentle ? Math.sin(tGlobal * 14) * 1.6 : 0;
    const bob = p.moving && !gentle ? Math.abs(Math.sin(tGlobal * 14)) * -2 : 0;
    ctx.save();
    ctx.translate(p.x, p.y + bob);
    ctx.scale(p.dir, 1);
    // shadow
    ctx.fillStyle = 'rgba(0,0,0,.45)';
    ctx.beginPath(); ctx.ellipse(0, 14 - bob, 14, 5, 0, 0, Math.PI * 2); ctx.fill();
    // cloak (neutral brass/teal/rust — never a skin tone)
    ctx.fillStyle = cloakColor();
    ctx.strokeStyle = '#0a0c14'; ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.moveTo(-13, 14 + squash);
    ctx.quadraticCurveTo(-11, -12, 0, -14);
    ctx.quadraticCurveTo(11, -12, 13, 14 + squash);
    ctx.closePath(); ctx.fill(); ctx.stroke();
    // head + hood, neutral clay (a mask, not a face)
    ctx.fillStyle = '#8a6d5a';
    ctx.beginPath(); ctx.arc(2, -12, 8, 0, Math.PI * 2); ctx.fill(); ctx.stroke();
    ctx.fillStyle = '#07080d';
    ctx.beginPath(); ctx.arc(5, -13, 2.2, 0, Math.PI * 2); ctx.fill();
    ctx.restore();
  }
  function drawCompanion() {
    // The butterfly hovers near its traveller; it lands when they rest.
    const p = player;
    const resting = p.idle > 6;
    const bx = resting ? p.x - 44 : p.x - 34 + Math.sin(tGlobal * 1.7) * 8;
    const by = resting ? p.y - 26 : p.y - 52 + Math.cos(tGlobal * 2.3) * 7;
    const flap = gentle ? 0.85 : 0.55 + Math.abs(Math.sin(tGlobal * (resting ? 1.2 : 7))) * 0.45;
    const glow = cloakColor();
    ctx.save();
    ctx.translate(bx, by);
    ctx.globalAlpha = 0.92;
    ctx.fillStyle = glow;
    ctx.beginPath(); ctx.arc(0, 0, 9, 0, Math.PI * 2);
    ctx.globalAlpha = 0.22; ctx.fill();
    ctx.globalAlpha = 1;
    ctx.fillStyle = '#1e162c';
    ctx.strokeStyle = glow; ctx.lineWidth = 1.6;
    // wings flap by horizontal squeeze
    ctx.beginPath(); ctx.ellipse(-7 * flap - 2, -2, 8 * flap + 2, 6, -0.4, 0, Math.PI * 2); ctx.fill(); ctx.stroke();
    ctx.beginPath(); ctx.ellipse(7 * flap + 2, -2, 8 * flap + 2, 6, 0.4, 0, Math.PI * 2); ctx.fill(); ctx.stroke();
    ctx.fillStyle = glow;
    ctx.beginPath(); ctx.arc(0, 0, 2.4, 0, Math.PI * 2); ctx.fill();
    ctx.restore();
    // hint: a faint spark drifts toward the brightest door
    if (!gentle && !resting) {
      let best = null, bd = 1e9;
      for (const d of DOORS) {
        if (d.glow <= 0) continue;
        const dist = Math.hypot(player.x - d.dx, player.y - d.dy);
        if (dist < bd) { bd = dist; best = d; }
      }
      if (best && bd < 700) {
        const t = (tGlobal * 0.7) % 1;
        const sx = bx + (best.dx - bx) * t, sy = by + (best.dy - by) * t;
        ctx.fillStyle = glow;
        ctx.globalAlpha = 0.5 * (1 - t);
        ctx.beginPath(); ctx.arc(sx, sy, 2.5, 0, Math.PI * 2); ctx.fill();
        ctx.globalAlpha = 1;
      }
    }
  }
  const motes = [];
  function drawMotes() {
    if (document.hidden) return;
    while (motes.length < 40) motes.push({ x: cam.x + (Math.random() - 0.5) * W, y: cam.y + (Math.random() - 0.5) * H, v: 6 + Math.random() * 10, r: 1 + Math.random() * 1.6 });
    ctx.fillStyle = '#c97f4d';
    for (const m of motes) {
      m.y -= m.v * 0.016;
      if (m.y < cam.y - H / 2) { m.y = cam.y + H / 2; m.x = cam.x + (Math.random() - 0.5) * W; }
      ctx.globalAlpha = 0.35;
      ctx.beginPath(); ctx.arc(m.x, m.y, m.r, 0, Math.PI * 2); ctx.fill();
    }
    ctx.globalAlpha = 1;
  }

  /* ---------- wiring: keys, stick, menu, world ---------- */
  window.addEventListener('keydown', (e) => {
    const k = e.key.toLowerCase();
    if (['arrowup', 'arrowdown', 'arrowleft', 'arrowright', ' '].includes(k) || (k.length === 1 && 'wasd'.includes(k))) {
      if (e.target && /input|textarea|select/i.test(e.target.tagName)) return;
      keys[k] = true;
      if (k.startsWith('arrow') || k === ' ') e.preventDefault();
      if (k === 'e') interact();
    } else if (k === 'e' && !(e.target && /input|textarea|select/i.test(e.target.tagName))) {
      interact();
    }
    if (k === 'escape') { hidePanel(); hideNpc(); hideMenu(); }
  });
  window.addEventListener('keyup', (e) => { keys[e.key.toLowerCase()] = false; });
  const stick = document.querySelector('[data-stick]');
  const nub = document.querySelector('[data-nub]');
  if (stick) {
    const setJoy = (t) => {
      const r = stick.getBoundingClientRect();
      let dx = (t.clientX - (r.left + r.width / 2)) / (r.width / 2);
      let dy = (t.clientY - (r.top + r.height / 2)) / (r.height / 2);
      const m = Math.hypot(dx, dy);
      if (m > 1) { dx /= m; dy /= m; }
      joy.x = Math.abs(dx) > 0.18 ? dx : 0;
      joy.y = Math.abs(dy) > 0.18 ? dy : 0;
      joy.on = true;
      nub.style.margin = '0';
      nub.style.transform = 'translate(' + (30 + dx * 30) + 'px,' + (30 + dy * 30) + 'px)';
    };
    const endJoy = () => { joy.x = joy.y = 0; joy.on = false; nub.style.transform = ''; nub.style.margin = '30px auto'; };
    stick.addEventListener('pointerdown', (e) => { stick.setPointerCapture(e.pointerId); setJoy(e); });
    stick.addEventListener('pointermove', (e) => { if (joy.on) setJoy(e); });
    ['pointerup', 'pointercancel'].forEach((ev) => stick.addEventListener(ev, endJoy));
  }
  document.querySelector('[data-act]').addEventListener('click', () => interact());
  document.querySelector('[data-panel-close]').addEventListener('click', hidePanel);
  document.querySelector('[data-npc-close]').addEventListener('click', hideNpc);

  const menu = document.querySelector('[data-menu]');
  function showMenu() {
    const box = document.querySelector('[data-menu-doors]');
    box.innerHTML = '';
    DOORS.forEach((d) => {
      const b = document.createElement('button');
      b.type = 'button';
      b.textContent = d.name + ' — ' + d.sub;
      b.addEventListener('click', () => { hideMenu(); openDoor(d); });
      box.appendChild(b);
    });
    const cloaks = document.querySelector('[data-menu-cloaks]');
    cloaks.innerHTML = '';
    CLOAKS.forEach((c) => {
      const b = document.createElement('button');
      b.type = 'button';
      b.title = c.id + ' cloak';
      b.style.background = c.c;
      b.setAttribute('aria-label', c.id + ' cloak');
      b.setAttribute('aria-pressed', String(player.cloak === c.id));
      b.addEventListener('click', () => {
        player.cloak = c.id;
        store.save({ x: Math.round(player.x), y: Math.round(player.y), cloak: player.cloak, motion: gentle ? 'gentle' : 'full' });
        cloaks.querySelectorAll('button').forEach((x) => x.setAttribute('aria-pressed', String(x === b)));
      });
      cloaks.appendChild(b);
    });
    const gm = document.querySelector('[data-menu-motion]');
    gm.checked = gentle;
    menu.hidden = false;
    const first = box.querySelector('button');
    if (first) first.focus({ preventScroll: true });
  }
  function hideMenu() { menu.hidden = true; }
  document.querySelector('[data-menu-open]').addEventListener('click', showMenu);
  document.querySelector('[data-menu-close]').addEventListener('click', hideMenu);
  document.querySelector('[data-menu-motion]').addEventListener('change', (e) => {
    gentle = e.target.checked || reduced0;
    store.save({ x: Math.round(player.x), y: Math.round(player.y), cloak: player.cloak, motion: gentle ? 'gentle' : 'full' });
  });
  document.querySelector('[data-menu-reset]').addEventListener('click', () => {
    player.x = CX; player.y = CY + 40; hideMenu();
  });

  async function readWorld() {
    try {
      const r = await fetch('/api/v1/world');
      if (!r.ok) throw new Error('world ' + r.status);
      const b = await r.json();
      if (!b.ok) throw new Error('world not ok');
      world.books = b.world.books || [];
      world.doorways = b.world.doorways || [];
      world.buildings = b.world.buildings || [];
      world.lights = b.world.lights || [];
      world.events = b.world.events || [];
      // doors brighten where real life gathers
      const byId = (id) => DOORS.find((d) => d.id === id);
      if (world.books.length && byId('commons')) byId('commons').glow = Math.min(1, world.books.length / 4);
      if (world.doorways.length && byId('kin')) byId('kin').glow = 1;
      if (world.buildings.length && byId('forge')) byId('forge').glow = 1;
      if (world.lights.length && byId('glass')) byId('glass').glow = 0.7;
      if (noteEl) noteEl.textContent = 'The living world: ' + world.books.length + ' scrolls · ' + world.doorways.length + ' doorways · ' + world.buildings.length + ' finished works.';
    } catch {
      if (noteEl) noteEl.textContent = 'Walking offline — doors still open.';
    }
  }

  window.addEventListener('resize', fit);
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) { running = false; }
    else { running = true; last = performance.now(); requestAnimationFrame(frame); }
  });
  fit();
  readWorld();
  setInterval(readWorld, 30000);
  requestAnimationFrame((t) => { last = t; requestAnimationFrame(frame); });
  try { window.__atrium = { player, DOORS, NPCS, world }; } catch {}
})();

