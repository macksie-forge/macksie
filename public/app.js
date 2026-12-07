'use strict';
const store = {
  get(k) { try { return sessionStorage.getItem(k); } catch { return null; } },
  set(k, v) { try { sessionStorage.setItem(k, v); } catch {} },
};
const NAMES = { knight: 'Knight', dame: 'Dame', troll: 'Troll' };
const DESTS = {
  foundry: { name: 'FOUNDRY', title: 'WELCOME TO THE FOUNDRY', desc: 'Build Macksie in the open — coordinate the people, tools, and contributions that turn ideas into working software.', link: 'https://github.com/MacksieOS/macksie/blob/main/foundry/README.md', linkLabel: 'Foundry on GitHub' },
  commons: { name: 'COMMONS', title: 'WELCOME TO THE COMMONS', desc: 'Explore and contribute to a searchable public library of knowledge, reliable sources, and resources for everyone.', link: 'https://github.com/MacksieOS/macksie/blob/main/commons/README.md', linkLabel: 'Commons on GitHub' },
  fellowship: { name: 'FELLOWSHIP', title: 'WELCOME TO THE FELLOWSHIP', desc: 'Meet your people — relationships, communities, collaboration, interests, and opportunities, gathered around one shared table.', link: 'https://github.com/MacksieOS/macksie', linkLabel: 'Fellowship — Macksie on GitHub' },
};
let identity = store.get('macksie-identity');
let destination = store.get('macksie-destination');
const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;

function mark(attr, value) { document.querySelectorAll('[' + attr + ']').forEach((b) => b.setAttribute('aria-pressed', String(b.getAttribute(attr) === value))); }
function showScene(n) {
  document.querySelectorAll('[data-scene]').forEach((s) => { s.hidden = s.dataset.scene !== String(n); });
  if (n === 2) renderSummary();
  const active = document.querySelector('[data-scene="' + n + '"]');
  const f = active && active.querySelector('h1, h2, button, input');
  if (f && f.focus) { f.setAttribute('tabindex', '-1'); f.focus({ preventScroll: true }); }
}
function renderSummary() {
  const d = DESTS[destination] || DESTS.fellowship;
  const set = (sel, txt) => { const el = document.querySelector(sel); if (el) el.textContent = txt; };
  set('[data-summary]', d.title);
  set('[data-who]', 'You are joining as a ' + (NAMES[identity] || 'traveler') + '.');
  set('[data-desc]', d.desc);
  const link = document.querySelector('[data-explore]');
  if (link) { link.href = d.link; link.textContent = d.linkLabel + ' →'; }
  const art = document.querySelector('[data-join-art]');
  const src = destination && document.querySelector('[data-destination="' + destination + '"] svg');
  if (art && src) art.innerHTML = src.outerHTML;
}
function flyTo(n) {
  if (reduced) { showScene(n); return; }
  const fly = document.querySelector('[data-fly]');
  if (!fly) { showScene(n); return; }
  fly.hidden = false; fly.classList.remove('go');
  void fly.offsetWidth; fly.classList.add('go');
  const finish = () => { fly.hidden = true; fly.classList.remove('go'); showScene(n); };
  const timer = setTimeout(finish, 700);
  fly.onclick = () => { clearTimeout(timer); finish(); };
}
function maybeAdvance() {
  if (identity && destination) flyTo(2);
}
document.querySelectorAll('[data-identity]').forEach((btn) => {
  btn.addEventListener('click', () => { identity = btn.dataset.identity; store.set('macksie-identity', identity); mark('data-identity', identity); maybeAdvance(); });
});
document.querySelectorAll('[data-destination]').forEach((btn) => {
  btn.addEventListener('click', () => { destination = btn.dataset.destination; store.set('macksie-destination', destination); mark('data-destination', destination); maybeAdvance(); });
});
document.querySelectorAll('[data-back]').forEach((btn) => btn.addEventListener('click', () => showScene(1)));
if (identity) mark('data-identity', identity);
if (destination) mark('data-destination', destination);
showScene(1);

/* Real Rust account signup. Email stays unverified until its owner confirms it. */
const joinForm = document.querySelector('[data-join]');
if (joinForm) joinForm.addEventListener('submit', async (e) => {
  e.preventDefault();
  const msg = document.querySelector('[data-join-msg]');
  if (!joinForm.reportValidity()) return;
  msg.className = 'form-msg'; msg.textContent = 'Creating your account…';
  const body = new URLSearchParams(new FormData(joinForm));
  try {
    const r = await fetch('/signup', { method: 'POST', headers: { 'Content-Type': 'application/x-www-form-urlencoded' }, body: body.toString(), credentials: 'same-origin' });
    const html = await r.text();
    if (html.includes('Your space is ready')) {
      const code = (html.match(/recovery-code">([^<]+)</) || [])[1] || '';
      joinForm.hidden = true;
      const done = document.querySelector('[data-done]');
      done.hidden = false;
      const rec = document.querySelector('[data-recovery]');
      if (code) { rec.hidden = false; rec.textContent = code.trim(); }
    } else {
      const err = (html.match(/class="error"[^>]*>([^<]+)</) || [])[1];
      if (err) { const t = document.createElement('textarea'); t.innerHTML = err; msg.textContent = t.value.trim(); }
      else msg.textContent = 'That did not go through. Check the fields and try again.';
    }
  } catch { msg.textContent = 'Could not reach the account service. Please try again.'; }
  try { if (await sessionAlive()) revealDispatch(); } catch {}
});

/* Dispatch + Chamber 001 — authenticated participants only.
   Guests keep landing + registration: nothing here fetches room content
   until an authenticated session is confirmed. No guest preview. */
const TROLL_API = '/api/v1/trollroom';
let chamberOpened = false;
let chamberSocket = null;
let chamberTimer = null;

async function sessionAlive() {
  // Proxied Rust page-shell when the world is behind this door (same-origin,
  // credentials included). Any non-OK answer means: stay a guest.
  const r = await fetch('/dispatch', { credentials: 'same-origin', headers: { Accept: 'text/html' } });
  if (!r.ok) return false;
  const t = await r.text();
  return /dispatch|chamber|troll room/i.test(t);
}
function revealDispatch() {
  try { store.set('macksie-authed', '1'); } catch {}
  const open = document.querySelector('[data-dispatch-open]');
  if (open) open.hidden = false;
}
function setStatus(t) {
  const el = document.querySelector('[data-chamber-status]');
  if (el) el.textContent = t;
}
function renderMessages(items) {
  const log = document.querySelector('[data-chamber-log]');
  if (!log) return;
  log.innerHTML = '';
  for (const m of items || []) {
    const li = document.createElement('li');
    li.className = 'term-msg';
    li.dataset.id = m.id;
    li.innerHTML = '<span class="term-who"></span> <span class="term-badge"></span><p class="term-body"></p>';
    li.querySelector('.term-who').textContent = m.display_name || 'a voice';
    li.querySelector('.term-badge').textContent = m.title_at_post || m.title || '';
    li.querySelector('.term-body').textContent = m.body || '';
    if (m.removed) li.classList.add('is-removed');
    else {
      const b = document.createElement('button');
      b.type = 'button'; b.className = 'term-report'; b.textContent = 'Report';
      b.setAttribute('aria-label', 'Report this message');
      b.addEventListener('click', () => reportMessage(m.id));
      li.appendChild(b);
    }
    log.appendChild(li);
  }
  log.scrollTop = log.scrollHeight;
}
function renderPresence(names) {
  const el = document.querySelector('[data-chamber-presence]');
  if (!el) return;
  if (!names || !names.length) { el.hidden = true; el.textContent = ''; return; }
  el.hidden = false;
  el.textContent = 'Voices in the chamber: ' + names.map((p) => (p.display_name || 'a voice') + (p.title ? ' · ' + p.title : '')).join(' — ');
}
async function loadHistory() {
  const r = await fetch(TROLL_API + '/messages?limit=50', { credentials: 'same-origin', headers: { Accept: 'application/json' } });
  if (r.status === 401 || r.status === 403) { setStatus('The stone does not know you. Sign in to be heard.'); return; }
  if (!r.ok) throw new Error('history ' + r.status);
  const data = await r.json();
  renderMessages(data.messages || data.items || []);
  if (data.presence) renderPresence(data.presence);
}
async function pollChamber() {
  try { await loadHistory(); }
  catch { setStatus('The way is not yet open from this door. The chamber keeps silent.'); }
}
function connectChamberLive() {
  try { if (chamberSocket) chamberSocket.close(); } catch {}
  let wsUrl = null;
  try {
    const u = new URL(TROLL_API + '/ws', window.location.href);
    u.protocol = u.protocol === 'https:' ? 'wss:' : 'ws:';
    wsUrl = u.toString();
  } catch { wsUrl = null; }
  if (!wsUrl) return;
  let ws = null;
  try { ws = new WebSocket(wsUrl); } catch { return; }
  chamberSocket = ws;
  ws.addEventListener('message', (ev) => {
    try {
      const msg = JSON.parse(ev.data);
      if (msg.type === 'message.new' && msg.message) pollChamber();
      else if (msg.type === 'presence' && msg.presence) renderPresence(msg.presence);
    } catch {}
  });
  ws.addEventListener('close', () => { if (chamberSocket === ws) chamberSocket = null; });
  ws.addEventListener('error', () => { try { ws.close(); } catch {} });
}
async function enterChamber() {
  if (!(await sessionAlive().catch(() => false))) {
    setStatus('The stone does not know you. Sign in to be heard.');
    flyTo(2);
    return;
  }
  chamberOpened = true;
  flyTo(4);
  setStatus('Listening to the stone…');
  await pollChamber();
  setStatus('');
  connectChamberLive();
  try { if (chamberTimer) clearInterval(chamberTimer); } catch {}
  chamberTimer = setInterval(() => { if (chamberOpened && !chamberSocket) pollChamber(); }, 15000);
}
async function reportMessage(id) {
  const reason = (window.prompt('Reason — illegal, harassment, spam, or other:', 'harassment') || '').trim().toLowerCase();
  if (!['illegal', 'harassment', 'spam', 'other'].includes(reason)) return;
  try {
    const r = await fetch(TROLL_API + '/messages/' + encodeURIComponent(id) + '/report', {
      method: 'POST', credentials: 'same-origin',
      headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
      body: JSON.stringify({ reason }),
    });
    const hint = document.querySelector('[data-chamber-hint]');
    if (hint) { hint.hidden = false; hint.textContent = r.ok ? 'Heard. The moderators will weigh this word.' : 'Your report did not carry. Try again.'; }
  } catch {
    const hint = document.querySelector('[data-chamber-hint]');
    if (hint) { hint.hidden = false; hint.textContent = 'Your report did not carry. Try again.'; }
  }
}
const chamberForm = document.querySelector('[data-chamber-form]');
if (chamberForm) chamberForm.addEventListener('submit', async (e) => {
  e.preventDefault();
  const input = document.querySelector('[data-chamber-input]');
  const body = (input && input.value || '').trim();
  if (!body) return;
  input.disabled = true;
  try {
    const r = await fetch(TROLL_API + '/messages', {
      method: 'POST', credentials: 'same-origin',
      headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
      body: JSON.stringify({ body }),
    });
    if (r.status === 401 || r.status === 403) { setStatus('The stone does not know you. Sign in to be heard.'); return; }
    if (r.status === 429) { setStatus('Slow — the stone asks for patience before you speak again.'); return; }
    if (!r.ok) { setStatus('Your words did not carry. Try again.'); return; }
    input.value = '';
    await pollChamber();
  } catch { setStatus('Your words did not carry. Try again.'); }
  finally { input.disabled = false; input.focus(); }
});
document.querySelectorAll('[data-goto-dispatch]').forEach((b) => b.addEventListener('click', () => flyTo(3)));
document.querySelectorAll('[data-enter-chamber]').forEach((b) => b.addEventListener('click', enterChamber));
document.querySelectorAll('[data-dispatch-back]').forEach((b) => b.addEventListener('click', () => flyTo(3)));
// Returning participant: re-verify quietly; guests see nothing new.
try {
  if (store.get('macksie-authed') === '1') sessionAlive().then((ok) => { if (ok) revealDispatch(); }).catch(() => {});
} catch {}

/* Metamorphosis — the living butterfly hero. Deterministic: the same
   character, ward, and three seals always grow the same wings.
   Guest choices rest in this browser only; the Manor keeps its own copy. */
(function () {
  const mount = document.querySelector('[data-bfly-mount]');
  if (!mount || !window.Butterfly) return;
  // The butterfly is the doorway into the existing Macksie application.
  // (Mission 013: it used to be display-only. Now a touch enters /world,
  // the Rust application's main view — verified live, guest-friendly.)
  mount.setAttribute('tabindex', '0');
  mount.setAttribute('role', 'button');
  mount.setAttribute('aria-label', 'Enter Macksie — the butterfly is the doorway');
  let entering = false;
  function enterWorld() {
    if (entering) return;
    entering = true;
    setTimeout(() => { window.location.assign('/world'); }, reduced ? 60 : 650);
  }
  mount.addEventListener('keydown', (e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); enterWorld(); } });
  const stage = document.querySelector('[data-bfly-stage]');
  const pbox = document.querySelector('[data-bfly-particles]');
  const caption = document.querySelector('[data-bfly-caption]');
  const line = document.querySelector('[data-glass-line]');
  const doorway = document.querySelector('[data-doorway]');
  const KEY = 'macksie-butterfly';
  const SEAL_NAMES = { dame: 'Dame', knight: 'Knight', troll: 'Troll', good: 'Good', bad: 'Bad', evil: 'Evil', time: 'Time', work: 'Work', treasure: 'Treasure', lore: 'Lore', kin: 'Kin', liberty: 'Liberty' };
  const WARD_NAMES = { hearth: 'Hearth', lantern: 'Lantern', bridge: 'Bridge' };
  const CHAR_NAMES = { dame: 'Dame', knight: 'Knight', troll: 'Troll' };
  function load() {
    try {
      const raw = localStorage.getItem(KEY);
      if (raw) { const c = JSON.parse(raw); if (c && c.character && c.seals) return c; }
    } catch {}
    return null;
  }
  let cfg = load() || {
    character: store.get('macksie-identity') || 'dame',
    ward: 'hearth', seals: ['good', 'kin', 'lore'],
    prefs: { motion: reduced ? 'reduced' : 'full', simple: false, darksideOptIn: false },
  };
  if (['dame', 'knight', 'troll'].indexOf(cfg.character) < 0) cfg.character = 'dame';
  let rule = { character: 'troll', seals: ['evil', 'liberty', 'troll'] }; // editable server rule; fetched below
  try { fetch('/api/v1/butterfly/rule').then((r) => r.json()).then((b) => { if (b && b.ok && b.rule) { rule = b.rule; render(); } }).catch(() => {}); } catch {}
  function save() { try { localStorage.setItem(KEY, JSON.stringify(cfg)); } catch {} }
  function markSeals() { document.querySelectorAll('[data-seal]').forEach((b) => b.setAttribute('aria-pressed', String(cfg.seals.indexOf(b.dataset.seal) >= 0))); }
  function markWards() { document.querySelectorAll('[data-ward]').forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.ward === cfg.ward))); }
  function markMotion() { document.querySelectorAll('[data-motion]').forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.motion === cfg.prefs.motion))); }
  function particles(spec) {
    if (!pbox) return;
    pbox.innerHTML = '';
    if (cfg.prefs.simple || cfg.prefs.motion !== 'full') return;
    let s = spec.particles.seed;
    const rnd = () => { s = (s * 1103515245 + 12345) & 0x7fffffff; return s / 0x7fffffff; };
    for (let i = 0; i < spec.particles.n; i++) {
      const p = document.createElement('span');
      p.className = 'mote';
      p.style.left = (8 + rnd() * 84) + '%';
      p.style.top = (10 + rnd() * 70) + '%';
      p.style.background = spec.particles.tint;
      p.style.animationDelay = (-rnd() * 6) + 's';
      p.style.animationDuration = (4 + rnd() * 4) + 's';
      pbox.appendChild(p);
    }
  }
  function render() {
    stage.classList.toggle('still', cfg.prefs.motion === 'still');
    stage.classList.toggle('gentle', cfg.prefs.motion === 'reduced');
    stage.classList.toggle('simple', cfg.prefs.simple === true);
    markSeals(); markWards(); markMotion();
    const g = window.Butterfly.generate(cfg);
    if (g.error) {
      // Fewer than three seals: keep the last good wings, say what is missing.
      if (caption) caption.textContent = 'Choose ' + Math.max(0, 3 - cfg.seals.length) + ' more seal' + (cfg.seals.length === 2 ? '' : 's') + ' to grow new wings.';
      save();
      return;
    }
    mount.innerHTML = window.Butterfly.render(g.spec, { uid: 'hero' });
    mount.style.setProperty('--flap-hz', g.spec.motion.hz);
    stage.classList.toggle('resting', false);
    const names = g.spec.seals.map((s) => SEAL_NAMES[s] || s).join(' · ');
    if (caption) caption.textContent = CHAR_NAMES[g.spec.character] + ' of the ' + WARD_NAMES[g.spec.ward] + ' — ' + names;
    if (line) line.textContent = 'The glass shows ' + CHAR_NAMES[g.spec.character].toLowerCase() + ' wings: ' + g.spec.motifs.map((m) => (SEAL_NAMES[m.seal] || m.seal).toLowerCase() + ' ' + m.kind).join(', ') + '. Every choice is reversible; nothing you keep is ever lost to a new shape.';
    markSeals(); markWards(); markMotion();
    particles(g.spec);
    scheduleRest();
    // The doorway only shivers on the landing. It opens — for grown,
    // consenting travellers — inside the Manor, never here.
    if (doorway) {
      const match = cfg.character === rule.character && cfg.seals.slice().sort().join(',') === rule.seals.slice().sort().join(',');
      doorway.hidden = !match;
      if (match) doorway.textContent = 'A doorway shivers at the edge of the glass. It opens only for grown travellers who choose it, inside the Manor.';
    }
    save();
  }
  let restTimer = null;
  function scheduleRest() {
    try { if (restTimer) clearTimeout(restTimer); } catch {}
    if (cfg.prefs.motion !== 'full') return;
    restTimer = setTimeout(() => stage.classList.add('resting'), 20000);
  }
  ['pointerdown', 'keydown', 'touchstart'].forEach((ev) => stage.addEventListener(ev, () => { stage.classList.remove('resting'); scheduleRest(); }, { passive: true }));
  mount.addEventListener('click', () => { // a touch startles it, briefly — then it opens the door
    stage.classList.remove('resting'); stage.classList.add('startled');
    setTimeout(() => stage.classList.remove('startled'), 1400); scheduleRest();
    enterWorld();
  });
  if (window.matchMedia('(prefers-reduced-motion: reduce)').matches || cfg.prefs.motion !== 'full') {
    // gentle by need or by choice: no pointer drift
  } else {
    let raf = null, tx = 0, ty = 0;
    document.addEventListener('pointermove', (e) => {
      tx = (e.clientX / window.innerWidth - 0.5); ty = (e.clientY / window.innerHeight - 0.5);
      if (!raf) raf = requestAnimationFrame(() => { raf = null; mount.style.translate = (tx * 14) + 'px ' + (ty * 10) + 'px'; });
    }, { passive: true });
  }
  document.querySelectorAll('[data-identity]').forEach((btn) => btn.addEventListener('click', () => { cfg.character = btn.dataset.identity; render(); }));
  document.querySelectorAll('[data-seal]').forEach((btn) => btn.addEventListener('click', () => {
    const s = btn.dataset.seal, i = cfg.seals.indexOf(s);
    if (i >= 0) { if (cfg.seals.length > 1) cfg.seals.splice(i, 1); }
    else if (cfg.seals.length < 3) cfg.seals.push(s);
    else { cfg.seals.shift(); cfg.seals.push(s); } // oldest seal yields; always exactly three
    if (cfg.seals.length === 3) render();
    else { markSeals(); if (caption) caption.textContent = 'Choose ' + (3 - cfg.seals.length) + ' more seal' + (cfg.seals.length === 2 ? '' : 's') + '.'; save(); }
  }));
  document.querySelectorAll('[data-ward]').forEach((btn) => btn.addEventListener('click', () => { cfg.ward = btn.dataset.ward; try { localStorage.setItem('macksie-ward-chosen', cfg.ward); } catch {} render(); }));
  document.querySelectorAll('[data-motion]').forEach((btn) => btn.addEventListener('click', () => { cfg.prefs.motion = btn.dataset.motion; render(); }));
  const simple = document.querySelector('[data-simple]');
  if (simple) { simple.checked = cfg.prefs.simple === true; simple.addEventListener('change', () => { cfg.prefs.simple = simple.checked; render(); }); }
  markSeals(); markWards(); markMotion();
  if (simple) simple.checked = cfg.prefs.simple === true;
  render();
})();

/* The Living World — caterpillar, chrysalis, and seven-letter arches.
   New visitors meet the caterpillar; the FIRST touch earns an immediate
   reaction. A completed choice set (character + three seals) triggers the
   chrysalis and the first butterfly. Returning travellers with saved
   choices pass straight through to their wings. */
(function () {
  const catStage = document.querySelector('[data-cat-stage]');
  const catMount = document.querySelector('[data-cat-mount]');
  const catCaption = document.querySelector('[data-cat-caption]');
  const chrStage = document.querySelector('[data-chrysalis]');
  const chrMount = document.querySelector('[data-chr-mount]');
  const bflyStage = document.querySelector('[data-bfly-stage]');
  if (!catMount || !window.Caterpillar) return;
  const KEY = 'macksie-butterfly';
  const EMERGED = 'macksie-emerged';
  const gentle = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  // Wormhole growth (Mission 013): touching the creature grows it.
  // Seven touches complete the change — no picker required.
  const GROWTH_KEY = 'macksie-growth';
  const GROWTH_TO_EMERGE = 7;
  function readGrowth() { try { return Math.max(0, parseInt(localStorage.getItem(GROWTH_KEY), 10) || 0); } catch { return 0; } }
  function setGrowth(n) { try { localStorage.setItem(GROWTH_KEY, String(Math.max(0, n))); } catch {} }
  function readCfg() {
    try {
      const raw = localStorage.getItem(KEY);
      if (raw) { const c = JSON.parse(raw); if (c && c.character) return c; }
    } catch {}
    return { character: (function () { try { return sessionStorage.getItem('macksie-identity'); } catch { return null; } })() || 'dame', ward: 'hearth', seals: ['good', 'kin', 'lore'], prefs: {} };
  }
  function chose() {
    try { return sessionStorage.getItem('macksie-chose') === '1'; } catch { return false; }
  }
  function markChosen() {
    try { sessionStorage.setItem('macksie-chose', '1'); } catch {}
  }
  function complete(c) {
    // Defaults don't count: only explicit choices complete the set.
    return chose() && !!c && ['dame', 'knight', 'troll'].indexOf(c.character) >= 0 &&
      Array.isArray(c.seals) && c.seals.length === 3;
  }
  function paint() {
    const cfg = readCfg();
    catMount.innerHTML = window.Caterpillar.render(cfg, 'hero');
  }
  function butterflyMode(first) {
    if (catStage) catStage.hidden = true;
    if (chrStage) chrStage.hidden = true;
    if (bflyStage) bflyStage.hidden = false;
    try { localStorage.setItem(EMERGED, '1'); } catch {}
    setGrowth(0);
    if (first && catCaption) {
      // announcement for screen readers; the butterfly caption carries on
      const live = document.querySelector('[data-bfly-caption]');
      if (live) live.textContent = 'The chrysalis opens. Your butterfly emerges.';
    }
  }
  let reacted = false;
  function react(head) {
    const svg = catMount.querySelector('.cat-svg');
    if (!svg) return;
    svg.classList.remove('cat-react', 'cat-curious');
    void svg.getBoundingClientRect();
    svg.classList.add(head ? 'cat-curious' : 'cat-react');
    if (head) {
      if (catCaption) catCaption.textContent = 'Curious! It tilts its head and studies you back.';
    } else if (!reacted) {
      reacted = true;
      if (catCaption) catCaption.textContent = 'It rears up, eyes bright. The caterpillar knows you now.';
    } else if (catCaption) {
      catCaption.textContent = 'It glows warmer at your touch.';
    }
    setTimeout(() => svg.classList.remove('cat-react', 'cat-curious'), 1600);
  }
  function greet(e) {
    // Head touches (right third of the creature) make it curious.
    // Every touch is a greeting that grows the creature: seven touches
    // complete the change into a chrysalis, then a butterfly.
    // (Mission 013: the caterpillar no longer navigates away. The
    // butterfly is the doorway, and it opens /world.)
    let head = false;
    try {
      const r = catMount.getBoundingClientRect();
      const x = e.clientX !== undefined ? e.clientX : r.left + r.width / 2;
      head = x > r.left + r.width * 0.66;
    } catch {}
    react(head);
    setGrowth(readGrowth() + 1);
    setTimeout(maybeEmerge, 60);
  }
  catMount.setAttribute('tabindex', '0');
  catMount.setAttribute('role', 'button');
  catMount.setAttribute('aria-label', 'A living caterpillar. Touch it and it will respond; keep touching and it will change.');
  catMount.addEventListener('click', greet);
  catMount.addEventListener('keydown', (e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); greet(e); } });
  // blink, breathe, turn, crawl — the small alivenesses
  if (!gentle) {
    (function blink() {
      setTimeout(() => {
        const svg = catMount.querySelector('.cat-svg');
        if (svg && catStage && !catStage.hidden) {
          svg.classList.add('cat-blink');
          setTimeout(() => svg.classList.remove('cat-blink'), 220);
        }
        blink();
      }, 3800 + Math.random() * 3200);
    })();
    let gazeRaf = null, gx = 0, gy = 0;
    document.addEventListener('pointermove', (e) => {
      const svg = catMount.querySelector('.cat-svg');
      if (!svg || !catStage || catStage.hidden) return;
      const r = catMount.getBoundingClientRect();
      svg.classList.toggle('face-left', e.clientX < r.left + r.width / 2);
      // eyes follow the cursor: pupils drift toward the pointer, clamped
      gx = Math.max(-2.4, Math.min(2.4, (e.clientX - (r.left + r.width / 2)) / (r.width / 2) * 2.4));
      gy = Math.max(-1.8, Math.min(1.8, (e.clientY - (r.top + r.height / 2)) / (r.height / 2) * 1.8));
      if (!gazeRaf) gazeRaf = requestAnimationFrame(() => {
        gazeRaf = null;
        const gaze = catMount.querySelector('.cat-gaze');
        if (gaze) gaze.setAttribute('transform', 'translate(' + gx.toFixed(2) + ',' + gy.toFixed(2) + ')');
      });
    }, { passive: true });
    // petting: a held touch warms the glow while it lasts
    catMount.addEventListener('pointerdown', () => {
      const svg = catMount.querySelector('.cat-svg');
      if (svg) svg.classList.add('cat-pet');
    });
    ['pointerup', 'pointercancel', 'pointerleave'].forEach((ev) => catMount.addEventListener(ev, () => {
      const svg = catMount.querySelector('.cat-svg');
      if (svg) svg.classList.remove('cat-pet');
    }));
    // controller confirmation: first pad button behaves like a greeting
    let padHeld = false;
    (function pad() {
      try {
        const pads = navigator.getGamepads ? navigator.getGamepads() : [];
        for (const g of pads) {
          if (!g || !g.connected) continue;
          const down = g.buttons.some((b) => b && b.pressed);
          if (down && !padHeld && catStage && !catStage.hidden && !document.hidden) greet({});
          padHeld = down;
          break;
        }
      } catch {}
      requestAnimationFrame(pad);
    })();
    (function crawl() {
      setTimeout(() => {
        const svg = catMount.querySelector('.cat-svg');
        if (svg && catStage && !catStage.hidden && !document.hidden) {
          svg.classList.add('cat-crawl');
          setTimeout(() => svg.classList.remove('cat-crawl'), 5200);
        }
        crawl();
      }, 24000 + Math.random() * 12000);
    })();
  }
  // chrysalis: a completed choice set — or seven touches — transforms the entrance
  let changing = false;
  function maybeEmerge() {
    if (changing) return;
    let done = false;
    try { done = localStorage.getItem(EMERGED) === '1'; } catch {}
    if (done) { butterflyMode(false); return; }
    if (!complete(readCfg()) && readGrowth() < GROWTH_TO_EMERGE) return;
    changing = true;
    if (catStage) catStage.hidden = true;
    if (bflyStage) bflyStage.hidden = true;
    if (chrMount) chrMount.innerHTML = window.Caterpillar.chrysalis('hero');
    if (chrStage) chrStage.hidden = false;
    const finish = () => {
      if (chrStage) chrStage.hidden = true;
      changing = false;
      butterflyMode(true);
      paint();
    };
    if (gentle) { finish(); return; }
    var t = setTimeout(finish, 2200);
    const skip = document.querySelector('[data-chrysalis-skip]');
    if (skip) skip.addEventListener('click', () => { clearTimeout(t); finish(); }, { once: true });
  }
  document.querySelectorAll('[data-identity],[data-seal],[data-ward]').forEach((b) => b.addEventListener('click', () => {
    markChosen();
    paint();
    setTimeout(maybeEmerge, 60);
  }));
  // returning travellers (emerged before) pass through; new visitors meet
  // the caterpillar, even if a default configuration was saved meanwhile
  (function () {
    let done = false;
    try { done = localStorage.getItem(EMERGED) === '1'; } catch {}
    if (done) butterflyMode(false);
    else paint();
  })();
  // seven letters: fixed stones, pending inscriptions, honest reveal
  (function () {
    const reveal = document.querySelector('[data-arch-reveal]');
    const btns = Array.from(document.querySelectorAll('[data-letter]'));
    if (!reveal || !btns.length || !window.fetch) return;
    let genesis = null;
    fetch('/api/v1/genesis').then((r) => r.json()).then((b) => { if (b && b.ok) genesis = b.genesis; }).catch(() => {});
    btns.forEach((btn) => btn.addEventListener('click', () => {
      btns.forEach((x) => x.setAttribute('aria-pressed', 'false'));
      btn.setAttribute('aria-pressed', 'true');
      const L = btn.dataset.letter;
      if (genesis) {
        const stone = genesis.letters.find((s) => s.letter === L);
        reveal.textContent = L + ' — ' + (stone.status || 'pending').toUpperCase() + ' RATIFICATION. ' + (stone.inscription || stone.note) + ' (Genesis hash ' + genesis.hash.slice(0, 12) + '… — immutable, open the Accords page to read the Charter.)';
      } else {
        reveal.textContent = L + ' — the observatory is still listening for the founding words.';
      }
    }));
  })();
})();
