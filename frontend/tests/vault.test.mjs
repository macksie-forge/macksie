import test from 'node:test';
import assert from 'node:assert/strict';
import {
  listSharedWithMe,
  listVaultFiles,
  listVaultShares,
  openSharedFile,
  revokeVaultShare,
  shareVaultFile,
} from '../src/api/vault.js';

/* The Vault sharing face talks to the member's own Core
 * through the desktop IPC road, exactly like every other
 * ward: assert the paths and methods the wiring sends, with
 * fetch forbidden. */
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

test('vault sharing roads: share, list shares, revoke stay on the Core', async () => {
  const { calls, restore } = mockInvoke();
  try {
    await listVaultFiles();
    await shareVaultFile('file 1', 'dame');
    await listVaultShares('file 1');
    await revokeVaultShare('file 1', 'share 9');
    assert.deepEqual(calls.map((call) => [call.args.method || 'GET', call.args.path]), [
      ['GET', '/api/v1/files'],
      ['POST', '/api/v1/vault/files/file%201/share'],
      ['GET', '/api/v1/vault/files/file%201/shares'],
      ['POST', '/api/v1/vault/files/file%201/shares/share%209/revoke'],
    ]);
    assert.deepEqual(calls[1].args.body, { recipient: 'dame' });
  } finally { restore(); }
});

test('vault sharing roads: shared-with-me list and open stay on the Core', async () => {
  const { calls, restore } = mockInvoke();
  try {
    await listSharedWithMe();
    await openSharedFile('file 1');
    assert.deepEqual(calls.map((call) => [call.args.method || 'GET', call.args.path]), [
      ['GET', '/api/v1/vault/shared-with-me'],
      ['GET', '/api/v1/vault/shared-with-me/file%201'],
    ]);
  } finally { restore(); }
});
