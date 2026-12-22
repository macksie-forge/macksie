'use strict';
/* Macksie landing server — zero dependencies (Node >=20).
   Serves the single-page site + mailing-list API.
   Signups are stored BEFORE any email is attempted; mail failure never loses a signup. */
const http = require('node:http');
const fs = require('node:fs');
const path = require('node:path');
const crypto = require('node:crypto');
const net = require('node:net');
const tls = require('node:tls');
const core = require('./macksie-core.js');
const forge = require('./forge.js');
const trolls = require('./trolls.js');
const iptv = require('./iptv.js');
const rss = require('./rss.js');
const library = require('./library.js');
const bank = require('./bank.js');
const tally = require('./tally.js');
const proof = require('./proof.js');
const siteConfig = require('./site-config.js');
const lives = require('./lives.js');
const museum = require('./museum.js');
const directory = require('./directory.js');

const PORT = Number(process.env.PORT || 4173);
const HOST = process.env.HOST || '127.0.0.1';
const PUBLIC_DIR = path.join(__dirname, 'public');
const DATA_DIR = process.env.MACKSIE_DATA_DIR || path.join(__dirname, 'data');
// The public website: the First Tablet is the entrance (/), the journey
// game stays at /melee.html (its /triangle.html, /grid.html and
// /black-gate.html aliases serve the same journey, untouched), and the
// Scroll petition lives at /enter.html — /login and /join redirect there,
// because there is no password door on the website. The /api/* endpoints,
// /confirm and /unsubscribe stay for the Android app and the signup mail
// flow. Nothing else is proxied or served to browsers.
const APP_ORIGIN = (process.env.MACKSIE_APP_ORIGIN || '').replace(/\/$/, '');
const VERSION = '0.3.0';
const CORE_DATA_DIR = DATA_DIR; // core store lives beside the entrance stores
const DB_FILE = path.join(DATA_DIR, 'subscribers.json');
const APP_FILE = path.join(DATA_DIR, 'applications.json');
const OUTBOX_DIR = path.join(DATA_DIR, 'outbox');
const PUBLIC_BASE = (process.env.PUBLIC_BASE_URL || `http://127.0.0.1:${PORT}`).replace(/\/$/, '');
const NOTIFY_TO = process.env.MACKSIE_NOTIFY_TO || 'hello@macksie.com';
const FROM_ADDR = process.env.MACKSIE_FROM || 'hello@macksie.com';
const CONFIRM_TTL_MS = 48 * 3600 * 1000;

fs.mkdirSync(OUTBOX_DIR, { recursive: true });

/* ---------- store ---------- */
function loadDB() {
  try { return JSON.parse(fs.readFileSync(DB_FILE, 'utf8')); }
  catch { return { subscribers: [] }; }
}
function saveDB(db) {
  const tmp = DB_FILE + '.tmp';
  fs.writeFileSync(tmp, JSON.stringify(db, null, 2), { mode: 0o600 });
  fs.renameSync(tmp, DB_FILE);
}
function loadApps() {
  try { return JSON.parse(fs.readFileSync(APP_FILE, 'utf8')); }
  catch { return { applications: [] }; }
}
function saveApps(db) {
  const tmp = APP_FILE + '.tmp';
  fs.writeFileSync(tmp, JSON.stringify(db, null, 2), { mode: 0o600 });
  fs.renameSync(tmp, APP_FILE);
}
const hash = (s) => crypto.createHash('sha256').update(s).digest('hex');
const newToken = () => crypto.randomBytes(32).toString('base64url');

/* ---------- rate limiting (per IP, persisted in memory) ---------- */
const hits = new Map(); // bucket+ip -> [timestamps]; buckets keep signup, accounts, and mail honest separately
function rateLimited(ip, bucket) {
  const now = Date.now();
  const k = (bucket || 'global') + ':' + ip;
  const arr = (hits.get(k) || []).filter((t) => now - t < 3600e3);
  arr.push(now); hits.set(k, arr);
  const lastMin = arr.filter((t) => now - t < 60e3).length;
  return lastMin > 5 || arr.length > 10;
}

/* ---------- validation ---------- */
const EMAIL_RE = /^[^\s@]{1,64}@[^\s@]{1,255}\.[^\s@]{2,}$/;
function validEmail(e) {
  if (!e || e.length > 254 || !EMAIL_RE.test(e)) return false;
  const domain = e.split('@')[1].toLowerCase();
  if (domain.includes('..') || domain.startsWith('.') || domain.startsWith('-')) return false;
  return true;
}

/* ---------- mail: real SMTP if configured, else file outbox. Never throws. ----------
   Automated outbound question campaigns stay OFF: OUTBOUND_CAMPAIGNS_ENABLED
   is false and there is no code path that bulk-sends. Only transactional
   mail (confirmations, Manor keys, reply notices, red-flag operator mail)
   moves, one recipient at a time. */
const OUTBOUND_CAMPAIGNS_ENABLED = false;
const dkim = require('./dkim.js');

function foldSubject(s) {
  const t = String(s);
  if (/^[\x20-\x7e]*$/.test(t) && t.length <= 78) return t;
  return '=?UTF-8?B?' + Buffer.from(t, 'utf8').toString('base64') + '?=';
}
function mailDomain() {
  try { return new URL(PUBLIC_BASE).hostname; } catch { return 'macksie.com'; }
}
function buildMessage(mail) {
  const id = `${Date.now()}-${crypto.randomBytes(8).toString('hex')}`;
  const messageId = `<${id}@${mailDomain()}>`;
  const headers = [
    { name: 'Message-ID', value: messageId },
    { name: 'Date', value: new Date().toUTCString() },
    { name: 'From', value: FROM_ADDR },
    { name: 'To', value: mail.to },
    { name: 'Subject', value: foldSubject(mail.subject) },
    { name: 'MIME-Version', value: '1.0' },
    { name: 'Content-Type', value: 'text/plain; charset=utf-8' },
    { name: 'Content-Transfer-Encoding', value: '8bit' },
    { name: 'X-Macksie-Thread', value: mail.threadId || 'none' },
  ];
  let text = headers.map((h) => `${h.name}: ${h.value}`).join('\r\n');
  const cfg = dkim.loadDkimConfig();
  if (cfg) {
    try {
      text += '\r\n' + dkim.dkimSign({ headers, body: mail.text, domain: cfg.domain, selector: cfg.selector, keyPem: cfg.keyPem });
    } catch {}
  }
  text += '\r\n\r\n' + String(mail.text).replace(/\r\n/g, '\n').replace(/\r/g, '\n').replace(/\n/g, '\r\n');
  return { text, messageId, dkimSigned: Boolean(cfg) };
}
// Persistent outbox: queued mail waits here (dev simulator) or retries here
// (SMTP failures). Meta rides alongside so retries survive restarts.
function queueMailFile(mail, error) {
  const id = `${Date.now()}-${crypto.randomBytes(4).toString('hex')}`;
  const built = buildMessage(mail);
  fs.writeFileSync(path.join(OUTBOX_DIR, id + '.eml'), built.text + '\r\n', { mode: 0o600 });
  fs.writeFileSync(path.join(OUTBOX_DIR, id + '.json'), JSON.stringify({ to: mail.to, subject: mail.subject, text: mail.text, threadId: mail.threadId || null, attempts: 0, nextRetry: Date.now(), error: error || null, messageId: built.messageId }), { mode: 0o600 });
  return { queued: true, via: process.env.SMTP_HOST ? 'smtp-queue' : 'file-outbox', id, messageId: built.messageId };
}
function readReply(sock) {
  return new Promise((resolve, reject) => {
    let buf = '';
    const onData = (d) => {
      buf += d.toString();
      if (!buf.endsWith('\n')) return;
      const lines = buf.split('\n');
      const last = lines[lines.length - 2] || '';
      // multiline replies continue with "XYZ-"; the final line uses "XYZ ".
      if (/^\d{3} /.test(last)) { cleanup(); resolve(lines.slice(0, -1).join('\n')); }
    };
    const onErr = (e) => { cleanup(); reject(e); };
    const onTimeout = () => { cleanup(); reject(new Error('smtp-timeout')); };
    const cleanup = () => { sock.off('data', onData); sock.off('error', onErr); sock.setTimeout(0); };
    sock.on('data', onData); sock.once('error', onErr);
    sock.setTimeout(20000, onTimeout);
  });
}
async function sendSmtp(mail) {
  const host = process.env.SMTP_HOST; if (!host) return null;
  const port = Number(process.env.SMTP_PORT || 587);
  const implicitTls = process.env.SMTP_SECURE === 'true' || port === 465;
  const user = process.env.SMTP_USER || '', pass = process.env.SMTP_PASS || '';
  const insecure = process.env.SMTP_INSECURE === 'true'; // loopback dev/test only
  const built = buildMessage(mail);
  let sock = null;
  const drop = () => { try { if (sock) sock.destroy(); } catch {} sock = null; };
  try {
    sock = implicitTls
      ? tls.connect(port, host, { servername: host, rejectUnauthorized: !insecure })
      : net.connect(port, host);
    await new Promise((resolve, reject) => { sock.once('connect', resolve); sock.once('secureConnect', resolve); sock.once('error', reject); });
    const ehloHost = mailDomain();
    const greet = await readReply(sock);
    if (!greet.startsWith('220')) throw new Error('smtp-greet-' + greet.slice(0, 3));
    sock.write(`EHLO ${ehloHost}\r\n`);
    let ehlo = await readReply(sock);
    if (!implicitTls && ehlo.toUpperCase().split('\n').some((l) => /250[ -]STARTTLS/.test(l.toUpperCase()))) {
      sock.write('STARTTLS\r\n');
      const st = await readReply(sock);
      if (!st.startsWith('220')) throw new Error('smtp-starttls-' + st.slice(0, 3));
      sock = tls.connect({ socket: sock, servername: host, rejectUnauthorized: !insecure });
      await new Promise((resolve, reject) => { sock.once('secureConnect', resolve); sock.once('error', reject); });
      sock.write(`EHLO ${ehloHost}\r\n`);
      ehlo = await readReply(sock);
    }
    if (user) {
      const upper = ehlo.toUpperCase();
      if (/250[ -]AUTH[^\n]*PLAIN/.test(upper)) {
        sock.write(`AUTH PLAIN ${Buffer.from(`\0${user}\0${pass}`).toString('base64')}\r\n`);
      } else {
        sock.write('AUTH LOGIN\r\n');
        let r = await readReply(sock);
        if (!r.startsWith('334')) throw new Error('smtp-auth-start-' + r.slice(0, 3));
        sock.write(Buffer.from(user).toString('base64') + '\r\n');
        r = await readReply(sock);
        if (!r.startsWith('334')) throw new Error('smtp-auth-user-' + r.slice(0, 3));
        sock.write(Buffer.from(pass).toString('base64') + '\r\n');
      }
      const ar = await readReply(sock);
      if (!ar.startsWith('235')) throw new Error('smtp-auth-' + ar.slice(0, 3));
    }
    sock.write(`MAIL FROM:<${FROM_ADDR}>\r\n`);
    let r = await readReply(sock);
    if (!r.startsWith('250')) throw new Error('smtp-mailfrom-' + r.slice(0, 3));
    sock.write(`RCPT TO:<${mail.to}>\r\n`);
    r = await readReply(sock);
    if (!r.startsWith('250') && !r.startsWith('251')) throw new Error('smtp-rcpt-' + r.slice(0, 3));
    sock.write('DATA\r\n');
    r = await readReply(sock);
    if (!r.startsWith('354')) throw new Error('smtp-data-' + r.slice(0, 3));
    sock.write(built.text + '\r\n.\r\n');
    r = await readReply(sock);
    if (!r.startsWith('250')) throw new Error('smtp-body-' + r.slice(0, 3));
    try { sock.write('QUIT\r\n'); } catch {}
    try { sock.end(); } catch {}
    sock = null;
    return { sent: true, via: 'smtp', messageId: built.messageId, dkimSigned: built.dkimSigned };
  } catch (e) {
    drop();
    return { sent: false, error: String((e && e.message) || e) };
  }
}
async function retryOutbox() {
  // Bounded, best-effort: oldest due first, at most 3 per call. Never throws.
  try {
    if (!process.env.SMTP_HOST) return;
    const files = fs.readdirSync(OUTBOX_DIR).filter((f) => f.endsWith('.json')).sort().slice(0, 3);
    for (const f of files) {
      const p = path.join(OUTBOX_DIR, f);
      let meta = null;
      try { meta = JSON.parse(fs.readFileSync(p, 'utf8')); } catch { continue; }
      if (!meta || meta.attempts >= 10 || (meta.nextRetry && meta.nextRetry > Date.now())) continue;
      const r = await sendSmtp({ to: meta.to, subject: meta.subject, text: meta.text, threadId: meta.threadId });
      if (r && r.sent) { try { fs.unlinkSync(p); fs.unlinkSync(p.replace(/\.json$/, '.eml')); } catch {} }
      else {
        meta.attempts = (meta.attempts || 0) + 1;
        meta.nextRetry = Date.now() + Math.min(24 * 3600 * 1000, 5 * 60 * 1000 * Math.pow(2, meta.attempts));
        meta.error = r ? r.error : 'unknown';
        try { fs.writeFileSync(p, JSON.stringify(meta), { mode: 0o600 }); } catch {}
      }
    }
  } catch {}
}
async function deliver(mail) {
  // Returns a delivery record; NEVER throws. Persistence is independent.
  try {
    const smtp = await sendSmtp(mail);
    if (smtp && smtp.sent) { retryOutbox().catch(() => {}); return smtp; }
    if (smtp && smtp.error) { const f = queueMailFile(mail, smtp.error); return { sent: false, queued: f.queued, via: f.via, messageId: f.messageId, smtpError: smtp.error }; }
    const f = queueMailFile(mail, null); return { sent: false, queued: true, via: f.via, messageId: f.messageId };
  } catch (e) { try { queueMailFile(mail, String((e && e.message) || e)); } catch {} return { sent: false, queued: true, via: 'file-outbox', error: String((e && e.message) || e) }; }
}

/* ---------- helpers ---------- */
function json(res, code, obj) {
  const b = JSON.stringify(obj);
  res.writeHead(code, { 'Content-Type': 'application/json; charset=utf-8', 'Cache-Control': 'no-store', 'X-Content-Type-Options': 'nosniff' });
  res.end(b);
}
function readBody(req) {
  return new Promise((resolve, reject) => {
    let s = ''; req.on('data', (c) => { s += c; if (s.length > 16384) reject(new Error('too-large')); });
    req.on('end', () => resolve(s)); req.on('error', reject);
  });
}
/* The museum's publish carries photographs as base64 — the form-sized
   cap above would refuse a real picture, so the publish road reads
   with a photograph-sized cap of its own. */
function readBodyLarge(req) {
  return new Promise((resolve, reject) => {
    let s = ''; req.on('data', (c) => { s += c; if (s.length > 64 * 1024 * 1024) reject(new Error('too-large')); });
    req.on('end', () => resolve(s)); req.on('error', reject);
  });
}
const MIME = { '.html': 'text/html; charset=utf-8', '.css': 'text/css; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.svg': 'image/svg+xml', '.png': 'image/png', '.jpg': 'image/jpeg', '.jpeg': 'image/jpeg', '.webp': 'image/webp', '.woff2': 'font/woff2', '.ttf': 'font/ttf', '.json': 'application/json' };
/* A 404 in the Tablet's language — a wrong turn on the website should
   still feel like Macksie, and should point at the real doors. API
   paths keep the plain text response their clients expect. */
const NOT_FOUND_HTML = '<!doctype html><html lang="en"><head><meta charset="utf-8">' +
  '<meta name="viewport" content="width=device-width,initial-scale=1">' +
  '<link rel="icon" href="/favicon.svg" type="image/svg+xml"><title>NOT WRITTEN · MACKSIE</title>' +
  '<style>:root{color-scheme:dark}*{box-sizing:border-box;margin:0}body{min-height:100vh;display:flex;align-items:center;justify-content:center;' +
  'background:#FAFAF7;background-image:rgba(0,0,0,0),rgba(0,0,0,0);' +
  'color:#1D2521;font-family:"Inter",system-ui,-apple-system,"Segoe UI",Roboto,sans-serif;text-align:center;padding:32px 20px;-webkit-font-smoothing:antialiased}' +
  '.bfly{display:block;margin:0 auto;pointer-events:none}' +
  '.stone{font-size:clamp(4rem,12vw,7rem);color:#5C6862;line-height:1}' +
  '.word{font-family:system-ui,\'Times New Roman\',serif;font-size:1.5rem;font-weight:600;letter-spacing:0;margin-top:16px}' +
  '.sub{color:#5C6862;line-height:1.6;max-width:52ch;margin:10px auto 0}' +
  'nav{margin-top:34px;display:flex;gap:34px;justify-content:center;flex-wrap:wrap}' +
  'a{color:#5E2B97;text-decoration:none;font-size:1.05rem;font-weight:600}' +
  'a:hover{color:#5E2B97}a:focus-visible{outline:2px solid #5E2B97;outline-offset:2px}</style></head><body><main>' +
  '<svg width="0" height="0" style="position:absolute" aria-hidden="true"><defs><linearGradient id="wingGrad" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#9A7B24"/><stop offset=".45" stop-color="#5E2B97"/><stop offset=".8" stop-color="#9A7B24"/><stop offset="1" stop-color="#9A7B24"/></linearGradient></defs></svg>' +
  '<svg class="bfly" width="44" height="44" viewBox="0 0 100 100" aria-hidden="true"><g fill="url(#wingGrad)"><path d="M47 42C33 16 10 10 6 26c-3 13 14 20 41 24Z"/><path d="M47 56C29 54 12 60 14 72c2 11 22 10 33-4Z"/><path d="M53 42c14-26 37-32 41-16 3 13-14 20-41 24Z"/><path d="M53 56c18-2 35 4 33 16-2 11-22 10-33-4Z"/></g><ellipse cx="50" cy="54" rx="3.4" ry="17" fill="#9A7B24"/><path d="M48 38C44 28 38 22 31 19M52 38c4-10 10-16 17-19" stroke="#9A7B24" stroke-width="2.4" fill="none" stroke-linecap="round"/></svg>' +
  /* The words order (founder, 2026-11-30): the stone stays, and words
     stand beside it — what the page is, and the doors named. */
  '<p class="stone" aria-hidden="true">▢</p>' +
  '<p class="word" data-i18n="nfWord">Not written</p>' +
  '<p class="sub" data-i18n="nfSub">There is no page at this address. The doors below lead back to real rooms.</p>' +
  '<nav><a href="/" aria-label="The First Tablet">✶ <span data-i18n="nfHome">Home</span></a><a href="/game.html" aria-label="The Gate">△ <span data-i18n="doorGames">Games</span></a><a href="/enter.html" aria-label="The Scroll">✎ The Scroll</a></nav>' +
  '</main>' +
  /* The whole-site language switch (2026-11-30): the stone stands here
     too, and the 404's plain words ride with it. "The Scroll" is a
     name — it stands in every language, like the room names. */
  '<script>window.MACKSIE_PAGE_I18N = {' +
  'EN: { nfWord: "Not written", nfSub: "There is no page at this address. The doors below lead back to real rooms.", nfHome: "Home" },' +
  'ES: { nfWord: "No escrito", nfSub: "No hay una página en esta dirección. Las puertas de abajo llevan de vuelta a salas reales.", nfHome: "Inicio" },' +
  'FR: { nfWord: "Non écrit", nfSub: "Il n\'y a pas de page à cette adresse. Les portes ci-dessous ramènent à de vraies pièces.", nfHome: "Accueil" },' +
  'DE: { nfWord: "Nicht geschrieben", nfSub: "Es gibt keine Seite an dieser Adresse. Die Türen unten führen zurück in echte Räume.", nfHome: "Start" },' +
  'PT: { nfWord: "Não escrito", nfSub: "Não há uma página neste endereço. As portas abaixo levam de volta a salas reais.", nfHome: "Início" }' +
  '};</script>' +
  '<script src="/lang.js"></script>' +
  '</body></html>';
function notFound(res, url) {
  if (url && url.pathname.startsWith('/api/')) { res.writeHead(404); return res.end('Not found'); }
  res.writeHead(404, { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-cache' });
  return res.end(NOT_FOUND_HTML);
}
const INTERESTS = ['roundtable', 'architect', 'fellowship'];
const IDENTITIES = ['knight', 'dame', 'troll'];
function validIdentity(v) {
  if (v === undefined || v === null || v === '') return { identity: null };
  const id = String(v).trim().toLowerCase();
  if (!IDENTITIES.includes(id)) return { error: 'Identity must be Knight, Dame, or Troll.' };
  return { identity: id };
}
function validateInterest(data) {
  const name = String(data.name || '').trim();
  const email = String(data.email || '').trim().toLowerCase();
  const interest = String(data.interest || '').trim().toLowerCase();
  const message = String(data.message || '').trim();
  if (name.length < 1 || name.length > 80) return { error: 'Please tell us your name or preferred name.' };
  if (!validEmail(email)) return { error: 'Please enter a valid email address.' };
  if (!INTERESTS.includes(interest)) return { error: 'Please choose Roundtable or Architect.' };
  if (message.length > 1000) return { error: 'Please keep your message under 1,000 characters.' };
  return { name, email, interest, message };
}
function page(res, title, msg) {
  res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', 'X-Content-Type-Options': 'nosniff' });
  res.end('<!doctype html><html lang="en"><head><meta charset="utf-8">' +
    '<meta name="viewport" content="width=device-width,initial-scale=1">' +
    '<link rel="icon" href="/favicon.svg" type="image/svg+xml"><title>' + title + ' · Macksie</title>' +
    '<style>:root{color-scheme:dark}*{box-sizing:border-box;margin:0}body{min-height:100vh;display:flex;align-items:center;justify-content:center;' +
    'background:#FAFAF7;background-image:rgba(0,0,0,0),rgba(0,0,0,0);' +
    'color:#1D2521;font-family:"Inter",system-ui,-apple-system,"Segoe UI",Roboto,sans-serif;text-align:center;padding:32px 20px;-webkit-font-smoothing:antialiased}' +
    'main{max-width:560px}' +
    '.bfly{display:block;margin:0 auto;pointer-events:none}' +
    '.sign{font-size:clamp(3.4rem,10vw,5.6rem);color:#5E2B97;line-height:1.1}' +
    'h1{font-family:system-ui,\'Times New Roman\',serif;font-size:1.5rem;font-weight:600;letter-spacing:0;margin-top:16px}' +
    '.sub{color:#5C6862;line-height:1.6;max-width:52ch;margin:14px auto 0}.sub a{color:#5E2B97}' +
    'code{background:#FFFFFF;border:1px solid #D8DED9;border-radius:6px;padding:2px 6px;word-break:break-all}' +
    'nav{margin-top:34px}nav a{color:#5E2B97;text-decoration:none;font-size:1.05rem;font-weight:600}nav a:hover{color:#5E2B97}nav a:focus-visible{outline:2px solid #5E2B97;outline-offset:2px}</style></head>' +
    '<body><main><svg width="0" height="0" style="position:absolute" aria-hidden="true"><defs><linearGradient id="wingGrad" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#9A7B24"/><stop offset=".45" stop-color="#5E2B97"/><stop offset=".8" stop-color="#9A7B24"/><stop offset="1" stop-color="#9A7B24"/></linearGradient></defs></svg>' +
    '<svg class="bfly" width="44" height="44" viewBox="0 0 100 100" aria-hidden="true"><g fill="url(#wingGrad)"><path d="M47 42C33 16 10 10 6 26c-3 13 14 20 41 24Z"/><path d="M47 56C29 54 12 60 14 72c2 11 22 10 33-4Z"/><path d="M53 42c14-26 37-32 41-16 3 13-14 20-41 24Z"/><path d="M53 56c18-2 35 4 33 16-2 11-22 10-33-4Z"/></g><ellipse cx="50" cy="54" rx="3.4" ry="17" fill="#9A7B24"/><path d="M48 38C44 28 38 22 31 19M52 38c4-10 10-16 17-19" stroke="#9A7B24" stroke-width="2.4" fill="none" stroke-linecap="round"/></svg><p class="sign" aria-hidden="true">✶</p><h1>' + title + '</h1><p class="sub">' + msg + '</p>' +
    '<nav><a href="/" aria-label="The First Tablet">✶ Home</a></nav></main></body></html>');
}

/* ---------- API ---------- */
async function handleSubscribe(req, res, ip) {
  if (rateLimited(ip)) return json(res, 429, { ok: false, error: 'Too many attempts. Please try again in a little while.' });
  let data; try { data = JSON.parse(await readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
  if (data.website) return json(res, 200, { ok: true, status: 'pending' }); // honeypot: silently accept
  const email = String(data.email || '').trim().toLowerCase();
  if (!validEmail(email)) return json(res, 422, { ok: false, error: 'Please enter a valid email address.' });
  if (data.consent !== true) return json(res, 422, { ok: false, error: 'Please tick the consent box so we can email you.' });
  const db = loadDB();
  const existing = db.subscribers.find((s) => s.email === email);
  if (existing && existing.status === 'confirmed') return json(res, 409, { ok: false, error: 'That address is already on the list. You are all set.' });
  if (existing && existing.status === 'unsubscribed') { /* allow re-join below as fresh pending */ }
  const token = newToken();
  const now = new Date().toISOString();
  const rec = existing || { email, createdAt: now };
  Object.assign(rec, {
    email, status: 'pending', consent: true, consentAt: now,
    source: String(data.source || 'homepage').slice(0, 40), ipHash: hash(ip),
    confirmTokenHash: hash(token), confirmExpires: Date.now() + CONFIRM_TTL_MS,
    unsubTokenHash: rec.unsubTokenHash || hash(newToken()), updatedAt: now,
  });
  // unsub token must be recoverable for links: store a separate raw token encrypted? Keep hash + send raw in mail only.
  // For unsubscribe links we use a dedicated token whose hash we store; raw sent in confirmation mail.
  const unsubRaw = newToken(); rec.unsubTokenHash = hash(unsubRaw);
  if (!existing) db.subscribers.push(rec);
  saveDB(db); // persisted BEFORE any email attempt

  const confirmUrl = `${PUBLIC_BASE}/confirm?token=${encodeURIComponent(token)}`;
  const unsubUrl = `${PUBLIC_BASE}/unsubscribe?token=${encodeURIComponent(unsubRaw)}`;
  const delivery = await deliver({
    to: email, subject: 'Confirm your Macksie mailing-list signup',
    text: `Hello,\n\nPlease confirm your subscription to the Macksie mailing list:\n${confirmUrl}\n\nThis link expires in 48 hours. If you did not ask for this, ignore this email.\n\nUnsubscribe at any time: ${unsubUrl}\n\nMacksie is in development. This list sends occasional progress notes only.`,
  });
  // Optional, independent notification to the Macksie inbox. Failure here changes nothing.
  deliver({ to: NOTIFY_TO, subject: 'New Macksie mailing-list signup (pending confirmation)', text: `A signup is pending confirmation for ${email} (source: ${rec.source}). No action needed unless you want to review the list.` }).catch(() => {});
  const localHint = (!process.env.SMTP_HOST && process.env.NODE_ENV !== 'production') ? { devConfirmUrl: confirmUrl } : {};
  return json(res, 201, { ok: true, status: 'pending', message: 'Almost there, please check your inbox and confirm your signup.', delivery: delivery.sent ? 'sent' : 'queued', ...localHint });
}

async function handleInterest(req, res, ip) {
  if (rateLimited(ip)) return json(res, 429, { ok: false, error: 'Too many attempts. Please try again in a little while.' });
  let data; try { data = JSON.parse(await readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
  if (data.website) return json(res, 200, { ok: true }); // honeypot: silently accept, store nothing
  const v = validateInterest(data);
  if (v.error) return json(res, 422, { ok: false, error: v.error });
  const db = loadApps();
  const now = new Date().toISOString();
  const dupe = db.applications.find((a) => a.email === v.email && a.interest === v.interest);
  if (dupe) return json(res, 200, { ok: true, duplicate: true, message: 'We already have your expression of interest, thank you. We will be in touch at this address.' });
  const rec = { name: v.name, email: v.email, interest: v.interest, message: v.message, joinList: data.joinList === true, createdAt: now, ipHash: hash(ip) };
  db.applications.push(rec);
  saveApps(db); // persisted BEFORE any email attempt
  deliver({ to: NOTIFY_TO, subject: `Macksie: new ${v.interest} expression of interest`, text: `Name: ${v.name}\nEmail: ${v.email}\nInterest: ${v.interest}\nAlso join mailing list: ${rec.joinList ? 'yes (separate consent)' : 'no'}\nMessage: ${v.message || '(none)'}\n\nThis is an expression of interest only, not acceptance, verification, governance eligibility, employment, or entitlement to profit sharing.` }).catch(() => {});
  // Separate mailing-list consent only: create a pending double opt-in subscription.
  let listNote = '';
  if (rec.joinList) {
    const sdb = loadDB();
    const ex = sdb.subscribers.find((s) => s.email === v.email);
    if (!ex || ex.status !== 'confirmed') {
      const token = newToken(); const unsubRaw = newToken();
      const srec = ex || { email: v.email, createdAt: now };
      Object.assign(srec, { email: v.email, status: 'pending', consent: true, consentAt: now, source: 'interest-form', ipHash: hash(ip), confirmTokenHash: hash(token), confirmExpires: Date.now() + CONFIRM_TTL_MS, unsubTokenHash: hash(unsubRaw), updatedAt: now });
      if (!ex) sdb.subscribers.push(srec);
      saveDB(sdb);
      await deliver({ to: v.email, subject: 'Confirm your Macksie mailing-list signup', text: `Hello,\n\nPlease confirm your subscription to the Macksie mailing list:\n${PUBLIC_BASE}/confirm?token=${encodeURIComponent(token)}\n\nThis link expires in 48 hours.\n\nUnsubscribe at any time: ${PUBLIC_BASE}/unsubscribe?token=${encodeURIComponent(unsubRaw)}` });
      listNote = ' We also sent a separate mailing-list confirmation link, please check your inbox.';
    }
  }
  return json(res, 201, { ok: true, message: 'Thank you, your expression of interest has been recorded. This is not automatic acceptance; we will write to you at the address you gave.' + listNote });
}

function handleConfirm(res, url) {
  const token = url.searchParams.get('token') || '';
  const db = loadDB();
  const rec = db.subscribers.find((s) => s.confirmTokenHash && s.confirmTokenHash === hash(token));
  if (!rec) return page(res, 'Link not recognised', 'That confirmation link is not valid. You can sign up again on <a href="/enter">the Scroll</a>.');
  if (Date.now() > rec.confirmExpires) return page(res, 'Link expired', 'That confirmation link has expired. Please sign up again on <a href="/enter">the Scroll</a> and use the new link.');
  rec.status = 'confirmed'; rec.confirmedAt = new Date().toISOString(); rec.confirmTokenHash = null; rec.updatedAt = new Date().toISOString();
  saveDB(db);
  return page(res, 'You are on the list', 'Thank you, your Macksie mailing-list signup is confirmed. We will write only when there is real progress to share. You can unsubscribe from any email we send.');
}
function handleUnsubscribe(res, url) {
  const token = url.searchParams.get('token') || '';
  const db = loadDB();
  const rec = db.subscribers.find((s) => s.unsubTokenHash && s.unsubTokenHash === hash(token));
  if (!rec) return page(res, 'Link not recognised', 'That unsubscribe link is not valid. If you keep receiving email you did not ask for, contact hello@macksie.com.');
  rec.status = 'unsubscribed'; rec.unsubscribedAt = new Date().toISOString(); rec.updatedAt = new Date().toISOString();
  saveDB(db);
  return page(res, 'Unsubscribed', 'You have been unsubscribed from the Macksie mailing list. You will not receive further list email. To rejoin, sign up again on the Scroll page.');
}

/* ---------- API v1: signup + Fellowship interest (documented in API.md) ---------- */
async function handleSignupV1(req, res, ip) {
  if (rateLimited(ip)) return json(res, 429, { ok: false, error: 'Too many attempts. Please try again in a little while.' });
  let data; try { data = JSON.parse(await readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
  if (data.website) return json(res, 200, { ok: true, status: 'pending' }); // honeypot
  const email = String(data.email || '').trim().toLowerCase();
  if (!validEmail(email)) return json(res, 422, { ok: false, error: 'Please enter a valid email address.' });
  const idv = validIdentity(data.identity);
  if (idv.error) return json(res, 422, { ok: false, error: idv.error });
  const wantsList = data.consent === true;
  const wantsFellowship = data.fellowshipInterest === true;
  if (!wantsList && !wantsFellowship) return json(res, 422, { ok: false, error: 'Please choose the mailing list, Fellowship interest, or both.' });
  const now = new Date().toISOString();
  let listStatus = null;
  if (wantsList) {
    const db = loadDB();
    const existing = db.subscribers.find((s) => s.email === email);
    if (existing && existing.status === 'confirmed') { listStatus = 'already-confirmed'; }
    else {
      const token = newToken(); const unsubRaw = newToken();
      const rec = existing || { email, createdAt: now };
      Object.assign(rec, { email, status: 'pending', consent: true, consentAt: now, identity: idv.identity, source: String(data.source || 'entrance-0.0.1').slice(0, 40), ipHash: hash(ip), confirmTokenHash: hash(token), confirmExpires: Date.now() + CONFIRM_TTL_MS, unsubTokenHash: hash(unsubRaw), updatedAt: now });
      if (!existing) db.subscribers.push(rec);
      saveDB(db); // persisted BEFORE any email attempt
      const delivery = await deliver({ to: email, subject: 'Confirm your Macksie mailing-list signup', text: `Hello,\n\nPlease confirm your subscription to the Macksie mailing list:\n${PUBLIC_BASE}/confirm?token=${encodeURIComponent(token)}\n\nThis link expires in 48 hours. If you did not ask for this, ignore this email.\n\nUnsubscribe at any time: ${PUBLIC_BASE}/unsubscribe?token=${encodeURIComponent(unsubRaw)}\n\nMacksie sends occasional progress notes only. No unsolicited email.` });
      listStatus = delivery.sent ? 'pending-confirmation-sent' : 'pending-confirmation-queued';
    }
  }
  let fellowshipStatus = null;
  if (wantsFellowship) {
    const db = loadApps();
    const dupe = db.applications.find((a) => a.email === email && a.interest === 'fellowship');
    if (dupe) { fellowshipStatus = 'already-recorded'; }
    else {
      const place = String(data.place || '').trim().slice(0, 80);
      db.applications.push({ name: String(data.name || '').trim().slice(0, 80), email, interest: 'fellowship', identity: idv.identity, message: String(data.message || '').trim().slice(0, 1000), place, joinList: wantsList, createdAt: now, ipHash: hash(ip) });
      saveApps(db); // persisted BEFORE any email attempt
      deliver({ to: NOTIFY_TO, subject: 'Macksie: new Fellowship expression of interest', text: `Email: ${email}\nIdentity: ${idv.identity || '(not given)'}\n${place ? `Place named: ${place}\n` : ''}Also joined mailing list (separate consent): ${wantsList ? 'yes' : 'no'}\n\nThis is an expression of interest only. It is not Round Table membership, Fellowship approval, verification, or governance eligibility.` }).catch(() => {});
      fellowshipStatus = 'recorded';
    }
  }
  return json(res, 201, { ok: true, version: VERSION, list: listStatus, fellowship: fellowshipStatus, message: 'Thank you. ' + (listStatus && listStatus.startsWith('pending') ? 'Please check your inbox to confirm your mailing-list signup. ' : '') + (fellowshipStatus === 'recorded' ? 'Your Fellowship interest is recorded for consideration; it is not automatic membership.' : fellowshipStatus === 'already-recorded' ? 'We already have your Fellowship interest.' : '') });
}

/* ---------- The Scroll's raised hands (COMMONS-WORLD §6.5) ----------
   A petitioner may name a place. Members see that a hand is raised in
   a place — a count in a named place, never a person: the answer
   carries only {place, count}, no email, name, message, ipHash, or
   timestamp ever leaves by this road. */
function handleScrollHands(res) {
  const db = loadApps();
  const groups = new Map(); // normalized name -> { place (first-seen display), count }
  for (const a of db.applications || []) {
    if (!a || a.interest !== 'fellowship') continue;
    const place = String(a.place || '').trim();
    if (!place) continue;
    const key = place.toLowerCase().replace(/\s+/g, ' ');
    const g = groups.get(key);
    if (g) g.count += 1;
    else groups.set(key, { place, count: 1 });
  }
  const hands = [...groups.values()].sort((x, y) => (y.count - x.count) || x.place.localeCompare(y.place));
  return json(res, 200, { ok: true, hands });
}

/* ---------- Macksie Core v0.1 (First Six) ---------- */
const MTA_KEY = process.env.MACKSIE_MTA_KEY || '';
function coreCtx() {
  return {
    validEmail, baseUrl: PUBLIC_BASE, fromAddr: FROM_ADDR,
    notifyTo: NOTIFY_TO, smtpConfigured: Boolean(process.env.SMTP_HOST),
  };
}
function setSessionCookie(res, token) {
  const secure = PUBLIC_BASE.startsWith('https://');
  res.setHeader('Set-Cookie', `macksie_session=${encodeURIComponent(token)}; Path=/; Max-Age=2592000; HttpOnly; SameSite=Lax${secure ? '; Secure' : ''}`);
}
/* ---------- The Troll Gate (trolls.js) ---------- */
function setTrollCookie(res, token) {
  const secure = PUBLIC_BASE.startsWith('https://');
  res.setHeader('Set-Cookie', `macksie_troll=${encodeURIComponent(token)}; Path=/; Max-Age=31536000; HttpOnly; SameSite=Lax${secure ? '; Secure' : ''}`);
}
function setKeeperCookie(res, token) {
  const secure = PUBLIC_BASE.startsWith('https://');
  res.setHeader('Set-Cookie', `macksie_keeper=${encodeURIComponent(token)}; Path=/; Max-Age=604800; HttpOnly; SameSite=Lax${secure ? '; Secure' : ''}`);
}
/* The troll flow pages speak in signs now (the wordless order,
   SYMBOLS.md): the caller passes a sign for the state and a body of
   signs + the troll's own data. The title still lands in <title>,
   where words are allowed — invisible text is not site language. */
function trollPage(res, title, sign, bodyHtml) {
  res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', 'X-Content-Type-Options': 'nosniff' });
  res.end('<!doctype html><html lang="en"><head><meta charset="utf-8">' +
    '<meta name="viewport" content="width=device-width,initial-scale=1">' +
    '<link rel="icon" href="/favicon.svg" type="image/svg+xml"><title>' + title + ' · MACKSIE</title>' +
    '<style>:root{color-scheme:dark}*{box-sizing:border-box;margin:0}body{min-height:100vh;display:flex;align-items:center;justify-content:center;' +
    'background:#FAFAF7;' +
    'color:#1D2521;font-family:"Inter",system-ui,-apple-system,"Segoe UI",Roboto,sans-serif;text-align:center;padding:32px 20px;-webkit-font-smoothing:antialiased}' +
    '.sign{font-size:clamp(3.4rem,10vw,5.6rem);color:#5E2B97;line-height:1.1}' +
    '.name{font-size:1.3rem;letter-spacing:.06em;margin-top:18px}' +
    '.sub{color:#5C6862;line-height:1.6;max-width:52ch;margin:14px auto 0}' +
    '.key{font-size:1.6rem;color:#5E2B97;margin-top:26px}' +
    'code{display:inline-block;margin-top:10px;background:#FFFFFF;border:1px solid #D8DED9;border-radius:10px;padding:10px 14px;word-break:break-all;max-width:56ch}' +
    'nav{margin-top:34px}a.door{color:#5E2B97;text-decoration:none;font-size:2rem}a.door:hover{color:#5E2B97}</style></head><body><main>' +
    '<p class="sign" aria-label="' + title + '">' + sign + '</p>' + bodyHtml + '</main></body></html>');
}
// Approver keys are credentials: only their SHA-256 hashes live here, in
// the service environment. With neither set, the keepers' queue does not
// exist (every keeper route answers 404/401 as if it were never built).
const KEEPER_HASHES = {
  knight: (process.env.MACKSIE_KEEPER_KNIGHT_SHA256 || '').toLowerCase(),
  dame: (process.env.MACKSIE_KEEPER_DAME_SHA256 || '').toLowerCase(),
};
/* MEET — the dating room (meet.js, the troll road's ♡). Created before
   the troll handlers so the Table's court can carry its seal across. */
const meet = require('./meet.js');
const meetHandlers = meet.createHandlers({
  dataDir: DATA_DIR, json, readBody, hash,
  // The member pass (MEET-COURTING-PROPOSAL §2): the same bridge word,
  // from the same source, that seals the mkc1 claims below — the
  // entrance verifies mkp1 passes under it. Never printed anywhere.
  bridgeSecret: process.env.MACKSIE_BRIDGE_SECRET || '',
});
const trollHandlers = trolls.createHandlers({
  dataDir: DATA_DIR, validEmail, hash, newToken, deliver, publicBase: PUBLIC_BASE,
  readBody, rateLimited, json, trollPage, setTrollCookie, setKeeperCookie, keeperHashes: KEEPER_HASHES,
  courtDecide: (report) => meetHandlers.courtDecide(report),
  // The Granted Bridge: the word that seals claims for the Core.
  // Set in the service environment beside the keeper hashes; with
  // it unset, grants mint no claim and the founder's hand is the
  // whole bridge, as it was.
  bridgeSecret: process.env.MACKSIE_BRIDGE_SECRET || '',
});
/* TALLY (tally.js, app #34): the polling app's website face. Who is
   asking comes from the keys the request carries (trolls.identify) and
   never from a body; the Daily Question is for keepers only. */
const tallyHandlers = tally.createHandlers({
  dataDir: DATA_DIR, json, readBody,
  identify: (req) => trollHandlers.identify(req),
  placedPostExists: (surface, id) => trollHandlers.placedPostExists(surface, id),
  // A claim's poll stays shut until the claim has evidence (Proof).
  proofGate: (claimId) => proofHandlers.proofGate(claimId),
});
/* PROOF (proof.js, app #35): the fact-checking app's website face. The
   vote is a Tally poll (tally.js writes every vote); only a keeper stamps. */
const proofHandlers = proof.createHandlers({
  dataDir: DATA_DIR, json, readBody,
  identify: (req) => trollHandlers.identify(req),
  placedPostExists: (surface, id) => trollHandlers.placedPostExists(surface, id),
  placedPostText: (surface, id) => trollHandlers.placedPostText(surface, id),
});
/* Ivy's Channels (iptv.js — a bring-your-own player: the visitor's own
   Xtream codes or M3U playlist, held in their browser, never kept here) and
   the Podcast Room's feed road (rss.js — a gated proxy, SSRF-disciplined). */
const iptvHandlers = iptv.createHandlers({ json, readBody });
const rssHandlers = rss.createHandlers({ json });
/* The Knight's Library (library.js — the founding shelf of free
   redistributable works, every row license-verified at its source). */
const libraryHandlers = library.createHandlers({ json });
/* The Bank (bank.js — TREASURY-WALLET.md): a watch-only eye on the
   public treasury. The config slot holds a public string, the address,
   and nothing else — no keys exist on this server to steal. With the
   slot empty the Bank is an unlit stone: no polling, no figures. */
const bankEngine = bank.createBank({
  address: siteConfig.BITCOIN_ADDRESS,
  primaryBase: process.env.MACKSIE_BANK_PRIMARY || undefined,
  fallbackBase: process.env.MACKSIE_BANK_FALLBACK || undefined,
});
bankEngine.start();
const bankHandlers = bank.createHandlers({ json, bank: bankEngine });
/* The Porch Lives (lives.js — completion item (h), M2 wave 2): the
   home Core announces PUBLIC lives under the bridge word; the porch
   shows only what the relay agrees is on air, and guests watch
   listen-only. The LiveKit words arrive by the service environment
   (a drop-in), beside the bridge word; neither is ever printed. */
const livesHandlers = lives.createHandlers({
  dataDir: DATA_DIR, json, readBody,
  bridgeSecret: process.env.MACKSIE_BRIDGE_SECRET || '',
  apiKey: process.env.LIVEKIT_API_KEY || '',
  apiSecret: process.env.LIVEKIT_API_SECRET || '',
  relayBase: process.env.LIVEKIT_API_BASE || undefined,
  relayWs: process.env.LIVEKIT_WS_URL || undefined,
});
/* The Porch Museum (museum.js — Teddy Quest slice 4): the home Core
   pushes the whole public catalog as one snapshot under the same
   bridge word; the museum shows only what the Core cleared, and a
   snapshot that drops a thing drops it here too. */
/* The Commons Directory (directory.js — BUSINESS-DIRECTORY.md): the
   public web face of the Florida business directory. Its web pack is
   generated from the home Core's real pack and shelved beside this
   server; with no pack shelved the roads answer 503 in plain words. */
const directoryHandlers = directory.createHandlers({ json });
const museumHandlers = museum.createHandlers({
  dataDir: DATA_DIR, json, readBody: readBodyLarge,
  bridgeSecret: process.env.MACKSIE_BRIDGE_SECRET || '',
});
async function coreBody(req) {
  try { return JSON.parse(await readBody(req) || '{}'); } catch { return null; }
}
function needAuth(db, req, res) {
  const a = core.authFromReq(db, req);
  if (!a) json(res, 401, { ok: false, error: 'Sign in with your Manor key (Bearer session).' });
  return a;
}
// Returns true when the path belongs to Core. Loads, runs, persists BEFORE
// any mail is attempted, then delivers resulting mail independently.
async function handleCore(req, res, ip, url) {
  const p = url.pathname;
  if (!p.startsWith('/api/v1/')) return false;
  const seg = p.slice('/api/v1/'.length).split('/');
  const root = seg[0];
  const CORE_ROOTS = ['seals', 'accounts', 'me', 'onboarding', 'questions', 'threads', 'words', 'flags', 'pulse', 'notifications', 'blocks', 'search', 'keeps', 'dispatch', 'architects', 'tasks', 'blackhole', 'butterfly', 'accords', 'world', 'events', 'genesis', 'proposals', 'kin', 'bridges', 'fellowships'];
  if (!CORE_ROOTS.includes(root)) return false;
  const method = req.method;
  const mutating = method === 'POST' || method === 'PUT' || method === 'DELETE';
  if (mutating && root === 'accounts' && seg[1] !== 'confirm' && rateLimited(ip, 'accounts')) {
    json(res, 429, { ok: false, error: 'Too many attempts. Please try again in a little while.' });
    return true;
  }
  // The authenticated MTA is a trusted client with its own credential; per-IP
  // throttling stays on the open simulator path and private messages.
  const inboundViaMta = root === 'dispatch' && seg[1] === 'inbound' && MTA_KEY;
  if (mutating && root === 'dispatch' && !inboundViaMta && rateLimited(ip, 'dispatch')) {
    json(res, 429, { ok: false, error: 'Too many attempts. Please try again in a little while.' });
    return true;
  }
  const db = core.loadCore(CORE_DATA_DIR);
  const ctx = coreCtx();
  let data = null;
  if (mutating || method === 'PATCH') {
    data = await coreBody(req);
    if (data === null) { json(res, 400, { ok: false, error: 'That request could not be read.' }); return true; }
  }
  const finish = async (r) => {
    if (mutating && r && r.code < 500) core.saveCore(CORE_DATA_DIR, db); // persisted BEFORE mail
    if (r && r.mails && r.mails.length) {
      for (const m of r.mails) { try { await deliver(m); } catch {} }
    }
    json(res, (r && r.code) || 500, (r && r.body) || { ok: false, error: 'Something went wrong on our side. Please try again.' });
    return true;
  };
  // Seals (provisional list is data: readable by all, editable with audit)
  if (root === 'seals' && method === 'GET' && seg.length === 1) return finish(core.getSeals(db));
  if (root === 'seals' && method === 'PUT' && seg.length === 1) {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.updateSeals(db, a, data.seals));
  }
  // Accounts
  if (root === 'accounts' && method === 'POST' && seg.length === 1) return finish(core.createAccount(db, data, ip, ctx));
  if (root === 'accounts' && seg[1] === 'confirm' && method === 'POST') {
    const r = core.confirmAccount(db, data.token);
    if (r.code === 200) setSessionCookie(res, r.body.session);
    return finish(r);
  }
  if (root === 'accounts' && seg[1] === 'confirm' && method === 'GET') {
    const r = core.confirmAccount(db, url.searchParams.get('token') || '');
    if (r.code !== 200) { page(res, 'Link not recognised', r.body.error); return true; }
    core.saveCore(CORE_DATA_DIR, db); setSessionCookie(res, r.body.session);
    page(res, 'Manor key confirmed', `Welcome, ${r.body.account.name}. Your Manor key (session) is:<br><code style="word-break:break-all">${r.body.session}</code><br><br>Keep it safe, it signs you in on this device. You can step into <a href="/realm.html">The Manor</a> on this website, or enter Macksie through the app. <a href="/">Back to the entrance →</a>`);
    return true;
  }
  // Me + routing consent + reply-notice preference
  if (root === 'me' && method === 'GET' && seg.length === 1) {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish({ code: 200, body: { ok: true, account: { id: a.id, name: a.name, email: a.email, identity: a.identity, realm: a.ageBand === 'soft' ? 'Soft' : 'Light', routingConsent: a.routingConsent, notifyReplies: a.notifyReplies !== false, architect: a.architect }, onboarding: core.onboardingStatus(db, a).body } });
  }
  if (root === 'me' && method === 'PUT' && seg.length === 1) {
    const a = needAuth(db, req, res); if (!a) return true;
    if (data.notifyReplies !== undefined) a.notifyReplies = data.notifyReplies === true;
    a.updatedAt = new Date().toISOString();
    return finish({ code: 200, body: { ok: true, notifyReplies: a.notifyReplies !== false } });
  }
  if (root === 'me' && seg[1] === 'sessions' && method === 'GET') {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish({ code: 200, body: { ok: true, sessions: core.listSessions(a, core.currentTokenOf(db, req)) } });
  }
  if (root === 'me' && seg[1] === 'sessions' && seg[2] === 'rotate' && method === 'POST') {
    const a = needAuth(db, req, res); if (!a) return true;
    const r = core.rotateSession(db, a, core.currentTokenOf(db, req));
    if (r.code === 200) setSessionCookie(res, r.body.session);
    return finish(r);
  }
  if (root === 'me' && seg[1] === 'sessions' && method === 'DELETE') {
    const a = needAuth(db, req, res); if (!a) return true;
    const cur = core.currentTokenOf(db, req);
    if (data.all === true) {
      a.sessionHashes = [];
      return finish({ code: 200, body: { ok: true, signedOut: true } });
    }
    // Default: revoke every key except the one making this call.
    const digest = crypto.createHash('sha256').update('session:' + cur).digest('hex');
    a.sessionHashes = (a.sessionHashes || []).filter((s) => (typeof s === 'string' ? s === digest : s.digest === digest));
    return finish({ code: 200, body: { ok: true, sessions: core.listSessions(a, cur) } });
  }
  if (root === 'me' && seg[1] === 'routing' && method === 'PUT') {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.setRouting(db, a, data.allow));
  }
  // Onboarding: the Universal Three + status (Black Hole entrance)
  if (root === 'onboarding' && seg[1] === 'words' && method === 'PUT') {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.setWords(db, a, data));
  }
  if (root === 'onboarding' && seg[1] === 'words' && method === 'GET') {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.myWords(db, a));
  }
  if (root === 'onboarding' && seg[1] === 'status' && method === 'GET') {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.onboardingStatus(db, a));
  }
  // Questions + threads
  if (root === 'questions' && method === 'POST' && seg.length === 1) {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.askQuestion(db, CORE_DATA_DIR, a, data));
  }
  if (root === 'questions' && seg[1] === 'mine' && method === 'GET') {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.myThreads(db, a));
  }
  if (root === 'threads' && method === 'GET' && seg.length === 2) {
    const viewer = core.authFromReq(db, req);
    return finish(core.getThread(db, seg[1], viewer));
  }
  if (root === 'threads' && seg[2] === 'replies' && method === 'POST') {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.replyToThread(db, a, seg[1], data, 'web', ctx));
  }
  if (root === 'threads' && seg[2] === 'darkside' && method === 'PUT') {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.setDarkside(db, a, seg[1], data.darkside));
  }
  // Words + hubs
  if (root === 'words' && method === 'GET' && seg.length === 1) {
    return finish(core.findWords(db, url.searchParams.get('q') || '', core.authFromReq(db, req)));
  }
  if (root === 'words' && method === 'GET' && seg.length === 2) {
    return finish(core.getHub(db, decodeURIComponent(seg[1]), core.authFromReq(db, req)));
  }
  // Pulse
  if (root === 'flags' && method === 'POST' && seg.length === 1) {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.reportFlag(db, a, data, ctx));
  }
  if (root === 'pulse' && seg[1] === 'flags' && method === 'GET') {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.listFlags(db));
  }
  if (root === 'notifications' && method === 'GET') {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.listNotifications(db, a));
  }
  if (root === 'blocks' && method === 'GET' && seg.length === 1) {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish({ code: 200, body: { ok: true, blocks: db.blocks.filter((b) => b.blockerId === a.id) } });
  }
  if (root === 'blocks' && method === 'POST' && seg.length === 1) {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.blockUser(db, a, String(data.userId || data.user || '')));
  }
  if (root === 'blocks' && method === 'DELETE' && seg.length === 2) {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.unblockUser(db, a, seg[1]));
  }
  // Looking Glass
  if (root === 'search' && method === 'GET') {
    return finish(core.search(db, core.authFromReq(db, req), url.searchParams.get('q') || '', url.searchParams.get('type') || ''));
  }
  // Keeps
  if (root === 'keeps' && method === 'GET' && seg.length === 1) {
    return finish(core.listKeeps(db, core.authFromReq(db, req)));
  }
  if (root === 'keeps' && method === 'POST' && seg.length === 1) {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.createKeep(db, a, data));
  }
  if (root === 'keeps' && seg[2] === 'threads' && method === 'POST') {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.keepAddThread(db, a, seg[1], String(data.threadId || '')));
  }
  // Dispatch
  if (root === 'dispatch' && seg[1] === 'messages' && method === 'POST') {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.sendMessage(db, a, data));
  }
  if (root === 'dispatch' && seg[1] === 'conversations' && method === 'GET') {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.listConversations(db, a));
  }
  if (root === 'dispatch' && seg[1] === 'conversation' && method === 'GET') {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.readConversation(db, a, url.searchParams.get('with') || ''));
  }
  if (root === 'dispatch' && seg[1] === 'inbound' && method === 'POST') {
    // Real path: the MTA authenticates with its own key after verifying
    // SPF/DKIM. Dev path: no MTA key configured, simulator stays open but
    // every reply is labelled simulated so it is never mistaken for mail.
    if (MTA_KEY) {
      const got = (req.headers.authorization || '').startsWith('Bearer ') ? req.headers.authorization.slice(7).trim() : '';
      if (got !== MTA_KEY) { json(res, 403, { ok: false, error: 'Inbound mail needs the MTA credential.' }); return true; }
      return finish(core.inboundEmail(db, CORE_DATA_DIR, data, ctx));
    }
    const r = core.inboundEmail(db, CORE_DATA_DIR, data, ctx);
    if (r.body && typeof r.body === 'object') r.body.simulated = true;
    return finish(r);
  }
  // Architects + Foundry
  if (root === 'architects' && seg[1] === 'profile' && method === 'PUT') {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.setArchitectProfile(db, a, data));
  }
  if (root === 'tasks' && method === 'GET' && seg.length === 1) return finish(core.listTasks(db));
  if (root === 'tasks' && seg[1] === 'suggested' && method === 'GET') {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.suggestedTasks(db, a));
  }
  if (root === 'tasks' && method === 'POST' && seg.length === 1) {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.createTask(db, a, data));
  }
  if (root === 'tasks' && seg.length === 3 && method === 'POST') {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.taskAction(db, a, seg[1], seg[2]));
  }
  // Black Hole
  if (root === 'blackhole' && seg[1] === 'gaps' && method === 'GET') {
    return finish(core.gaps(db, core.authFromReq(db, req)));
  }
  if (root === 'blackhole' && seg[1] === 'route' && method === 'GET') {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.route(db, a, url.searchParams.get('thread') || ''));
  }
  // Metamorphosis: butterfly config, dark-side rule, accords, world, events
  if (root === 'butterfly' && seg[1] === 'rule' && method === 'GET') return finish(core.getDarksideRule(db));
  if (root === 'butterfly' && seg[1] === 'rule' && method === 'PUT') {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.setDarksideRule(db, a, data));
  }
  if (root === 'me' && seg[1] === 'butterfly' && method === 'GET') {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.getButterfly(db, a));
  }
  if (root === 'me' && seg[1] === 'butterfly' && method === 'PUT') {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.setButterfly(db, a, data));
  }
  if (root === 'accords' && method === 'GET' && seg.length === 1) {
    return finish(core.listAccords(db, core.authFromReq(db, req)));
  }
  if (root === 'accords' && method === 'POST' && seg.length === 1) {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.createAccord(db, CORE_DATA_DIR, a, data));
  }
  if (root === 'accords' && seg[2] === 'sources' && method === 'POST') {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.accordAddSource(db, a, seg[1], data));
  }
  if (root === 'accords' && seg[2] === 'perspectives' && method === 'POST') {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.accordAddPerspective(db, a, seg[1], data));
  }
  if (root === 'accords' && seg[2] === 'poll' && (method === 'POST' || method === 'PUT')) {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.accordSetPoll(db, a, seg[1], data));
  }
  if (root === 'accords' && seg[2] === 'votes' && method === 'POST') {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.accordVote(db, a, seg[1], data));
  }
  if (root === 'world' && method === 'GET' && seg.length === 1) {
    return finish(core.worldState(db, core.authFromReq(db, req)));
  }
  if (root === 'world' && seg[1] === 'dismiss' && method === 'POST') {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.dismissGuidance(db, a, data.threadId));
  }
  if (root === 'events' && method === 'GET' && seg.length === 1) {
    return finish({ code: 200, body: { ok: true, events: core.publicEvents(db, core.authFromReq(db, req), 30) } });
  }
  if (root === 'notifications' && seg[1] === 'read' && method === 'POST') {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.markNotificationsRead(db, a, data.ids));
  }
  // Genesis: the fixed foundation. GET only — immutability by construction.
  // Mutable debate lives under /api/v1/accords (preserved alias) and proposals.
  if (root === 'genesis' && method === 'GET' && seg.length === 1) return finish(core.getGenesis());
  if (root === 'proposals' && method === 'GET' && seg.length === 1) {
    return finish(core.listProposals(db, core.authFromReq(db, req)));
  }
  if (root === 'proposals' && method === 'POST' && seg.length === 1) {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.createProposal(db, a, data));
  }
  // Kin: self-growing communities. Three people form Kin; Kin form Bridges
  // by mutual agreement; three bridged groups may form a Fellowship.
  if (root === 'kin' && method === 'GET' && seg.length === 1) {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.listKin(db));
  }
  if (root === 'kin' && method === 'POST' && seg.length === 1) {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.createKin(db, a, data));
  }
  if (root === 'kin' && seg[2] === 'join' && method === 'POST') {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.joinKin(db, a, seg[1]));
  }
  if (root === 'kin' && seg[2] === 'leave' && method === 'POST') {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.leaveKin(db, a, seg[1]));
  }
  if (root === 'kin' && seg[2] === 'norms' && method === 'PUT') {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.setKinNorms(db, a, seg[1], data));
  }
  if (root === 'bridges' && method === 'GET' && seg.length === 1) {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.listBridges(db));
  }
  if (root === 'bridges' && method === 'POST' && seg.length === 1) {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.proposeBridge(db, a, data));
  }
  if (root === 'bridges' && seg[2] === 'accept' && method === 'POST') {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.acceptBridge(db, a, seg[1]));
  }
  if (root === 'fellowships' && method === 'GET' && seg.length === 1) {
    const a = needAuth(db, req, res); if (!a) return true;
    return finish(core.listFellowships(db));
  }
  if (method === 'GET') { json(res, 404, { ok: false, error: 'Not found.' }); return true; }
  json(res, 405, { ok: false, error: 'Method not allowed.' });
  return true;
}

/* ---------- Forge Looking Glass: read-only Git history (own namespace) ---------- */
async function handleForge(req, res, url) {
  const seg = url.pathname.slice('/api/forge/v1/'.length).split('/');
  const method = req.method;
  const done = (r) => { json(res, r.code, r.body); return true; };
  if (method !== 'GET') { json(res, 405, { ok: false, error: 'The Forge is read-only.' }); return true; }
  if (seg[0] === 'worlds' && seg.length === 1) {
    const worlds = forge.resolveWorlds().map((w) => {
      const head = forge.worldHead(w);
      return { slug: w.slug, path: w.path, head, empty: head === null };
    });
    return done({ code: 200, body: { ok: true, worlds } });
  }
  const world = forge.findWorld(seg[1]);
  if (!world) { json(res, 404, { ok: false, error: 'No such world. Only authorized repositories appear.' }); return true; }
  if (seg[0] === 'worlds' && seg[2] === 'timelines' && seg.length === 3) {
    try { return done({ code: 200, body: { ok: true, ...forge.listTimelines(world) } }); }
    catch (e) { return done({ code: 500, body: { ok: false, error: 'That timeline chart could not be read.' } }); }
  }
  if (seg[0] === 'worlds' && seg[2] === 'moments' && seg.length === 3) {
    try { return done(forge.listMoments(world, url.searchParams.get('timeline') || '', url.searchParams.get('limit'), url.searchParams.get('offset'))); }
    catch (e) { return done({ code: 500, body: { ok: false, error: 'Those moments could not be read.' } }); }
  }
  if (seg[0] === 'worlds' && seg[2] === 'moments' && seg.length === 4) {
    try { return done(forge.getMoment(world, decodeURIComponent(seg[3]))); }
    catch (e) { return done({ code: 500, body: { ok: false, error: 'That moment could not be read.' } }); }
  }
  if (seg[0] === 'worlds' && seg[2] === 'diff' && seg.length === 4) {
    try { return done(forge.getDiff(world, decodeURIComponent(seg[3]))); }
    catch (e) { return done({ code: 500, body: { ok: false, error: 'That diff could not be read.' } }); }
  }
  if (seg[0] === 'worlds' && seg[2] === 'milestones' && seg.length === 3) {
    try { return done(forge.listMilestones(world)); }
    catch (e) { return done({ code: 500, body: { ok: false, error: 'Those milestones could not be read.' } }); }
  }
  if (seg[0] === 'worlds' && seg[2] === 'eon' && seg.length === 3) {
    try { return done(forge.eonChronology(world, url.searchParams.get('limit'))); }
    catch (e) { return done({ code: 500, body: { ok: false, error: 'That chronology could not be read.' } }); }
  }
  if (seg[0] === 'worlds' && seg[2] === 'deployments' && seg.length === 3) {
    return done(forge.listDeployments());
  }
  if (seg[0] === 'worlds' && seg[2] === 'codex' && seg.length === 4) {
    return done(forge.codexLookup(core, () => core.loadCore(CORE_DATA_DIR), decodeURIComponent(seg[3])));
  }
  if (seg[0] === 'worlds' && seg[2] === 'tree' && seg.length === 4) {
    try { return done(forge.listTree(world, decodeURIComponent(seg[3]), url.searchParams.get('path') || '')); }
    catch (e) { return done({ code: 500, body: { ok: false, error: 'That tree could not be read.' } }); }
  }
  if (seg[0] === 'worlds' && seg[2] === 'file' && seg.length === 4) {
    try { return done(forge.readFileAt(world, decodeURIComponent(seg[3]), url.searchParams.get('path') || '')); }
    catch (e) { return done({ code: 500, body: { ok: false, error: 'That file could not be read.' } }); }
  }
  if (seg[0] === 'worlds' && seg[2] === 'compare' && seg.length === 3) {
    try { return done(forge.compareFile(world, url.searchParams.get('a') || '', url.searchParams.get('b') || '', url.searchParams.get('path') || '')); }
    catch (e) { return done({ code: 500, body: { ok: false, error: 'That comparison could not be read.' } }); }
  }
  json(res, 404, { ok: false, error: 'No such forge path.' });
  return true;
}

/* ---------- proxy to the existing Macksie server (world behind the door) ---------- */
function proxyToApp(req, res, targetPath) {
  const u = new URL(APP_ORIGIN);
  const opts = { hostname: u.hostname, port: u.port, path: targetPath, method: req.method, headers: { ...req.headers, host: req.headers.host || u.host, 'x-forwarded-for': (req.headers['x-forwarded-for'] ? req.headers['x-forwarded-for'] + ', ' : '') + (req.socket.remoteAddress || ''), 'x-forwarded-proto': 'https' } };
  const up = http.request(opts, (ur) => { res.writeHead(ur.statusCode || 502, ur.headers); ur.pipe(res); });
  up.on('error', () => { if (!res.headersSent) json(res, 502, { ok: false, error: 'The world is momentarily unreachable. Please try again.' }); else res.end(); });
  req.pipe(up);
}

/* ---------- server ---------- */
const server = http.createServer(async (req, res) => {
  const url = new URL(req.url, `http://${req.headers.host || 'localhost'}`);
  const ip = (req.headers['x-forwarded-for'] || req.socket.remoteAddress || 'unknown').toString().split(',')[0].trim();
  res.setHeader('X-Content-Type-Options', 'nosniff');
  res.setHeader('Referrer-Policy', 'strict-origin-when-cross-origin');
  res.setHeader('X-Frame-Options', 'SAMEORIGIN');
  try {
    if (url.pathname === '/api/health' || url.pathname === '/api/v1/health') return json(res, 200, { ok: true, version: VERSION, project: 'maxwell.macksie', subscribers: loadDB().subscribers.filter((s) => s.status === 'confirmed').length });
    if (url.pathname === '/api/v1/docs') return json(res, 200, { project: 'maxwell.macksie', version: VERSION, release: 'IT HAS BEGUN', endpoints: [{ method: 'POST', path: '/api/v1/signup', body: { email: 'string (required)', consent: 'boolean, explicit mailing-list opt-in', fellowshipInterest: 'boolean, separate from consent', identity: 'knight|dame|troll (optional)', name: 'string (optional)', message: 'string (optional, Fellowship)', place: 'string (optional, Fellowship, a place the petitioner hopes wakes)' } }, { method: 'GET', path: '/api/v1/health' }, { method: 'GET', path: '/confirm?token=…' }, { method: 'GET', path: '/unsubscribe?token=…' }], core: ['GET /api/v1/seals', 'PUT /api/v1/seals', 'POST /api/v1/accounts', 'POST /api/v1/accounts/confirm', 'GET /api/v1/me', 'PUT /api/v1/me/routing', 'PUT /api/v1/onboarding/words', 'GET /api/v1/onboarding/words', 'GET /api/v1/onboarding/status', 'POST /api/v1/questions', 'GET /api/v1/questions/mine', 'GET /api/v1/threads/:id', 'POST /api/v1/threads/:id/replies', 'PUT /api/v1/threads/:id/darkside', 'GET /api/v1/words?q=', 'GET /api/v1/words/:hub', 'POST /api/v1/flags', 'GET /api/v1/pulse/flags', 'GET /api/v1/notifications', 'GET|POST /api/v1/blocks', 'GET /api/v1/search', 'GET|POST /api/v1/keeps', 'POST /api/v1/keeps/:id/threads', 'POST /api/v1/dispatch/messages', 'GET /api/v1/dispatch/conversations', 'POST /api/v1/dispatch/inbound', 'PUT /api/v1/architects/profile', 'GET|POST /api/v1/tasks', 'GET /api/v1/tasks/suggested', 'POST /api/v1/tasks/:id/accept|decline|complete', 'GET /api/v1/blackhole/gaps', 'GET /api/v1/blackhole/route', 'PUT /api/v1/me', 'GET|DELETE /api/v1/me/sessions', 'POST /api/v1/me/sessions/rotate', 'GET|PUT /api/v1/me/butterfly', 'GET|PUT /api/v1/butterfly/rule', 'GET|POST /api/v1/accords', 'POST /api/v1/accords/:id/sources|perspectives|poll|votes', 'GET /api/v1/world', 'POST /api/v1/world/dismiss', 'GET /api/v1/events', 'POST /api/v1/notifications/read', 'GET /api/v1/genesis', 'GET|POST /api/v1/proposals', 'GET|POST /api/v1/kin', 'POST /api/v1/kin/:id/join|leave', 'PUT /api/v1/kin/:id/norms', 'GET|POST /api/v1/bridges', 'POST /api/v1/bridges/:id/accept', 'GET /api/v1/fellowships'], forge: ['GET /api/forge/v1/worlds', 'GET /api/forge/v1/worlds/:slug/timelines|moments|milestones|eon|deployments', 'GET /api/forge/v1/worlds/:slug/moments/:sha', 'GET /api/forge/v1/worlds/:slug/diff/:sha', 'GET /api/forge/v1/worlds/:slug/tree/:sha', 'GET /api/forge/v1/worlds/:slug/file/:sha', 'GET /api/forge/v1/worlds/:slug/compare', 'GET /api/forge/v1/worlds/:slug/codex/:fingerprint'], futureGlances: ['Foundry', 'Commons', 'Fellowship'], home: 'Entrance, /', fullSpec: 'API.md + docs/' });
    if (url.pathname.startsWith('/api/forge/v1/')) {
      const handled = await handleForge(req, res, url);
      if (handled) return;
    }
    if (url.pathname.startsWith('/api/v1/')) {
      const handled = await handleCore(req, res, ip, url);
      if (handled) return;
      // fall through to the legacy v1 endpoints below
    }
    if (url.pathname === '/api/v1/signup' && req.method === 'POST') return await handleSignupV1(req, res, ip);
    if (url.pathname === '/api/v1/signup') return json(res, 405, { ok: false, error: 'Method not allowed.' });
    if (url.pathname === '/api/v1/scroll/hands' && req.method === 'GET') return handleScrollHands(res);
    if (url.pathname === '/api/v1/scroll/hands') return json(res, 405, { ok: false, error: 'Method not allowed.' });
    // The Troll Gate: troll accounts, the board, the Plaza/Commons
    // pipeline, applications, and the founders' queue (trolls.js).
    if (url.pathname === '/trolls/confirm') return trollHandlers.confirm(res, url);
    if (url.pathname === '/the-keepers' && req.method === 'GET') {
      fs.readFile(path.join(PUBLIC_DIR, 'keepers.html'), (err, buf) => {
        if (err) return notFound(res, url);
        res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-cache' });
        res.end(buf);
      });
      return;
    }
    if (url.pathname === '/trolls/reset' && req.method === 'GET') return trollHandlers.resetPage(res, url);
    if (url.pathname === '/api/v1/trolls/signup' && req.method === 'POST') return await trollHandlers.signup(req, res, ip);
    // Real accounts (the settlement): login, password, recovery.
    if (url.pathname === '/api/v1/trolls/login' && req.method === 'POST') return await trollHandlers.login(req, res, ip);
    if (url.pathname === '/api/v1/trolls/set-password' && req.method === 'POST') return await trollHandlers.setPassword(req, res);
    if (url.pathname === '/api/v1/trolls/recover' && req.method === 'POST') return await trollHandlers.recover(req, res, ip);
    if (url.pathname === '/api/v1/trolls/reset' && req.method === 'POST') return await trollHandlers.reset(req, res);
    // Troll mail: letters inside the kingdom.
    if (url.pathname === '/api/v1/trolls/mail' && req.method === 'GET') return trollHandlers.mailInbox(req, res);
    if (url.pathname === '/api/v1/trolls/mail/read' && req.method === 'GET') return trollHandlers.mailRead(req, res, url);
    if (url.pathname === '/api/v1/trolls/mail/send' && req.method === 'POST') return await trollHandlers.mailSend(req, res);
    if (url.pathname === '/api/v1/trolls/board' && req.method === 'GET') return trollHandlers.board(res);
    if (url.pathname === '/api/v1/trolls/plaza' && req.method === 'GET') return trollHandlers.placed(res, 'plaza');
    if (url.pathname === '/api/v1/trolls/commons' && req.method === 'GET') return trollHandlers.placed(res, 'commons');
    if (url.pathname === '/api/v1/trolls/me' && req.method === 'GET') return trollHandlers.me(req, res);
    if (url.pathname === '/api/v1/trolls/media' && req.method === 'POST') return await trollHandlers.mediaUpload(req, res);
    if (url.pathname === '/api/v1/trolls/media' && req.method === 'GET') return trollHandlers.mediaServe(req, res, url);
    if (url.pathname === '/api/v1/trolls/posts' && req.method === 'POST') return await trollHandlers.createPost(req, res);
    if (url.pathname === '/api/v1/trolls/posts/mine' && req.method === 'GET') return trollHandlers.myPosts(req, res);
    // The mayfly road (trolls.js): a stranger posts first under a
    // device-held mask — post, offering, and the mask's own wall.
    if (url.pathname === '/api/v1/trolls/mayfly/post' && req.method === 'POST') return await trollHandlers.mayflyPost(req, res, ip);
    if (url.pathname === '/api/v1/trolls/mayfly/media' && req.method === 'POST') return await trollHandlers.mayflyMedia(req, res, url);
    if (url.pathname === '/api/v1/trolls/mayfly/mine' && req.method === 'GET') return trollHandlers.mayflyMine(req, res);
    if (url.pathname === '/api/v1/trolls/apply' && req.method === 'POST') return await trollHandlers.apply(req, res);
    if (url.pathname === '/api/v1/trolls/tips' && req.method === 'POST') return await trollHandlers.setTips(req, res);
    if (url.pathname === '/api/v1/trolls/iptv' && req.method === 'POST') return await trollHandlers.setIptv(req, res);
    // Troll shops + troll Pulse (PULSE.md §6): the keyed whole-set and
    // announce roads, the public shelf and river, and the Table's two
    // new decide roads (keeper wiring below).
    if (url.pathname === '/api/v1/trolls/shop' && req.method === 'POST') return await trollHandlers.setShop(req, res);
    if (url.pathname === '/api/v1/trolls/shops' && req.method === 'GET') return trollHandlers.shopsList(res);
    if (url.pathname === '/api/v1/trolls/shop' && req.method === 'GET') return trollHandlers.shopOne(res, url);
    if (url.pathname === '/api/v1/trolls/announce' && req.method === 'POST') return await trollHandlers.announce(req, res);
    if (url.pathname === '/api/v1/trolls/pulse/mine' && req.method === 'GET') return trollHandlers.pulseMine(req, res);
    if (url.pathname === '/api/v1/trolls/pulse' && req.method === 'GET') return trollHandlers.pulseList(res);
    // The Herald soapbox (founder directive 2026-11-29 ~20:37): one
    // write road for keepers, troll accounts, and masks; the public
    // column; the author's own shelf; and the Table's ruling road
    // (keeper wiring below, beside the other decide roads).
    if (url.pathname === '/api/v1/trolls/herald' && req.method === 'POST') return await trollHandlers.createColumn(req, res, ip);
    if (url.pathname === '/api/v1/trolls/herald' && req.method === 'GET') return trollHandlers.heraldList(res);
    if (url.pathname === '/api/v1/trolls/herald/mine' && req.method === 'GET') return trollHandlers.heraldMine(req, res);
    // Ivy + Harp: the founders' placements, sorted by kind (trolls.js showcase).
    if (url.pathname === '/api/v1/trolls/ivy' && req.method === 'GET') return trollHandlers.showcase(res, 'video');
    if (url.pathname === '/api/v1/trolls/harp' && req.method === 'GET') return trollHandlers.showcase(res, 'audio');
    // The Channels: a bring-your-own player — the visitor's own Xtream
    // codes or M3U playlist (iptv.js); nothing of anyone's is kept here.
    if (url.pathname === '/api/v1/iptv/xtream' && req.method === 'POST') return await iptvHandlers.xtream(req, res);
    if (url.pathname === '/api/v1/iptv/m3u' && req.method === 'POST') return await iptvHandlers.m3u(req, res);
    if (url.pathname === '/api/v1/iptv/play' && req.method === 'POST') return await iptvHandlers.play(req, res);
    if (url.pathname === '/api/v1/iptv/hls' && req.method === 'GET') return await iptvHandlers.hls(req, res, url);
    if (url.pathname === '/api/v1/bank' && req.method === 'GET') return bankHandlers.view(req, res);
    if (url.pathname.startsWith('/api/v1/tally/') && await tallyHandlers.route(req, res, url)) return;
    if (url.pathname.startsWith('/api/v1/proof/') && await proofHandlers.route(req, res, url)) return;
    // The Porch Lives (lives.js): the Core's announce road (bridge
    // word only), the porch list as data, and the two porch pages.
    if (url.pathname === '/internal/lives/announce' && req.method === 'POST') return await livesHandlers.announce(req, res);
    if (url.pathname === '/internal/lives/announce') return json(res, 405, { ok: false, error: 'Method not allowed.' });
    if (url.pathname === '/api/v1/lives' && req.method === 'GET') return await livesHandlers.listJson(req, res);
    if (url.pathname === '/live' && req.method === 'GET') return await livesHandlers.listPage(req, res);
    const liveWatch = /^\/live\/([^/]+)$/.exec(url.pathname);
    if (liveWatch && req.method === 'GET') return await livesHandlers.watchPage(req, res, decodeURIComponent(liveWatch[1]));
    // The Porch Museum (museum.js): the Core's publish road (bridge
    // word only, POST only), the catalog as data, and one cleared
    // photograph by its key.
    if (url.pathname === '/internal/museum/publish' && req.method === 'POST') return await museumHandlers.publish(req, res);
    if (url.pathname === '/internal/museum/publish') return json(res, 405, { ok: false, error: 'Method not allowed.' });
    if (url.pathname === '/api/v1/museum' && req.method === 'GET') return museumHandlers.catalog(req, res);
    const museumPhoto = /^\/museum\/photo\/([^/]+)$/.exec(url.pathname);
    if (museumPhoto && req.method === 'GET') return museumHandlers.photo(req, res, decodeURIComponent(museumPhoto[1]));
    // The Podcast Room's feed road (rss.js).
    if (url.pathname === '/api/v1/rss' && req.method === 'GET') return await rssHandlers.feed(res, url);
    // The Knight's Library: the founding shelf, as data (library.js).
    if (url.pathname === '/api/v1/library' && req.method === 'GET') return libraryHandlers.shelf(res);
    if (url.pathname === '/api/v1/directory/coverage' && req.method === 'GET') return await directoryHandlers.coverage(req, res);
    if (url.pathname === '/api/v1/directory/places' && req.method === 'GET') return await directoryHandlers.placesList(req, res);
    if (url.pathname === '/api/v1/directory/search' && req.method === 'GET') return await directoryHandlers.search(req, res, url);
    const dirBiz = /^\/api\/v1\/directory\/businesses\/(.+)$/.exec(url.pathname);
    if (dirBiz && req.method === 'GET') return await directoryHandlers.business(req, res, decodeURIComponent(dirBiz[1]));
    const trollPostAction = /^\/api\/v1\/trolls\/posts\/([^/]+)\/(marks|report)$/.exec(url.pathname);
    if (trollPostAction && req.method === 'POST') return await trollHandlers[trollPostAction[2] === 'marks' ? 'mark' : 'report'](req, res, decodeURIComponent(trollPostAction[1]));
    const trollColumnAction = /^\/api\/v1\/trolls\/herald\/([^/]+)\/(marks|report)$/.exec(url.pathname);
    if (trollColumnAction && req.method === 'POST') return await trollHandlers[trollColumnAction[2] === 'marks' ? 'markColumn' : 'reportColumn'](req, res, decodeURIComponent(trollColumnAction[1]));
    if (url.pathname === '/api/v1/keepers/auth' && req.method === 'POST') return await trollHandlers.keeperAuth(req, res, ip);
    if (url.pathname === '/api/v1/keepers/queue' && req.method === 'GET') return trollHandlers.keeperQueue(req, res);
    if (url.pathname === '/api/v1/keepers/decide' && req.method === 'POST') return await trollHandlers.keeperDecide(req, res);
    if (url.pathname === '/api/v1/keepers/decide-application' && req.method === 'POST') return await trollHandlers.keeperDecideApplication(req, res);
    if (url.pathname === '/api/v1/trolls/claim/reveal' && req.method === 'POST') return await trollHandlers.claimReveal(req, res);
    if (url.pathname === '/api/v1/keepers/claims/revoke' && req.method === 'POST') return await trollHandlers.keeperClaimsRevoke(req, res);
    if (url.pathname === '/api/v1/keepers/claims/resolve' && req.method === 'POST') return await trollHandlers.keeperClaimsResolve(req, res);
    if (url.pathname === '/api/v1/keepers/decide-meet' && req.method === 'POST') return await trollHandlers.keeperDecideMeet(req, res);
    if (url.pathname === '/api/v1/keepers/decide-shop' && req.method === 'POST') return await trollHandlers.keeperDecideShop(req, res);
    if (url.pathname === '/api/v1/keepers/decide-pulse' && req.method === 'POST') return await trollHandlers.keeperDecidePulse(req, res);
    if (url.pathname === '/api/v1/trolls/keeper/herald' && req.method === 'POST') return await trollHandlers.keeperDecideColumn(req, res);
    // Troll boards (▦): petitions to the Table, the troll's own shelf,
    // the public shelf, and the court's ruling on a petition (trolls.js).
    if (url.pathname === '/api/v1/trolls/boards/propose' && req.method === 'POST') return await trollHandlers.proposeBoard(req, res);
    if (url.pathname === '/api/v1/trolls/boards/mine' && req.method === 'GET') return trollHandlers.myBoards(req, res);
    if (url.pathname === '/api/v1/boards' && req.method === 'GET') return trollHandlers.boardsList(res);
    if (url.pathname === '/api/v1/boards/posts' && req.method === 'GET') return trollHandlers.boardPosts(res, url);
    if (url.pathname === '/api/v1/keepers/boards/decide' && req.method === 'POST') return await trollHandlers.keeperDecideBoardProposal(req, res);
    // MEET — the dating room (meet.js): oath, masks, matches, threads.
    if (url.pathname === '/api/v1/meet/enter' && req.method === 'POST') return await meetHandlers.enter(req, res);
    if (url.pathname === '/api/v1/meet/state' && req.method === 'GET') return meetHandlers.state(req, res);
    if (url.pathname === '/api/v1/meet/photo' && req.method === 'POST') return await meetHandlers.photoUpload(req, res);
    if (url.pathname === '/api/v1/meet/photo' && req.method === 'GET') return await meetHandlers.photoServe(req, res, url);
    if (url.pathname === '/api/v1/meet/profile' && req.method === 'POST') return await meetHandlers.setProfile(req, res);
    if (url.pathname === '/api/v1/meet/cards' && req.method === 'GET') return meetHandlers.cards(req, res);
    if (url.pathname === '/api/v1/meet/like' && req.method === 'POST') return await meetHandlers.like(req, res);
    if (url.pathname === '/api/v1/meet/threads' && req.method === 'GET') return meetHandlers.threads(req, res);
    if (url.pathname === '/api/v1/meet/thread' && req.method === 'GET') return meetHandlers.thread(req, res, url);
    if (url.pathname === '/api/v1/meet/thread/send' && req.method === 'POST') return await meetHandlers.threadSend(req, res);
    if (url.pathname === '/api/v1/meet/thread/voice' && req.method === 'POST') return await meetHandlers.threadVoice(req, res, url);
    if (url.pathname === '/api/v1/meet/thread/media' && req.method === 'GET') return meetHandlers.threadMedia(req, res, url);
    if (url.pathname === '/api/v1/meet/thread/video' && req.method === 'POST') return await meetHandlers.threadVideo(req, res);
    if (url.pathname === '/api/v1/meet/thread/call-done' && req.method === 'POST') return await meetHandlers.threadCallDone(req, res);
    if (url.pathname === '/api/v1/meet/thread/reveal' && req.method === 'POST') return await meetHandlers.threadReveal(req, res);
    if (url.pathname === '/api/v1/meet/thread/end' && req.method === 'POST') return await meetHandlers.threadEnd(req, res);
    if (url.pathname === '/api/v1/meet/report' && req.method === 'POST') return await meetHandlers.report(req, res);
    // The website is the entrance, the Scroll, and the journey gates.
    // Accounts live in the app and at the door. Never proxy browsers to
    // the Rust world.
    if (url.pathname === '/api/subscribe' && req.method === 'POST') return await handleSubscribe(req, res, ip);
    if (url.pathname === '/api/subscribe') return json(res, 405, { ok: false, error: 'Method not allowed.' });
    if (url.pathname === '/api/interest' && req.method === 'POST') return await handleInterest(req, res, ip);
    if (url.pathname === '/api/interest') return json(res, 405, { ok: false, error: 'Method not allowed.' });
    if (url.pathname === '/confirm') return handleConfirm(res, url);
    if (url.pathname === '/unsubscribe') return handleUnsubscribe(res, url);
    // /login and /join: there is no password door on the website —
    // members enter through the app. Both land on the Scroll, where
    // anyone can petition for an invitation.
    if (url.pathname === '/login' || url.pathname === '/join') { res.writeHead(302, { Location: '/enter.html' }); return res.end(); }
    // static — the entrance, the Scroll, the Charter, and the journey gates
    const GAME_PAGES = new Set(['/index.html', '/melee.html', '/game.html', '/enter.html', '/charter.html', '/triangle.html', '/grid.html', '/black-gate.html', '/favicon.svg', '/troll.html', '/plaza.html', '/commons.html', '/forge.html', '/ivy.html', '/harp.html', '/podcast.html', '/meet.html', '/library.html', '/museum.html', '/bank.html', '/boards.html', '/herald.html', '/devices.html', '/directory.html', '/gifts.html', '/wall.html', '/photos.html', '/accords.html', '/keepers.html', '/tally.html', '/proof.html', '/atrium.html', '/kart.html', '/realm.html', '/soon.html', '/signin.html', '/atrium.css', '/atrium.js', '/kart.js', '/realm.css', '/realm.js', '/butterfly.js', '/styles.css', '/pro.css', '/beauty.css', '/tip.js', '/lang.js', '/share.js', '/assets/inter-latin.woff2', '/assets/noto-sans-runic.ttf', '/vendor/hls.min.js', '/vendor/qrcode.min.js', '/vendor/livekit-client.umd.js']);
    const CLEAN_PATHS = { '/plaza': '/plaza.html', '/commons': '/commons.html', '/troll': '/troll.html', '/forge': '/forge.html', '/ivy': '/ivy.html', '/harp': '/harp.html', '/podcast': '/podcast.html', '/meet': '/meet.html', '/library': '/library.html', '/museum': '/museum.html', '/bank': '/bank.html', '/boards': '/boards.html', '/herald': '/herald.html', '/devices': '/devices.html', '/charter': '/charter.html', '/enter': '/enter.html', '/game': '/game.html', '/commons/directory': '/directory.html', '/gifts': '/gifts.html', '/wall': '/wall.html', '/photos': '/photos.html', '/accords': '/accords.html', '/keepers': '/keepers.html', '/tally': '/tally.html', '/proof': '/proof.html', '/signin': '/signin.html' };
    let file = url.pathname === '/' ? (/^forge\./i.test(String(req.headers.host || '')) ? '/forge.html' : '/index.html') : (CLEAN_PATHS[url.pathname] || url.pathname); // forge.<domain>/ opens the Forge (lane W1)
    if (!GAME_PAGES.has(file)) return notFound(res, url);
    file = path.normalize(file).replace(/^(\.\.[/\\])+/, '');
    const full = path.join(PUBLIC_DIR, file);
    if (!full.startsWith(PUBLIC_DIR)) { res.writeHead(403); return res.end('Forbidden'); }
    fs.readFile(full, (err, buf) => {
      if (err) return notFound(res, url);
      const isCode = /\.(html|css|js)$/.test(full);
      res.writeHead(200, { 'Content-Type': MIME[path.extname(full)] || 'application/octet-stream', 'Cache-Control': isCode ? 'no-cache' : 'public, max-age=86400' });
      res.end(buf);
    });
  } catch (e) { json(res, 500, { ok: false, error: 'Something went wrong on our side. Please try again.' }); }
});

// Game-only website: no browser socket proxy to the Rust world.
// The Android app talks to the backend directly.
if (require.main === module) server.listen(PORT, HOST, () => console.log(`Macksie ${VERSION} → http://${HOST}:${PORT}  (mail: ${process.env.SMTP_HOST ? 'SMTP ' + process.env.SMTP_HOST : 'file outbox ' + OUTBOX_DIR}${APP_ORIGIN ? ', world: ' + APP_ORIGIN : ''})`));
module.exports = { server, validEmail, validateInterest, validIdentity, core, trolls, meet, iptv, rss, library, lives, museum, directory };
