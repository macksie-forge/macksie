'use strict';
/* Forge Looking Glass — console client. Two interfaces (graphical and
   text) share ONE fetch layer: forgeFetch is the only door to the API,
   and the API is read-only, so this client can look but never touch.
   History shown here is real Git history; UNKNOWN is a first-class
   answer and is displayed as itself, never dressed up as fact. */
(function () {
  var API = '/api/forge/v1';
  var state = { world: null, timeline: null, moment: null, path: '' };

  async function forgeFetch(path) {
    var res = await fetch(API + path, { headers: { Accept: 'application/json' } });
    var body = await res.json().catch(function () { return {}; });
    if (!res.ok || body.ok === false) throw new Error(body.error || ('HTTP ' + res.status));
    return body;
  }

  function el(tag, text) {
    var n = document.createElement(tag);
    if (text != null) n.textContent = text;
    return n;
  }
  function out(node) {
    var panel = document.getElementById('forge-out');
    panel.textContent = '';
    panel.appendChild(node);
  }
  function pre(text) { return el('pre', text); }
  function fail(err) { out(pre('The glass is cloudy: ' + err.message)); }
  function ask(label, fallback) {
    var v = window.prompt(label, fallback || '');
    return v == null ? null : v.trim();
  }
  function needWorld() {
    if (state.world) return true;
    out(pre('Choose a world first (01 EXPLORE WORLDS).'));
    return false;
  }
  function needMoment() {
    if (state.moment) return true;
    out(pre('Choose a moment first (03 VIEW MOMENTS).'));
    return false;
  }

  // 01 — the worlds: only authorized repositories appear.
  async function exploreWorlds() {
    var body = await forgeFetch('/worlds');
    var box = el('div');
    box.appendChild(el('h3', 'Worlds'));
    body.worlds.forEach(function (w) {
      var line = el('button', w.slug + (w.empty ? ' — empty' : ' — head ' + String(w.head).slice(0, 12)));
      line.addEventListener('click', function () { state.world = w.slug; chooseTimeline(); });
      box.appendChild(line);
    });
    if (!body.worlds.length) box.appendChild(el('p', 'UNKNOWN — no worlds are authorized on this server.'));
    out(box);
  }

  // 02 — timelines: real branches with honest divergence.
  async function chooseTimeline() {
    if (!needWorld()) return;
    var body = await forgeFetch('/worlds/' + state.world + '/timelines');
    if (body.empty) { out(pre('This world is empty — no timelines yet.')); return; }
    var box = el('div');
    box.appendChild(el('h3', 'Timelines of ' + state.world));
    body.timelines.forEach(function (t) {
      var label = t.name + ' — ' + String(t.head).slice(0, 12) +
        (t.diverged == null ? '' : ' — ahead ' + t.ahead + ', behind ' + t.behind);
      var line = el('button', label);
      line.addEventListener('click', function () { state.timeline = t.name; viewMoments(); });
      box.appendChild(line);
    });
    out(box);
  }

  // 03 — moments: paginated commits, full object identity.
  async function viewMoments() {
    if (!needWorld()) return;
    var tl = state.timeline || 'master';
    var body = await forgeFetch('/worlds/' + state.world + '/moments?timeline=' + encodeURIComponent(tl) + '&limit=30');
    var box = el('div');
    box.appendChild(el('h3', 'Moments on ' + tl));
    body.moments.forEach(function (m) {
      var line = el('button', m.sha.slice(0, 12) + ' — ' + m.subject);
      line.addEventListener('click', function () { state.moment = m.sha; lookingGlass(); });
      box.appendChild(line);
    });
    out(box);
  }

  // 04 — the looking glass: one moment and its real diff.
  async function lookingGlass() {
    if (!needWorld() || !needMoment()) return;
    var got = await forgeFetch('/worlds/' + state.world + '/moments/' + state.moment);
    var diff = await forgeFetch('/worlds/' + state.world + '/diff/' + state.moment);
    var m = got.moment;
    var text = m.sha + '\n' + m.subject + '\nparents: ' + (m.parents.join(', ') || 'none') + '\n\n' + diff.diff;
    if (diff.note) text += '\n\n' + diff.note;
    out(pre(text));
  }

  // 05 — milestones: tags, or UNKNOWN when a world keeps none.
  async function viewMilestones() {
    if (!needWorld()) return;
    var body = await forgeFetch('/worlds/' + state.world + '/milestones');
    if (!body.milestones.length) { out(pre('UNKNOWN — no milestones are recorded for this world.')); return; }
    out(pre(body.milestones.map(function (m) { return m.name + ' — ' + (m.note || ''); }).join('\n')));
  }

  // 06 — return: back to the worlds, state kept.
  function returnHome() { exploreWorlds().catch(fail); }

  // 07 — codex lookup: a file fingerprint, never a Git object id.
  async function codexLookup() {
    if (!needWorld()) return;
    var fp = ask('File fingerprint (64 hex characters)');
    if (!fp) return;
    var body = await forgeFetch('/worlds/' + state.world + '/codex/' + encodeURIComponent(fp));
    out(pre(body.unknown ? 'UNKNOWN — no catalog record for that fingerprint.' : JSON.stringify(body, null, 2)));
  }

  // 08 — eon chronology: one date-sorted stream, git time labeled.
  async function eonChronology() {
    if (!needWorld()) return;
    var body = await forgeFetch('/worlds/' + state.world + '/eon?limit=30');
    if (!body.events.length) { out(pre('No events yet — this world is empty.')); return; }
    out(pre(body.events.map(function (e) {
      return new Date(e.gitAt).toISOString() + ' — ' + e.subject + ' (git time; verified: ' + (e.verifiedAt || 'UNKNOWN') + ')';
    }).join('\n')));
  }

  // 09 — travel: walk the tree of the chosen moment.
  async function travel() {
    if (!needWorld() || !needMoment()) return;
    var path = ask('Path within the moment (blank for the root)', state.path);
    if (path == null) return;
    state.path = path;
    var body = await forgeFetch('/worlds/' + state.world + '/tree/' + state.moment + '?path=' + encodeURIComponent(path));
    var box = el('div');
    box.appendChild(el('h3', 'Tree at ' + (path || '/')));
    body.entries.forEach(function (e) {
      var line = el('button', (e.kind === 'tree' ? '▸ ' : '· ') + e.name);
      line.addEventListener('click', function () {
        state.path = path ? path + '/' + e.name : e.name;
        if (e.kind === 'tree') travel(); else readFile();
      });
      box.appendChild(line);
    });
    out(box);
  }

  // 10 — compare: the same file at two moments, diffed honestly.
  async function compare() {
    if (!needWorld()) return;
    var path = ask('File path to compare', state.path);
    if (!path) return;
    var a = ask('First moment (sha)', state.moment);
    var b = ask('Second moment (sha)', state.moment);
    if (!a || !b) return;
    var body = await forgeFetch('/worlds/' + state.world + '/compare?a=' + encodeURIComponent(a) +
      '&b=' + encodeURIComponent(b) + '&path=' + encodeURIComponent(path));
    out(pre(body.identical ? 'Identical at both moments.' : body.diff));
  }

  // 11 — read file: text as text; HTML only inside a script-shut sandbox.
  async function readFile() {
    if (!needWorld() || !needMoment()) return;
    var path = ask('File path to read', state.path);
    if (!path) return;
    var body = await forgeFetch('/worlds/' + state.world + '/file/' + state.moment + '?path=' + encodeURIComponent(path));
    if (body.binary) { out(pre(path + ' is binary (' + body.bytes + ' bytes) — named, never rendered.')); return; }
    if (/\.html?$/i.test(path)) {
      var frame = document.createElement('iframe');
      frame.setAttribute('sandbox', '');
      frame.srcdoc = body.text;
      out(frame);
      return;
    }
    out(pre(body.text));
  }

  var MENU = [
    ['01 EXPLORE WORLDS', exploreWorlds],
    ['02 CHOOSE TIMELINE', chooseTimeline],
    ['03 VIEW MOMENTS', viewMoments],
    ['04 LOOKING GLASS', lookingGlass],
    ['05 VIEW MILESTONES', viewMilestones],
    ['06 RETURN', returnHome],
    ['07 CODEX LOOKUP', codexLookup],
    ['08 EON CHRONOLOGY', eonChronology],
    ['09 TRAVEL', travel],
    ['10 COMPARE', compare],
    ['11 READ FILE', readFile],
  ];

  function mount() {
    var root = document.getElementById('forge-console');
    if (!root) return;
    var nav = el('nav');
    MENU.forEach(function (item) {
      var b = el('button', item[0]);
      b.addEventListener('click', function () { Promise.resolve(item[1]()).catch(fail); });
      nav.appendChild(b);
    });
    var panel = el('div');
    panel.id = 'forge-out';
    root.appendChild(nav);
    root.appendChild(panel);
  }
  if (typeof document !== 'undefined') {
    if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', mount);
    else mount();
  }
  if (typeof window !== 'undefined') window.ForgeConsole = { forgeFetch: forgeFetch, menu: MENU.map(function (i) { return i[0]; }), state: state };
}());
