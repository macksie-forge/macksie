import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import {
  commentsBasePath,
  listHeldThreadComments,
  listThreadComments,
  placeThreadComment,
  postThreadComment,
} from '../src/api/comments.js';

/* Run #10 lane C2 — comments everywhere in the framed rooms
 * (the desktop's Herald, Harp, and Forge faces): the shared
 * thread roads, asserted exactly as the Core speaks them,
 * with fetch forbidden — the desktop IPC road carries them. */
function mockInvoke() {
  const calls = [];
  globalThis.window = {
    __TAURI_INTERNALS__: {
      invoke: async (command, args) => {
        calls.push({ command, args });
        return { ok: true };
      },
    },
  };
  const originalFetch = globalThis.fetch;
  globalThis.fetch = () => { throw new Error('desktop must not use HTTP fetch'); };
  return { calls, restore: () => { globalThis.fetch = originalFetch; } };
}

test('thread base paths: one road per surface, forge names two words', () => {
  assert.equal(commentsBasePath('herald', 'pub 1'), '/api/v1/herald/publications/pub%201/comments');
  assert.equal(commentsBasePath('harp', 'show-1'), '/api/v1/harp/shows/show-1/comments');
  assert.equal(commentsBasePath('library', 'pic-1'), '/api/v1/library/plaza/pic-1/comments');
  assert.equal(commentsBasePath('work', 'w-1'), '/api/v1/work/w-1/comments');
  assert.equal(commentsBasePath('forge', 'knight', 'my repo'), '/api/v1/forge/repos/knight/my%20repo/comments');
  assert.equal(commentsBasePath('nowhere', 'x'), '');
});

test('thread roads: read, speak, held, and the valve stay on the Core', async () => {
  const { calls, restore } = mockInvoke();
  try {
    await listThreadComments('herald', 'pub-1');
    await postThreadComment('harp', 'show-1', '', '  Lovely show. ');
    await postThreadComment('work', 'w-1', '', 'A reply', 'c-1');
    await listHeldThreadComments('library', 'pic-1');
    await placeThreadComment('forge', 'knight', 'repo', 'c 9', true);
    await placeThreadComment('forge', 'knight', 'repo', 'c-9', false);
    assert.deepEqual(calls.map((call) => [call.args.method || 'GET', call.args.path]), [
      ['GET', '/api/v1/herald/publications/pub-1/comments'],
      ['POST', '/api/v1/harp/shows/show-1/comments'],
      ['POST', '/api/v1/work/w-1/comments'],
      ['GET', '/api/v1/library/plaza/pic-1/comments/held'],
      ['POST', '/api/v1/forge/repos/knight/repo/comments/c%209/place'],
      ['POST', '/api/v1/forge/repos/knight/repo/comments/c-9/place'],
    ]);
    assert.deepEqual(calls[1].args.body, { body: 'Lovely show.' });
    assert.deepEqual(calls[2].args.body, { body: 'A reply', parent_comment_id: 'c-1' });
    assert.deepEqual(calls[4].args.body, { place: true });
    assert.deepEqual(calls[5].args.body, { place: false });
  } finally { restore(); }
});

test('the panel stands on the Herald, Harp, and Forge faces with a labelled box', () => {
  const panel = readFileSync(new URL('../src/components/ThreadComments.jsx', import.meta.url), 'utf8');
  assert.ok(panel.includes('Add a comment'), 'the box carries a visible label');
  assert.ok(panel.includes('Write a comment first — the comment box is empty.'), 'an empty box is refused in plain words');
  assert.ok(panel.includes('Release — publish this comment') && panel.includes('Refuse — remove this comment'));
  assert.ok(panel.includes('Held comments — waiting for you'));
  for (const page of ['HeraldPage.jsx', 'HarpPage.jsx', 'ForgePage.jsx']) {
    const source = readFileSync(new URL(`../src/pages/${page}`, import.meta.url), 'utf8');
    assert.ok(source.includes('ThreadComments'), `${page} renders the panel`);
  }
  const herald = readFileSync(new URL('../src/pages/HeraldPage.jsx', import.meta.url), 'utf8');
  assert.ok(herald.includes('active.status === "published"'), 'comments stand only on published publications — the road refuses the rest');
});
