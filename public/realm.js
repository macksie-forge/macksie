'use strict';
/* Macksie realm client — zero dependencies, Android WebView friendly. */
const $ = (s, r) => (r || document).querySelector(s);
const $$ = (s, r) => [...(r || document).querySelectorAll(s)];
const status = (t) => { $('#status').textContent = t; };
const key = () => localStorage.getItem('macksie_session') || '';
const auth = () => (key() ? { Authorization: 'Bearer ' + key() } : {});
async function api(path, opts) {
  const r = await fetch(path, { ...(opts || {}), headers: { 'Content-Type': 'application/json', ...auth(), ...((opts && opts.headers) || {}) } });
  let body = null; try { body = await r.json(); } catch { body = { ok: false, error: 'Unreadable reply.' }; }
  if (!r.ok || body.ok === false) throw new Error((body && body.error) || ('Trouble (' + r.status + ')'));
  return body;
}
const esc = (s) => String(s == null ? '' : s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const sealsOf = (b) => (b.seals || []).map((s) => `<span class="seal">${esc(s)}</span>`).join('');

/* views */
function show(name) {
  $$('.realm-nav button').forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.view === name)));
  $$('.realm-main > section').forEach((s) => { s.hidden = s.dataset.view !== name; });
  ({ manor: loadManor, ask: loadAsk, commons: () => { loadCommons(); loadAccords(); }, keeps: loadKeeps, pulse: loadPulse, kin: loadKin, forge: loadTasks, dispatch: loadDispatch, glass: loadGlass }[name] || (() => {}))();
}
$$('.realm-nav button').forEach((b) => b.addEventListener('click', () => show(b.dataset.view)));

/* seals */
let SEALS = [];
let sealsReady = null;
function sealBoxes() {
  return SEALS.map((s) => `<label class="check"><input type="checkbox" value="${esc(s.id)}"> ${esc(s.name)}</label>`).join('');
}
async function loadSeals() {
  if (!sealsReady) sealsReady = (async () => {
    const r = await api('/api/v1/seals');
    SEALS = r.seals;
    for (const sel of ['#ask-seals', '#bfly-seals', '#accord-seals']) {
      const el = $(sel);
      if (el && !el.children.length) el.innerHTML = sealBoxes();
    }
  })().catch((e) => { sealsReady = null; status(e.message); });
  return sealsReady;
}
function pickedSeals(root) { return $$('input[type="checkbox"]:checked', root).map((c) => c.value); }

/* begin */
$('#f-join').addEventListener('submit', async (e) => {
  e.preventDefault();
  const f = new FormData(e.target);
  try {
    const r = await api('/api/v1/accounts', { method: 'POST', body: JSON.stringify({ name: f.get('name'), email: f.get('email'), identity: f.get('identity') || undefined, ageBand: f.get('ageBand') }) });
    status(r.devConfirmUrl ? 'Key sent (dev: confirmation is in the reply below).' : r.message);
    if (r.devConfirmUrl) status('Dev confirm link: ' + r.devConfirmUrl + ' — paste its token below.');
  } catch (err) { status(err.message); }
});
$('#f-confirm').addEventListener('submit', async (e) => {
  e.preventDefault();
  const token = new FormData(e.target).get('token');
  try {
    const r = await api('/api/v1/accounts/confirm', { method: 'POST', body: JSON.stringify({ token }) });
    localStorage.setItem('macksie_session', r.session);
    status('Confirmed. Your Manor key is kept on this device.');
    loadOnboarding();
  } catch (err) { status(err.message); }
});
$('#f-signin').addEventListener('submit', (e) => {
  e.preventDefault();
  localStorage.setItem('macksie_session', String(new FormData(e.target).get('session')).trim());
  status('Signed in on this device.');
  loadOnboarding();
});
async function loadOnboarding() {
  if (!key()) { $('#onboarding').innerHTML = ''; return; }
  try {
    const r = await api('/api/v1/onboarding/status');
    const o = r;
    $('#onboarding').innerHTML = `<div class="card-flat"><h3>The Black Hole asks</h3><p>Words: ${o.words.done ? 'answered' : 'LOVE · TEACH · NEED await in your Manor'}. Questions: ${o.questions.count} of 3. ${o.done ? 'The first six are done. The Manor grows from here.' : 'Answer, then ask.'}</p></div>`;
  } catch (e) { $('#onboarding').innerHTML = ''; }
}

/* manor + words */
$('#f-words').addEventListener('submit', async (e) => {
  e.preventDefault();
  const f = new FormData(e.target);
  try {
    const r = await api('/api/v1/onboarding/words', { method: 'PUT', body: JSON.stringify({ love: f.get('love'), teach: f.get('teach'), need: f.get('need'), publish: f.get('publish') === 'on' }) });
    status(r.message);
    loadManor();
  } catch (err) { status(err.message); }
});
async function loadManor() {
  if (!key()) { $('#manor').innerHTML = '<p class="dim">Begin first — your Manor wakes after confirmation.</p>'; return; }
  try {
    const r = await api('/api/v1/me');
    $('#manor').innerHTML = `<div class="card-flat"><h3>${esc(r.account.name)}</h3><p>${esc(r.account.realm)} · ${esc(r.account.identity || 'undecided')} · routing ${r.account.routingConsent ? 'open' : 'closed'}</p><p>Words ${r.onboarding.words.done ? 'answered' : 'unanswered'} · Questions ${r.onboarding.questions.count}/3</p></div>`;
    for (const c of ['love', 'teach', 'need']) loadHubInto('#hub-' + c, null, c);
  } catch (e) { status(e.message); }
}
async function loadHubInto(sel, word, context) {
  const el = $(sel); if (!el) return;
  try {
    let w = word;
    if (!w) {
      const mine = await api('/api/v1/onboarding/words');
      w = mine.words[context] && mine.words[context].canonical;
      if (!w) { el.innerHTML = '<p class="dim">Keep your three words first; their hubs will gather here.</p>'; return; }
    }
    const h = await api('/api/v1/words/' + encodeURIComponent(w));
    el.innerHTML = renderHub(h.hub, context);
  } catch (e) { el.innerHTML = `<p class="dim">${esc(e.message)}</p>`; }
}
function renderHub(h, context) {
  const cols = ['love', 'teach', 'need'].map((c) => {
    const rows = (h.members[c] || []).map((m) => `<div>${esc(m.user.name)} <span class="who">· ${esc(m.display)}</span></div>`).join('') || '<div class="dim">—</div>';
    return `<div><h3>${c.toUpperCase()}</h3>${rows}</div>`;
  }).join('');
  const threads = (h.threads || []).map((t) => `<div><a href="#" data-thread="${esc(t.id)}">${esc(t.text)}</a> ${sealsOf(t)}</div>`).join('');
  return `<div class="card-flat"><h3>${esc(h.canonical)}</h3><p class="dim">Spoken as: ${esc(Object.keys(h.displays || {}).join(', ') || '—')}${context ? ` · shown for ${esc(context)}` : ''}</p><div class="hub-lists">${cols}</div>${threads ? `<h3>Threads</h3>${threads}` : ''}</div>`;
}

/* ask */
async function loadAsk() {
  if (!key()) { $('#my-threads').innerHTML = ''; return; }
  try {
    const r = await api('/api/v1/questions/mine');
    $('#my-threads').innerHTML = '<h2>Yours</h2>' + (r.threads.map((t) => `<div class="thread"><h3><a href="#" data-thread="${esc(t.id)}">${esc(t.text)}</a></h3><div class="seal-row">${sealsOf(t)}</div><p class="dim">${t.replyCount} replies · reply address <code>${esc(t.replyAddr || '')}</code></p></div>`).join('') || '<p class="dim">No questions yet — three to begin.</p>');
  } catch (e) { status(e.message); }
}
$('#f-ask').addEventListener('submit', async (e) => {
  e.preventDefault();
  const f = new FormData(e.target);
  const seals = pickedSeals($('#ask-seals'));
  try {
    const r = await api('/api/v1/questions', { method: 'POST', body: JSON.stringify({ text: f.get('text'), seals, publicConsent: f.get('publicConsent') === 'on' }) });
    status('Asked. Thread: ' + r.thread.id + (r.related && r.related.length ? ' · kin threads: ' + r.related.length : ' · the first of its kind'));
    e.target.reset();
  } catch (err) { status(err.message); }
});

/* words lookup */
$('#f-hub').addEventListener('submit', async (e) => {
  e.preventDefault();
  const q = new FormData(e.target).get('q');
  try {
    const h = await api('/api/v1/words/' + encodeURIComponent(q));
    $('#hub').innerHTML = renderHub(h.hub);
  } catch (err) { $('#hub').innerHTML = `<p>${esc(err.message)}</p>`; }
});

/* commons */
async function loadCommons() {
  try {
    const r = await api('/api/v1/search?q=' + encodeURIComponent('the') + '&type=threads');
    const list = r.threads.slice(0, 30);
    $('#commons').innerHTML = list.map((t) => `<div class="thread"><h3><a href="#" data-thread="${esc(t.id)}">${esc(t.text)}</a></h3><div class="seal-row">${sealsOf(t)}</div><p class="dim">${esc(t.author ? t.author.name : '')} · ${t.replyCount} replies</p></div>`).join('') || '<p class="dim">No threads yet. Ask the first question.</p>';
  } catch (e) { status(e.message); }
}
document.addEventListener('click', async (e) => {
  const a = e.target.closest('[data-thread]');
  if (!a) return;
  e.preventDefault();
  try {
    const r = await api('/api/v1/threads/' + a.dataset.thread);
    const t = r.thread;
    $('#thread').innerHTML = `<div class="thread"><h3>${esc(t.text)}</h3><div class="seal-row">${sealsOf(t)}</div>
      <p class="dim">Reply address (signed): <code>${esc(t.replyAddr || '')}</code></p>
      ${t.replies.map((x) => `<div class="reply"><div class="who">${esc(x.author ? x.author.name : '?')} · via ${esc(x.via)}</div><div>${esc(x.body)}</div><div class="seal-row">${sealsOf(x)}</div></div>`).join('') || '<p class="dim">No replies yet.</p>'}
      <form id="f-reply"><label>Reply <input name="body" maxlength="2000" required></label><fieldset class="seals"><legend>Three Seals</legend><div class="seal-pick" id="reply-seals">${SEALS.map((s) => `<label class="check"><input type="checkbox" value="${esc(s.id)}"> ${esc(s.name)}</label>`).join('')}</div></fieldset><label class="check"><input type="checkbox" name="publicConsent"> Publish (explicit public consent)</label><button type="submit">Reply</button></form></div>`;
    $('#f-reply').addEventListener('submit', async (ev) => {
      ev.preventDefault();
      const f = new FormData(ev.target);
      try {
        await api('/api/v1/threads/' + t.id + '/replies', { method: 'POST', body: JSON.stringify({ body: f.get('body'), seals: pickedSeals($('#reply-seals')), publicConsent: f.get('publicConsent') === 'on' }) });
        status('Replied in public.');
        a.click();
      } catch (err) { status(err.message); }
    });
    show('commons');
  } catch (err) { status(err.message); }
});

/* glass */
$('#f-search').addEventListener('submit', async (e) => {
  e.preventDefault();
  const q = new FormData(e.target).get('q');
  try {
    const r = await api('/api/v1/search?q=' + encodeURIComponent(q) + '&type=all');
    $('#results').innerHTML =
      (r.words || []).map((w) => `<div class="card-flat"><a href="#" data-hub="${esc(w.canonical)}">${esc(w.canonical)}</a> <span class="dim">LOVE ${w.counts.love} · TEACH ${w.counts.teach} · NEED ${w.counts.need}</span></div>`).join('') +
      (r.threads || []).map((t) => `<div class="thread"><h3><a href="#" data-thread="${esc(t.id)}">${esc(t.text)}</a> <span class="dim">[${esc(t.type)}]</span></h3></div>`).join('') || '<p class="dim">Nothing eligible found.</p>';
  } catch (err) { status(err.message); }
});
document.addEventListener('click', async (e) => {
  const a = e.target.closest('[data-hub]');
  if (!a) return;
  e.preventDefault();
  show('words');
  try {
    const h = await api('/api/v1/words/' + encodeURIComponent(a.dataset.hub));
    $('#hub').innerHTML = renderHub(h.hub);
  } catch (err) { status(err.message); }
});

/* keeps */
$('#f-keep').addEventListener('submit', async (e) => {
  e.preventDefault();
  try {
    await api('/api/v1/keeps', { method: 'POST', body: JSON.stringify({ name: new FormData(e.target).get('name'), threadIds: [] }) });
    status('Keep raised.');
    e.target.reset(); loadKeeps();
  } catch (err) { status(err.message); }
});
async function loadKeeps() {
  try {
    const r = await api('/api/v1/keeps');
    $('#keeps').innerHTML = r.keeps.map((k) => `<div class="card-flat"><h3>${esc(k.name)}</h3><p class="dim">Keeper ${esc(k.keeper ? k.keeper.name : '?')}</p>${k.threads.map((t) => `<div><a href="#" data-thread="${esc(t.id)}">${esc(t.text)}</a></div>`).join('')}</div>`).join('') || '<p class="dim">No Keeps yet.</p>';
  } catch (e) { status(e.message); }
}

/* dispatch */
$('#f-msg').addEventListener('submit', async (e) => {
  e.preventDefault();
  const f = new FormData(e.target);
  try {
    await api('/api/v1/dispatch/messages', { method: 'POST', body: JSON.stringify({ to: f.get('to'), body: f.get('body') }) });
    status('Sent privately.');
    e.target.reset(); loadDispatch();
  } catch (err) { status(err.message); }
});
async function loadDispatch() {
  if (!key()) return;
  try {
    const r = await api('/api/v1/dispatch/conversations');
    $('#convos').innerHTML = r.conversations.map((c) => `<div class="card-flat"><h3>${esc(c.peer ? c.peer.name : '?')}</h3><p class="dim">${esc(c.preview || '')}</p><button data-convo="${esc(c.peerId)}">Open</button></div>`).join('') || '<p class="dim">No conversations.</p>';
  } catch (e) { status(e.message); }
}
document.addEventListener('click', async (e) => {
  const b = e.target.closest('[data-convo]');
  if (!b) return;
  try {
    const r = await api('/api/v1/dispatch/conversation?with=' + encodeURIComponent(b.dataset.convo));
    status(r.messages.map((m) => (m.from === 'me' ? 'you: ' : 'them: ') + m.body).join(' | ') || 'Empty.');
  } catch (err) { status(err.message); }
});
$('#f-inbound').addEventListener('submit', async (e) => {
  e.preventDefault();
  const f = new FormData(e.target);
  try {
    const r = await api('/api/v1/dispatch/inbound', { method: 'POST', body: JSON.stringify({ to: f.get('to'), from: f.get('from'), body: f.get('body'), seals: String(f.get('seals') || '').split(',').map((s) => s.trim()).filter(Boolean), publicConsent: f.get('publicConsent') === 'on' }) });
    status(r.held ? r.message : 'Inbound mail published as reply ' + (r.reply && r.reply.id));
  } catch (err) { status(err.message); }
});

/* pulse */
$('#f-flag').addEventListener('submit', async (e) => {
  e.preventDefault();
  const f = new FormData(e.target);
  try {
    const r = await api('/api/v1/flags', { method: 'POST', body: JSON.stringify({ targetType: f.get('targetType'), targetId: f.get('targetId'), level: f.get('level'), reason: f.get('reason') }) });
    status('Report recorded: ' + r.flag.id + (f.get('level') === 'red' ? '. A red flag raises a real notification.' : '.'));
    e.target.reset(); loadPulse();
  } catch (err) { status(err.message); }
});
$('#f-block').addEventListener('submit', async (e) => {
  e.preventDefault();
  try {
    await api('/api/v1/blocks', { method: 'POST', body: JSON.stringify({ userId: new FormData(e.target).get('userId') }) });
    status('Blocked. You are mutually invisible now.');
    e.target.reset(); loadPulse();
  } catch (err) { status(err.message); }
});
async function loadPulse() {
  if (!key()) { $('#notices').innerHTML = ''; $('#blocks').innerHTML = ''; return; }
  try {
    const n = await api('/api/v1/notifications');
    $('#notices').innerHTML = n.notifications.map((x) => `<div class="card-flat"><p>${esc(x.text)}</p><p class="dim">${esc(x.kind)} · ${esc(x.createdAt)}</p></div>`).join('') || '<p class="dim">Quiet.</p>';
    const b = await api('/api/v1/blocks');
    $('#blocks').innerHTML = b.blocks.map((x) => `<div class="card-flat"><p>${esc(x.blockedId)}</p><button data-unblock="${esc(x.blockedId)}">Unblock</button></div>`).join('');
  } catch (e) { status(e.message); }
}
document.addEventListener('click', async (e) => {
  const b = e.target.closest('[data-unblock]');
  if (!b) return;
  try { await api('/api/v1/blocks/' + encodeURIComponent(b.dataset.unblock), { method: 'DELETE' }); status('Unblocked.'); loadPulse(); } catch (err) { status(err.message); }
});

/* kin + forge */
$('#f-architect').addEventListener('submit', async (e) => {
  e.preventDefault();
  const f = new FormData(e.target);
  const csv = (v) => String(v || '').split(',').map((s) => s.trim()).filter(Boolean);
  try {
    await api('/api/v1/architects/profile', { method: 'PUT', body: JSON.stringify({ skills: csv(f.get('skills')), interests: csv(f.get('interests')), available: f.get('available') === 'on' }) });
    status('Standing kept.');
    loadKin();
  } catch (err) { status(err.message); }
});
$('#routing').addEventListener('change', async (e) => {
  try {
    await api('/api/v1/me/routing', { method: 'PUT', body: JSON.stringify({ allow: e.target.checked }) });
    status('Routing ' + (e.target.checked ? 'open' : 'closed') + '.');
  } catch (err) { status(err.message); }
});
async function loadKin() {
  if (!key()) return;
  try {
    const me = await api('/api/v1/me');
    $('#notify').checked = me.account.notifyReplies !== false;
    $('#routing').checked = me.account.routingConsent === true;
    const r = await api('/api/v1/tasks/suggested');
    $('#suggested').innerHTML = '<h2>Suggested work</h2>' + (r.tasks.map((t) => `<div class="card-flat"><h3>${esc(t.title)}</h3><p class="dim">match ${t.match}</p><button data-accept="${esc(t.id)}">Accept</button></div>`).join('') || '<p class="dim">Nothing matches yet.</p>');
    const s = await api('/api/v1/me/sessions');
    $('#sessions').innerHTML = s.sessions.map((x) => `<div class="card-flat"><p class="dim">${x.current ? 'This device' : (x.label || 'Another key')} · ${x.createdAt ? 'kept ' + esc(x.createdAt) : 'legacy key'} · ends ${x.expiresAt ? esc(new Date(x.expiresAt).toLocaleDateString()) : 'with the moon'}</p></div>`).join('');
  } catch (e) { status(e.message); }
}
$('#notify').addEventListener('change', async (e) => {
  try {
    await api('/api/v1/me', { method: 'PUT', body: JSON.stringify({ notifyReplies: e.target.checked }) });
    status('Reply notices ' + (e.target.checked ? 'on' : 'off') + '.');
  } catch (err) { status(err.message); }
});
$('#b-rotate').addEventListener('click', async () => {
  try {
    const r = await api('/api/v1/me/sessions/rotate', { method: 'POST', body: '{}' });
    localStorage.setItem('macksie_session', r.session);
    status('Key rotated. The old one is dead.');
    loadKin();
  } catch (err) { status(err.message); }
});
document.addEventListener('click', async (e) => {
  const b = e.target.closest('[data-accept]');
  if (!b) return;
  try { await api('/api/v1/tasks/' + encodeURIComponent(b.dataset.accept) + '/accept', { method: 'POST', body: '{}' }); status('Task accepted. It grants no privileges — only work.'); loadKin(); } catch (err) { status(err.message); }
});
$('#f-task').addEventListener('submit', async (e) => {
  e.preventDefault();
  const f = new FormData(e.target);
  try {
    await api('/api/v1/tasks', { method: 'POST', body: JSON.stringify({ title: f.get('title'), description: f.get('description'), skillsNeeded: String(f.get('skillsNeeded') || '').split(',').map((s) => s.trim()).filter(Boolean) }) });
    status('Work raised.');
    e.target.reset(); loadTasks();
  } catch (err) { status(err.message); }
});
async function loadTasks() {
  try {
    const r = await api('/api/v1/tasks');
    $('#tasks').innerHTML = r.tasks.map((t) => `<div class="card-flat"><h3>${esc(t.title)} <span class="dim">[${esc(t.status)}]</span></h3><p class="dim">${esc(t.description || '')}</p></div>`).join('') || '<p class="dim">No work raised.</p>';
  } catch (e) { status(e.message); }
}

/* Metamorphosis — companion, Looking Glass, Accords, living world.
   The companion butterfly renders from the saved configuration (or the
   landing's guest copy) and stays in the header across every view.
   The notification dot counts unread notices; it never previews content. */
let wardStartDone = false;
function guestButterfly() {
  try {
    const raw = localStorage.getItem('macksie-butterfly');
    if (raw) { const c = JSON.parse(raw); if (c && c.character && c.seals) return { config: c, spec: null, darkside: { eligible: false, open: false } }; }
  } catch {}
  return null;
}
async function loadCompanion() {
  const box = $('[data-companion]');
  if (!box || !window.Butterfly) return;
  try {
    if (key()) {
      const b = await api('/api/v1/me/butterfly');
      const old = box.querySelector('.companion-dot');
      box.innerHTML = window.Butterfly.render(b.spec, { uid: 'comp' });
      if (old) box.appendChild(old);
      else { const d = document.createElement('span'); d.className = 'companion-dot'; d.setAttribute('data-notify-dot', ''); d.hidden = true; box.appendChild(d); }
      document.body.classList.toggle('darkside', b.spec.darkside === true);
      const n = await api('/api/v1/notifications');
      const unread = n.notifications.filter((x) => !x.read).length;
      const dot = box.querySelector('[data-notify-dot]');
      if (dot) { dot.hidden = unread === 0; dot.textContent = unread > 9 ? '9+' : String(unread); dot.title = unread + ' unread notices'; }
    } else {
      const g = guestButterfly();
      document.body.classList.remove('darkside');
      const old = box.querySelector('.companion-dot');
      if (g) {
        const gen = window.Butterfly.generate(g.config);
        box.innerHTML = gen.error ? '' : window.Butterfly.render(gen.spec, { uid: 'comp' });
      } else box.innerHTML = '';
      if (old) { old.hidden = true; box.appendChild(old); }
    }
  } catch (e) { /* companion never breaks navigation */ }
}
const _show = show;
show = function (name) {
  _show(name);
  loadCompanion();
  // An explicitly chosen landing ward picks the first room, once.
  // Defaults never steer: only a real click sets macksie-ward-chosen.
  if (!wardStartDone) {
    wardStartDone = true;
    try {
      let ward = null;
      try { ward = localStorage.getItem('macksie-ward-chosen'); } catch {}
      const once = ward && !sessionStorage.getItem('macksie-ward-started');
      if (once) {
        sessionStorage.setItem('macksie-ward-started', '1');
        const dest = { hearth: 'commons', lantern: 'glass', bridge: 'dispatch' }[ward];
        if (dest && dest !== name) { show(dest); return; }
      }
    } catch {}
  }
};

/* Looking Glass: butterfly editor, doorway, world */
async function ensureSeals(sel) {
  if (!SEALS.length) { try { await loadSeals(); } catch {} }
  const el = $(sel);
  if (el && !el.children.length && SEALS.length) el.innerHTML = sealBoxes();
}
async function loadGlass() {
  await ensureSeals('#bfly-seals');
  if (!key()) { $('#world').innerHTML = '<p class="dim">Sign in to see your world. Guests may still shape a butterfly on the landing.</p>'; return; }
  try {
    const b = await api('/api/v1/me/butterfly');
    const f = $('#f-bfly');
    f.character.value = b.config.character; f.ward.value = b.config.ward;
    f.motion.value = b.config.prefs.motion; f.simple.checked = b.config.prefs.simple === true;
    $$('#bfly-seals input').forEach((c) => { c.checked = b.config.seals.indexOf(c.value) >= 0; });
    const gb = $('[data-glass-bfly]');
    if (gb) {
      // Second transformation: a completed First Six crowns the wings.
      // A crown, never a rank — worth, beliefs, and rights are untouched.
      let spec = b.spec, crowned = false;
      try {
        const st = await api('/api/v1/onboarding/status');
        if (st.done && !b.spec.darkside) {
          spec = window.Butterfly.ascend(b.spec);
          crowned = true;
          try {
            if (!sessionStorage.getItem('macksie-ascended')) {
              sessionStorage.setItem('macksie-ascended', '1');
              status('The First Six are complete. Your butterfly rises crowned — a celebration, not a rank.');
            }
          } catch {}
        }
      } catch {}
      gb.innerHTML = window.Butterfly.render(spec, { uid: 'glass' });
      gb.style.setProperty('--flap-hz', spec.motion.hz);
      gb.classList.toggle('still', b.config.prefs.motion === 'still');
      gb.classList.toggle('gentle', b.config.prefs.motion === 'reduced');
      gb.classList.toggle('simple', b.config.prefs.simple === true);
      gb.classList.toggle('ascended', crowned);
    }
    renderDoorway(b);
    const w = await api('/api/v1/world');
    renderWorld(w.world);
  } catch (e) { status(e.message); }
}
function renderDoorway(b) {
  const p = $('#doorway-panel');
  if (!p) return;
  if (b.darkside.open) {
    p.innerHTML = `<div class="doorway-open"><h3>The doorway stands open</h3><p class="dim">You are through it — a theatrical shadow, not a verdict. Step back any time; everything you keep comes with you.</p><button data-darkside="off">Step back into the light</button></div>`;
    return;
  }
  if (b.darkside.eligible) {
    p.innerHTML = `<div class="doorway-ask"><h3>A doorway shivers</h3><p class="dim">Your wings match the experimental gate (rule v${b.darkside.ruleVersion}). It opens only if you choose it, only while you are grown, and it changes nothing about your standing. No distressing material waits inside — only shadow and ember.</p><button data-darkside="on">Knock, and step through</button></div>`;
    return;
  }
  p.innerHTML = `<div class="card-flat"><p class="dim">No doorway here. The hidden gate answers one experimental combination only, and only for grown travellers who opt in. Soft travellers always remain in the light.</p></div>`;
}
document.addEventListener('click', async (e) => {
  const reform = e.target.closest('[data-reform]');
  if (reform) {
    // Voluntary reformation: back through the chrysalis to a fresh
    // caterpillar state. Nothing is deleted — re-choosing regrows wings.
    try {
      await api('/api/v1/me/butterfly', { method: 'PUT', body: JSON.stringify({ character: 'dame', ward: 'hearth', seals: ['good', 'kin', 'lore'], prefs: { motion: 'full', simple: false, darksideOptIn: false } }) });
      try { sessionStorage.removeItem('macksie-ascended'); } catch {}
      status('Reformed. The chrysalis waits; choose anew whenever you wish.');
      loadGlass(); loadCompanion();
    } catch (err) { status(err.message); }
    return;
  }
  const b = e.target.closest('[data-darkside]');
  if (!b) return;
  try {
    const cur = await api('/api/v1/me/butterfly');
    const prefs = { motion: cur.config.prefs.motion, simple: cur.config.prefs.simple, darksideOptIn: b.dataset.darkside === 'on' };
    await api('/api/v1/me/butterfly', { method: 'PUT', body: JSON.stringify({ character: cur.config.character, ward: cur.config.ward, seals: cur.config.seals, prefs }) });
    status(b.dataset.darkside === 'on' ? 'Through the doorway. Only shadow and ember — step back any time.' : 'Back in the light. Everything came with you.');
    loadGlass(); loadCompanion();
  } catch (err) { status(err.message); }
});
$('#f-bfly').addEventListener('submit', async (e) => {
  e.preventDefault();
  const f = new FormData(e.target);
  const seals = $$('#bfly-seals input:checked').map((c) => c.value);
  try {
    const r = await api('/api/v1/me/butterfly', { method: 'PUT', body: JSON.stringify({ character: f.get('character'), ward: f.get('ward'), seals, prefs: { motion: f.get('motion'), simple: f.get('simple') === 'on' } }) });
    status('Wings grown' + (r.darkside.open ? ' — and the doorway stands open.' : '.'));
    loadGlass(); loadCompanion();
  } catch (err) { status(err.message); }
});
function renderWorld(w) {
  const el = $('#world');
  if (!el) return;
  const link = (id, text) => `<a href="#" data-thread="${esc(id)}">${esc(text)}</a>`;
  // The wisp: first replies guide without fanfare. It is documented in the
  // developer notes, never advertised — a discovery, not a feature tour.
  const wisp = (w.guidance || []).map((g) => `<div class="wisp"><span class="wisp-glow" aria-hidden="true"></span><p>Something stirs near <strong>${esc(g.text)}</strong> — ${g.replies} new voice${g.replies === 1 ? '' : 's'}. <a href="#" data-thread="${esc(g.threadId)}">Follow</a> · <button data-dismiss="${esc(g.threadId)}">Let rest</button></p></div>`).join('');
  el.innerHTML = wisp +
    `<h3>Doorways (${w.doorways.length})</h3>` + (w.doorways.map((k) => `<div class="card-flat"><p><span class="mark">◈</span> ${esc(k.name)} <span class="dim">· ${k.rooms} rooms</span></p></div>`).join('') || '<p class="dim">No doorways yet. Keeps raise them.</p>') +
    `<h3>Lights (${w.lights.length})</h3>` + (w.lights.map((l) => `<div class="card-flat"><p><span class="mark">✦</span> <a href="#" data-hub="${esc(l.canonical)}">${esc(l.canonical)}</a> <span class="dim">· ${l.souls} souls</span></p></div>`).join('') || '<p class="dim">No shared words yet.</p>') +
    `<h3>Buildings (${w.buildings.length})</h3>` + (w.buildings.map((t) => `<div class="card-flat"><p><span class="mark">▣</span> ${esc(t.title)}</p></div>`).join('') || '<p class="dim">No finished work yet.</p>') +
    `<h3>Books (${w.books.length})</h3>` + (w.books.map((t) => `<div class="card-flat"><p><span class="mark">❧</span> ${link(t.id, t.text)} <span class="dim">· ${t.replies} replies</span></p></div>`).join('') || '<p class="dim">No questions yet.</p>');
}
document.addEventListener('click', async (e) => {
  const b = e.target.closest('[data-dismiss]');
  if (!b) return;
  e.preventDefault();
  try { await api('/api/v1/world/dismiss', { method: 'POST', body: JSON.stringify({ threadId: b.dataset.dismiss }) }); loadGlass(); } catch (err) { status(err.message); }
});

/* Accords */
async function loadAccords() {
  await ensureSeals('#accord-seals');
  try {
    const r = await api('/api/v1/accords');
    $('#accords').innerHTML = r.accords.map((a) => {
      const poll = a.poll ? `<div class="poll"><p><strong>${esc(a.poll.question)}</strong> <span class="dim">· ${a.poll.total} respondents · a poll records choices, it settles nothing</span></p>` +
        a.poll.options.map((o, i) => `<button data-vote="${esc(a.id)}:${i}">${esc(o.text)} (${o.votes})${a.poll.myVote === i ? ' ✓' : ''}</button>`).join(' ') + `</div>` : `<p class="dim">No poll yet.</p>`;
      return `<div class="thread"><h3><a href="#" data-thread="${esc(a.thread.id)}">${esc(a.thread.text)}</a></h3><div class="seal-row">${sealsOf(a.thread)}</div>
        <p class="dim">Founder ${esc(a.founder ? a.founder.name : '?')}</p>
        <h3>Sources</h3>${a.sources.map((s) => `<div class="reply"><div>${esc(s.title)}</div>${s.url ? `<div><a href="${esc(s.url)}" target="_blank" rel="noopener">${esc(s.url)}</a></div>` : ''}${s.note ? `<div class="dim">${esc(s.note)}</div>` : ''}</div>`).join('') || '<p class="dim">No sources yet.</p>'}
        <form data-accord-src="${esc(a.id)}"><label>Title <input name="title" maxlength="120" required></label><label>Link (http[s]) <input name="url" maxlength="500"></label><button type="submit">Add source</button></form>
        <h3>Perspectives (opinions, labelled)</h3>${a.perspectives.map((x) => `<div class="reply"><div class="who">${esc(x.label)} · opinion</div><div>${esc(x.text)}</div></div>`).join('') || '<p class="dim">No perspectives yet.</p>'}
        <form data-accord-per="${esc(a.id)}"><label>Label <input name="label" maxlength="40" required></label><label>View <input name="text" maxlength="500" required></label><button type="submit">Add perspective</button></form>
        <h3>Poll</h3>${poll}
        <form data-accord-poll="${esc(a.id)}"><label>Question <input name="question" maxlength="140"></label><label>Options (comma separated, 2–6) <input name="options"></label><button type="submit">Set poll (founder)</button></form>
      </div>`;
    }).join('') || '<p class="dim">No Accords yet. Open the first hard question.</p>';
  } catch (e) { status(e.message); }
}
$('#f-accord').addEventListener('submit', async (e) => {
  e.preventDefault();
  const f = new FormData(e.target);
  const payload = { seals: pickedSeals($('#accord-seals')), publicConsent: f.get('publicConsent') === 'on' };
  if (String(f.get('threadId') || '').trim()) payload.threadId = String(f.get('threadId')).trim();
  else payload.text = String(f.get('text') || '');
  try {
    await api('/api/v1/accords', { method: 'POST', body: JSON.stringify(payload) });
    status('Accord opened. Keep it balanced.');
    e.target.reset(); loadAccords();
  } catch (err) { status(err.message); }
});
document.addEventListener('submit', async (e) => {
  const src = e.target.closest('[data-accord-src]');
  const per = e.target.closest('[data-accord-per]');
  const pol = e.target.closest('[data-accord-poll]');
  if (!src && !per && !pol) return;
  e.preventDefault();
  const f = new FormData(e.target);
  try {
    if (src) await api('/api/v1/accords/' + encodeURIComponent(src.dataset.accordSrc) + '/sources', { method: 'POST', body: JSON.stringify({ title: f.get('title'), url: f.get('url') }) });
    if (per) await api('/api/v1/accords/' + encodeURIComponent(per.dataset.accordPer) + '/perspectives', { method: 'POST', body: JSON.stringify({ label: f.get('label'), text: f.get('text') }) });
    if (pol) await api('/api/v1/accords/' + encodeURIComponent(pol.dataset.accordPoll) + '/poll', { method: 'POST', body: JSON.stringify({ question: f.get('question'), options: String(f.get('options') || '').split(',').map((s) => s.trim()).filter(Boolean) }) });
    status('Kept.');
    e.target.reset(); loadAccords();
  } catch (err) { status(err.message); }
});
document.addEventListener('click', async (e) => {
  const b = e.target.closest('[data-vote]');
  if (!b) return;
  const [id, idx] = b.dataset.vote.split(':');
  try { await api('/api/v1/accords/' + encodeURIComponent(id) + '/votes', { method: 'POST', body: JSON.stringify({ option: Number(idx) }) }); loadAccords(); } catch (err) { status(err.message); }
});
$('#b-read').addEventListener('click', async (e) => {
  e.preventDefault();
  try {
    const n = await api('/api/v1/notifications');
    const ids = n.notifications.filter((x) => !x.read).map((x) => x.id);
    if (ids.length) await api('/api/v1/notifications/read', { method: 'POST', body: JSON.stringify({ ids }) });
    status(ids.length ? 'Notices read.' : 'Already quiet.');
    loadCompanion();
  } catch (err) { status(err.message); }
});

/* go */
loadSeals();
loadOnboarding();
loadCompanion();
// Deep links from the Atrium doors: /realm.html#/dispatch opens Dispatch, etc.
(function () {
  const m = /^#\/([a-z]+)$/.exec(location.hash || '');
  const views = ['begin', 'manor', 'ask', 'love', 'teach', 'need', 'words', 'commons', 'glass', 'keeps', 'dispatch', 'pulse', 'kin', 'forge', 'beacon'];
  show(m && views.indexOf(m[1]) >= 0 ? m[1] : 'begin');
})();
