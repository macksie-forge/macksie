import test from 'node:test';
import assert from 'node:assert/strict';
import { getCopies, verifyCopies, addCopyPlace, removeCopyPlace, libraryWords, agoWords } from '../src/api/copies.js';

function mockInvoke() {
  const calls = [];
  globalThis.window = { __TAURI_INTERNALS__: { invoke: async (command, args) => { calls.push(args); return {}; } } };
  const originalFetch = globalThis.fetch;
  globalThis.fetch = () => { throw new Error('desktop must not use HTTP fetch'); };
  return { calls, restore: () => { globalThis.fetch = originalFetch; } };
}

test('copies roads: the member reads, checks, names and forgets copies on their own Core', async () => {
  const { calls, restore } = mockInvoke();
  try {
    await getCopies();
    await verifyCopies();
    await addCopyPlace('pictures', 'backup drive', 'backup_drive', '/mnt/drive/pictures');
    await removeCopyPlace('pictures-1');
    assert.deepEqual(calls.map((c) => [c.method, c.path]), [
      ['GET', '/api/v1/copies'],
      ['POST', '/api/v1/copies/verify'],
      ['POST', '/api/v1/copies/places'],
      ['POST', '/api/v1/copies/places/remove'],
    ]);
    assert.equal(calls[2].body.kind, 'backup_drive');
  } finally { restore(); }
});

const NOW = 1_800_000_000;
const lib = (copies) => ({ label: 'Pictures', copies });

test('headline: the count is first, with where the copies live and when they were checked', () => {
  const words = libraryWords(lib([
    { where: 'This computer', counted: true, verified_at: NOW },
    { where: 'minidesk', counted: true, verified_at: NOW - 60 },
    { where: 'backup drive', counted: true, verified_at: NOW - 30 },
  ]), NOW);
  assert.equal(words.headline, 'Pictures — 3 copies: this computer, minidesk and backup drive');
  assert.equal(words.last, 'Last checked today.');
  assert.deepEqual(words.caveats, []);
});

test('honesty: a behind, stale, unreachable or unchecked copy is never counted and says so', () => {
  const words = libraryWords(lib([
    { where: 'This computer', counted: true, verified_at: NOW },
    { where: 'backup drive', counted: false, state: 'unreachable', words: "Can't be reached right now — is it plugged in?" },
    { where: 'minidesk', counted: false, state: 'unverified', words: 'Never checked yet.' },
  ]), NOW);
  assert.equal(words.confirmed, 1);
  assert.match(words.headline, /^Pictures — 1 copy: this computer$/);
  assert.deepEqual(words.caveats, [
    "backup drive: Can't be reached right now — is it plugged in?",
    'minidesk: Never checked yet.',
  ]);
});

test('a lone copy is called out as one copy, and none is called none', () => {
  const one = libraryWords(lib([{ where: 'This computer', counted: true, verified_at: NOW }]), NOW);
  assert.match(one.caveats[0], /Only one copy/);
  const none = libraryWords(lib([{ where: 'backup drive', counted: false, words: 'Never checked yet.' }]), NOW);
  assert.equal(none.headline, 'Pictures — no confirmed copies');
  assert.equal(none.last, 'Not checked yet.');
});

test('last checked uses the oldest confirmed check, in plain days', () => {
  const words = libraryWords(lib([
    { where: 'This computer', counted: true, verified_at: NOW },
    { where: 'backup drive', counted: true, verified_at: NOW - 2 * 86400 - 10 },
  ]), NOW);
  assert.equal(words.last, 'Last checked 2 days ago.');
  assert.equal(agoWords(NOW - 86400, NOW), 'yesterday');
  assert.equal(agoWords(null, NOW), 'never');
});
