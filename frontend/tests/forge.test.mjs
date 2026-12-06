import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import {
  createForgeRepo,
  createGitToken,
  forgeCloneUrl,
  forgeRepoPath,
  getForgeFile,
  getForgeReadme,
  getForgeTree,
  listForgeRepos,
  listGitTokens,
  revokeGitToken,
} from '../src/api/forge.js';

/* The Forge face talks to the member's own Core through the
 * desktop IPC road, exactly like every other ward: assert the
 * paths and methods the wiring sends, with fetch forbidden. */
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

test('forge repo roads: list, create, tree, file, readme stay on the Core', async () => {
  const { calls, restore } = mockInvoke();
  try {
    await listForgeRepos();
    await createForgeRepo({ name: 'demo', description: 'a demo', visibility: 'public' });
    await getForgeTree('knight', 'demo', 'src/deep');
    await getForgeFile('knight', 'demo', 'src/lib.rs');
    await getForgeReadme('knight', 'demo');
    assert.deepEqual(calls.map((call) => [call.args.method || 'GET', call.args.path]), [
      ['GET', '/api/v1/forge/repos'],
      ['POST', '/api/v1/forge/repos'],
      ['GET', '/api/v1/forge/repos/knight/demo/tree?path=src%2Fdeep'],
      ['GET', '/api/v1/forge/repos/knight/demo/file?path=src%2Flib.rs'],
      ['GET', '/api/v1/forge/repos/knight/demo/readme'],
    ]);
    assert.deepEqual(calls[1].args.body, { name: 'demo', description: 'a demo', visibility: 'public' });
  } finally { restore(); }
});

test('forge git token roads: list, create, revoke stay on the Core', async () => {
  const { calls, restore } = mockInvoke();
  try {
    await listGitTokens();
    await createGitToken('laptop git');
    await revokeGitToken('token-id-1');
    assert.deepEqual(calls.map((call) => [call.args.method || 'GET', call.args.path]), [
      ['GET', '/api/v1/forge/git-tokens'],
      ['POST', '/api/v1/forge/git-tokens'],
      ['DELETE', '/api/v1/forge/git-tokens/token-id-1'],
    ]);
    assert.deepEqual(calls[1].args.body, { label: 'laptop git', repos: [] });
  } finally { restore(); }
});

test('forge git token mint can carry a per-repo scope', async () => {
  const { calls, restore } = mockInvoke();
  try {
    await createGitToken('ci', ['demo', 'other']);
    assert.equal(calls.length, 1);
    assert.equal(calls[0].args.method, 'POST');
    assert.equal(calls[0].args.path, '/api/v1/forge/git-tokens');
    assert.deepEqual(calls[0].args.body, { label: 'ci', repos: ['demo', 'other'] });
  } finally { restore(); }
});

test('the Forge page offers repo scoping in the mint flow and shows it on tokens', () => {
  const page = readFileSync(new URL('../src/pages/ForgePage.jsx', import.meta.url), 'utf8');
  assert.ok(page.includes('Limit to repositories'), 'the mint form offers a repo scope');
  assert.ok(page.includes('tokenRepos'), 'the mint form tracks the chosen repos');
  assert.ok(page.includes('Only for'), 'a scoped token shows its repos in the list');
  assert.ok(page.includes('For all your repositories'), 'an unscoped token says so plainly');
});

test('clone addresses are built from the Core base, never an outside host', () => {
  const repo = { owner: 'knight', name: 'demo', clone_path: '/api/v1/forge/git/knight/demo.git' };
  assert.equal(
    forgeCloneUrl('http://127.0.0.1:7331', repo),
    'http://127.0.0.1:7331/api/v1/forge/git/knight/demo.git',
  );
  assert.equal(forgeRepoPath('knight', 'demo'), '/api/v1/forge/repos/knight/demo');
});

test('the Forge page sends members nowhere off-site for a repo function', () => {
  const page = readFileSync(new URL('../src/pages/ForgePage.jsx', import.meta.url), 'utf8');
  const api = readFileSync(new URL('../src/api/forge.js', import.meta.url), 'utf8');
  for (const source of [page, api]) {
    assert.ok(!source.includes('git.macksie.com'), 'no Forgejo link remains');
    assert.ok(!source.includes('github.com'), 'no GitHub link remains');
    assert.ok(!source.includes('Forgejo'), 'no Forgejo pitch remains');
  }
  assert.ok(page.includes('listForgeRepos'), 'the page lists repos from the Core');
  assert.ok(page.includes('createForgeRepo'), 'the page creates repos on the Core');
  assert.ok(page.includes('getForgeTree'), 'the page browses repo files on the Core');
  assert.ok(page.includes('createGitToken'), 'the page manages git tokens on the Core');
});
