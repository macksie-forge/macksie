'use strict';
/* Forge Looking Glass — read-only Git history, served as Worlds, Timelines,
   Moments, Constellations, Milestones, and Eon chronology. Every star is a
   real Git object; UNKNOWN is a first-class answer, never invented data.
   Safety: only allowlisted repositories (default: this checkout), no shell,
   strict identifier validation, bounded output, best-effort secret scrub. */
const fs = require('node:fs');
const path = require('node:path');
const crypto = require('node:crypto');
const { execFileSync } = require('node:child_process');

const MAX_DIFF_BYTES = 200 * 1024;
const PAGE_CAP = 100;

function appRoot() { return path.resolve(__dirname); }

function resolveWorlds() {
  const seen = new Map();
  const add = (p) => {
    try {
      const real = fs.realpathSync(p);
      if (!fs.statSync(real).isDirectory()) return;
      execFileSync('git', ['-C', real, 'rev-parse', '--git-dir'], { timeout: 8000, stdio: ['ignore', 'pipe', 'ignore'] });
      const base = (path.basename(real) || 'world').toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '') || 'world';
      let slug = base, n = 1;
      while (seen.has(slug)) slug = base + '-' + (++n);
      seen.set(slug, { slug, path: real });
    } catch {}
  };
  add(appRoot());
  const extra = String(process.env.MACKSIE_FORGE_WORLDS || '');
  for (const p of extra.split(':')) { if (p.trim()) add(p.trim()); }
  return [...seen.values()];
}
function findWorld(slug) {
  if (!/^[a-z0-9][a-z0-9-]*$/.test(String(slug || ''))) return null;
  return resolveWorlds().find((w) => w.slug === String(slug)) || null;
}
function git(world, args, opts) {
  return execFileSync('git', ['-C', world.path, ...args], {
    timeout: 10000, maxBuffer: 8 * 1024 * 1024,
    ...opts,
  }).toString('utf8');
}
function isEmptyRepo(world) {
  try { git(world, ['rev-parse', '--verify', 'HEAD'], { stdio: ['ignore', 'pipe', 'ignore'] }); return false; }
  catch { return true; }
}
function worldHead(world) {
  try { return git(world, ['rev-parse', 'HEAD'], { stdio: ['ignore', 'pipe', 'ignore'] }).trim() || null; }
  catch { return null; }
}
function validSha(s) { return /^[0-9a-f]{4,64}$/i.test(String(s || '')); }
function validRef(s) { return /^[A-Za-z0-9][A-Za-z0-9/_\-.]*$/.test(String(s || '')) && String(s).length <= 128; }
// --verify alone accepts any well-formed SHA; cat-file -e proves existence.
function existsCommit(world, rev) {
  try { git(world, ['cat-file', '-e', rev + '^{commit}'], { stdio: ['ignore', 'pipe', 'ignore'] }); return true; }
  catch { return false; }
}

// Best-effort secret scrub for displayed diffs. Real history is never
// rewritten; only this presentation layer redacts, and it says so.
const SECRET_RES = [
  /-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----[\s\S]*?-----END [A-Z0-9 ]*PRIVATE KEY-----/g,
  /\b(AKIA[0-9A-Z]{16})\b/g,
  /\b(ghp_[A-Za-z0-9_]{10,}|gho_[A-Za-z0-9_]{10,}|github_pat_[A-Za-z0-9_]{10,})\b/g,
  /\b(sk-live-[A-Za-z0-9_-]{8,})\b/g,
  /(?<=["']?(password|passwd|secret|api[_-]?key|auth[_-]?token)["']?\s*[:=]\s*["']?)[^\s"'}\],;]+/gi,
];
function scrubSecrets(text) {
  let out = String(text), n = 0;
  for (const re of SECRET_RES) {
    re.lastIndex = 0;
    out = out.replace(re, (m) => { n++; return '[redacted:' + (m.includes('PRIVATE KEY') ? 'key-block' : 'secret') + ']'; });
  }
  return { text: out, redacted: n };
}

function defaultBranch(world) {
  const cands = [];
  try {
    const sym = git(world, ['symbolic-ref', 'refs/remotes/origin/HEAD'], { stdio: ['ignore', 'pipe', 'ignore'] }).trim();
    if (sym) cands.push(sym.split('/').pop());
  } catch {}
  cands.push('master', 'main');
  for (const b of cands) {
    try { git(world, ['rev-parse', '--verify', 'refs/heads/' + b], { stdio: ['ignore', 'pipe', 'ignore'] }); return b; } catch {}
  }
  try {
    const first = git(world, ['branch', '--format=%(refname:short)'], { stdio: ['ignore', 'pipe', 'ignore'] }).trim().split('\n')[0];
    if (first) return first;
  } catch {}
  return null;
}
function listTimelines(world) {
  if (isEmptyRepo(world)) return { empty: true, timelines: [] };
  const def = defaultBranch(world);
  let cur = null;
  try { cur = git(world, ['branch', '--show-current'], { stdio: ['ignore', 'pipe', 'ignore'] }).trim() || null; } catch {}
  const raw = git(world, ['branch', '--format=%(refname:short)%00%(objectname)%00%(committerdate:unix)'], { stdio: ['ignore', 'pipe', 'ignore'] });
  const timelines = [];
  for (const line of raw.trim().split('\n')) {
    if (!line.trim()) continue;
    const [name, head, ts] = line.split('\0');
    if (!validRef(name)) continue;
    let ahead = null, behind = null, diverged = null;
    if (def && name !== def) {
      try {
        const counts = git(world, ['rev-list', '--left-right', '--count', def + '...' + name], { stdio: ['ignore', 'pipe', 'ignore'] }).trim().split(/\s+/);
        behind = Number(counts[0]); ahead = Number(counts[1]);
        diverged = behind > 0 && ahead > 0;
      } catch { ahead = null; behind = null; }
    }
    timelines.push({ name, head, lastCommitAt: Number(ts) * 1000, current: name === cur, isDefault: name === def, ahead, behind, diverged });
  }
  return { empty: false, defaultBranch: def, timelines };
}
function listMoments(world, timeline, limit, offset) {
  limit = Math.max(1, Math.min(PAGE_CAP, Number(limit) || 30));
  offset = Math.max(0, Number(offset) || 0);
  if (!validRef(timeline)) return { code: 422, body: { ok: false, error: 'That timeline name is not well-formed.' } };
  if (!existsCommit(world, 'refs/heads/' + timeline)) {
    return { code: 404, body: { ok: false, error: 'No such timeline in this world.' } };
  }
  const fmt = '%H%x00%P%x00%an%x00%ae%x00%at%x00%ct%x00%s%x00%b%x1e';
  const raw = git(world, ['log', '--format=' + fmt, '--max-count=' + (limit + 1), '--skip=' + offset, timeline, '--'], { stdio: ['ignore', 'pipe', 'ignore'] });
  const recs = raw.split('\x1e').filter((s) => s.trim()).map((entry) => {
    const [sha, parents, author, email, at, ct, subject, body] = entry.replace(/^\n/, '').split('\0');
    return {
      sha, parents: parents ? parents.split(' ').filter(Boolean) : [],
      author, email, authorAt: Number(at) * 1000, committerAt: Number(ct) * 1000,
      subject: (subject || '').slice(0, 200), body: (body || '').trim().slice(0, 2000),
    };
  });
  return { code: 200, body: { ok: true, moments: recs.slice(0, limit), hasMore: recs.length > limit, timeline } };
}
function getMoment(world, sha) {
  if (!validSha(sha)) return { code: 422, body: { ok: false, error: 'That moment id is not well-formed.' } };
  if (!existsCommit(world, sha)) return { code: 404, body: { ok: false, error: 'No such moment in this world.' } };
  const full = git(world, ['rev-parse', sha], { stdio: ['ignore', 'pipe', 'ignore'] }).trim();
  const fmt = '%H%x00%P%x00%an%x00%ae%x00%at%x00%ct%x00%s%x00%b';
  const [s2, parents, author, email, at, ct, subject, body] = git(world, ['show', '-s', '--format=' + fmt, full], { stdio: ['ignore', 'pipe', 'ignore'] }).split('\0');
  void s2;
  return { code: 200, body: { ok: true, moment: { sha: full, parents: parents ? parents.split(' ').filter(Boolean) : [], author, email, authorAt: Number(at) * 1000, committerAt: Number(ct) * 1000, subject: (subject || '').slice(0, 200), body: (body || '').trim().slice(0, 4000) } } };
}
function getDiff(world, sha) {
  if (!validSha(sha)) return { code: 422, body: { ok: false, error: 'That moment id is not well-formed.' } };
  if (!existsCommit(world, sha)) return { code: 404, body: { ok: false, error: 'No such moment in this world.' } };
  const full = git(world, ['rev-parse', sha], { stdio: ['ignore', 'pipe', 'ignore'] }).trim();
  let raw;
  try { raw = execFileSync('git', ['-C', world.path, 'show', '--format=', '--no-ext-diff', '--src-prefix=a/', '--dst-prefix=b/', full], { timeout: 10000, maxBuffer: 8 * 1024 * 1024, stdio: ['ignore', 'pipe', 'ignore'] }).toString('utf8'); }
  catch (e) { return { code: 500, body: { ok: false, error: 'That diff could not be read.' } }; }
  let truncated = false;
  if (raw.length > MAX_DIFF_BYTES) { raw = raw.slice(0, MAX_DIFF_BYTES); truncated = true; }
  const { text, redacted } = scrubSecrets(raw);
  return { code: 200, body: { ok: true, sha: full, diff: text, truncated, secretsRedacted: redacted, note: redacted ? 'Display-layer redaction only; history untouched.' : null } };
}
function listMilestones(world) {
  if (isEmptyRepo(world)) return { code: 200, body: { ok: true, milestones: [], empty: true } };
  let raw = '';
  try { raw = git(world, ['tag', '--list', '--format=%(refname:short)%00%(objectname:short)%00%(creatordate:unix)%00%(contents:subject)'], { stdio: ['ignore', 'pipe', 'ignore'] }); } catch {}
  const milestones = raw.trim() ? raw.trim().split('\n').map((line) => {
    const [name, target, ts, subject] = line.split('\0');
    return { name, target, createdAt: ts && Number(ts) ? Number(ts) * 1000 : null, note: (subject || '').slice(0, 200) };
  }).filter((m) => m.name) : [];
  return { code: 200, body: { ok: true, milestones } };
}
function eonChronology(world, limit) {
  limit = Math.max(1, Math.min(50, Number(limit) || 30));
  if (isEmptyRepo(world)) return { code: 200, body: { ok: true, events: [], empty: true } };
  const fmt = '%H%x00%P%x00%an%x00%at%x00%s';
  const raw = git(world, ['log', '--all', '--format=' + fmt, '--max-count=' + limit, '--'], { stdio: ['ignore', 'pipe', 'ignore'] });
  const events = raw.split('\n').filter((l) => l.trim()).map((line) => {
    const [sha, parents, author, at, subject] = line.split('\0');
    // Branch labels per event are resolved lazily by clients (bounded);
    // the chronology itself is one date-sorted stream, git time only.
    return { kind: 'moment', sha, parents: parents ? parents.split(' ').filter(Boolean) : [], author, gitAt: Number(at) * 1000, verifiedAt: null, subject: (subject || '').slice(0, 200), note: 'Git timestamp; no independent verification claimed.' };
  });
  return { code: 200, body: { ok: true, events } };
}
// A tree-ish path is relative, forward-slash separated, free of dot
// segments and escapes. Anything else is rejected, never resolved.
function cleanPath(p) {
  const s = String(p == null ? '' : p);
  if (s === '') return '';
  if (s.length > 512 || s.includes('\\') || s.includes('\0')) return null;
  if (s.startsWith('/') || s.startsWith('./')) return null;
  const parts = s.split('/');
  for (const part of parts) {
    if (part === '' || part === '.' || part === '..') return null;
    if (part.length > 128) return null;
  }
  return parts.join('/');
}
const FILE_CAP = 100 * 1024;
function listTree(world, sha, subpath) {
  if (!validSha(sha)) return { code: 422, body: { ok: false, error: 'That moment id is not well-formed.' } };
  const clean = cleanPath(subpath);
  if (clean === null) return { code: 422, body: { ok: false, error: 'That path is not allowed. Relative paths only, no escapes.' } };
  if (!existsCommit(world, sha)) return { code: 404, body: { ok: false, error: 'No such moment in this world.' } };
  const full = git(world, ['rev-parse', sha], { stdio: ['ignore', 'pipe', 'ignore'] }).trim();
  const treeish = clean === '' ? full : full + ':' + clean;
  let raw;
  try { raw = execFileSync('git', ['-C', world.path, 'ls-tree', '-l', '-z', treeish], { timeout: 10000, maxBuffer: 4 * 1024 * 1024, stdio: ['ignore', 'pipe', 'ignore'] }); }
  catch (e) { return { code: 404, body: { ok: false, error: 'That path does not exist at that moment.' } }; }
  const entries = [];
  for (const chunk of raw.toString('utf8').split('\0')) {
    if (!chunk.trim()) continue;
    // "<mode> <type> <sha> <size-padded-with-spaces>\t<name>"
    const m = chunk.match(/^(\d+) (\w+) ([0-9a-f]+)\s+(\S+)\t(.*)$/);
    if (!m) continue;
    entries.push({ mode: m[1], kind: m[2], sha: m[3], size: m[4] === '-' ? null : Number(m[4]), name: m[5] });
  }
  entries.sort((a, b) => (a.kind === b.kind ? (a.name < b.name ? -1 : 1) : (a.kind === 'tree' ? -1 : 1)));
  return { code: 200, body: { ok: true, sha: full, path: clean, entries: entries.slice(0, 500) } };
}
function readFileAt(world, sha, subpath) {
  if (!validSha(sha)) return { code: 422, body: { ok: false, error: 'That moment id is not well-formed.' } };
  const clean = cleanPath(subpath);
  if (clean === null || clean === '') return { code: 422, body: { ok: false, error: 'Name a file inside the tree. Relative paths only, no escapes.' } };
  if (!existsCommit(world, sha)) return { code: 404, body: { ok: false, error: 'No such moment in this world.' } };
  const full = git(world, ['rev-parse', sha], { stdio: ['ignore', 'pipe', 'ignore'] }).trim();
  let typeOut;
  try { typeOut = execFileSync('git', ['-C', world.path, 'cat-file', '-t', full + ':' + clean], { timeout: 10000, stdio: ['ignore', 'pipe', 'ignore'] }).toString('utf8').trim(); }
  catch (e) { return { code: 404, body: { ok: false, error: 'That file does not exist at that moment.' } }; }
  if (typeOut !== 'blob') return { code: 422, body: { ok: false, error: 'That path is not a file at that moment.' } };
  let buf;
  try { buf = execFileSync('git', ['-C', world.path, 'cat-file', 'blob', full + ':' + clean], { timeout: 10000, maxBuffer: 8 * 1024 * 1024, stdio: ['ignore', 'pipe', 'ignore'] }); }
  catch (e) { return { code: 500, body: { ok: false, error: 'That file could not be read.' } }; }
  // Binary is named, never rendered: size only, no bytes, no execution.
  const head = buf.slice(0, 8000);
  let binary = false;
  for (let i = 0; i < head.length; i++) { if (head[i] === 0) { binary = true; break; } }
  if (binary) return { code: 200, body: { ok: true, sha: full, path: clean, binary: true, bytes: buf.length, text: null, truncated: false } };
  let truncated = false, text = buf.toString('utf8');
  if (buf.length > FILE_CAP) { text = buf.slice(0, FILE_CAP).toString('utf8'); truncated = true; }
  return { code: 200, body: { ok: true, sha: full, path: clean, binary: false, bytes: buf.length, text, truncated } };
}
function compareFile(world, a, b, subpath) {
  if (!validSha(a) || !validSha(b)) return { code: 422, body: { ok: false, error: 'Both moment ids must be well-formed.' } };
  const clean = cleanPath(subpath);
  if (clean === null || clean === '') return { code: 422, body: { ok: false, error: 'Name a file inside the tree. Relative paths only, no escapes.' } };
  if (!existsCommit(world, a) || !existsCommit(world, b)) return { code: 404, body: { ok: false, error: 'No such moment in this world.' } };
  const fa = git(world, ['rev-parse', a], { stdio: ['ignore', 'pipe', 'ignore'] }).trim();
  const fb = git(world, ['rev-parse', b], { stdio: ['ignore', 'pipe', 'ignore'] }).trim();
  let raw;
  try { raw = execFileSync('git', ['-C', world.path, 'diff', '--no-ext-diff', '--no-color', fa, fb, '--', clean], { timeout: 10000, maxBuffer: 8 * 1024 * 1024, stdio: ['ignore', 'pipe', 'ignore'] }).toString('utf8'); }
  catch (e) { return { code: 500, body: { ok: false, error: 'That comparison could not be read.' } }; }
  let truncated = false;
  if (raw.length > MAX_DIFF_BYTES) { raw = raw.slice(0, MAX_DIFF_BYTES); truncated = true; }
  if (!raw.trim()) return { code: 200, body: { ok: true, a: fa, b: fb, path: clean, identical: true, diff: '', truncated: false, secretsRedacted: 0 } };
  const { text, redacted } = scrubSecrets(raw);
  return { code: 200, body: { ok: true, a: fa, b: fb, path: clean, identical: false, diff: text, truncated, secretsRedacted: redacted } };
}
function listDeployments() {
  // Verified deployments come from an explicit local record, never from
  // commit vibes. Absent file: UNKNOWN, honestly.
  const fromEnv = String(process.env.MACKSIE_FORGE_DEPLOYMENTS || '').trim();
  const p = fromEnv || path.join(appRoot(), 'data', 'forge-deployments.json');
  try {
    const recs = JSON.parse(fs.readFileSync(p, 'utf8'));
    if (!Array.isArray(recs)) throw new Error('bad shape');
    return { code: 200, body: { ok: true, deployments: recs.slice(0, 100).map((d) => ({ id: String(d.id || '').slice(0, 80), at: d.at || null, commit: String(d.commit || '').slice(0, 40), where: String(d.where || '').slice(0, 120), by: String(d.by || '').slice(0, 80) })) } };
  } catch {
    return { code: 200, body: { ok: true, deployments: [], unknown: true, note: 'No verified deployment record on file — UNKNOWN, not assumed.' } };
  }
}
function codexLookup(core, loadDb, fingerprint) {
  // Read-only bridge to the Black Hole experiment when it is present.
  // A Git object id and a file SHA-256 are different things; this lookup
  // takes an explicit file fingerprint and says UNKNOWN when absent.
  if (!/^[0-9a-f]{64}$/i.test(String(fingerprint || ''))) {
    return { code: 422, body: { ok: false, error: 'A 64-character file fingerprint is required. (A Git object id is not the same thing.)' } };
  }
  if (!core || typeof core.getCodexRecord !== 'function' || typeof loadDb !== 'function') {
    return { code: 200, body: { ok: true, unknown: true, note: 'No Codex catalog on this server — UNKNOWN, not assumed.' } };
  }
  return core.getCodexRecord(loadDb(), String(fingerprint).toLowerCase());
}

module.exports = {
  resolveWorlds, findWorld, worldHead, listTimelines, listMoments, getMoment, getDiff,
  listTree, readFileAt, compareFile, cleanPath,
  listMilestones, eonChronology, listDeployments, codexLookup, scrubSecrets,
};
