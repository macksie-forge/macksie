import test from 'node:test';
import assert from 'node:assert/strict';
import { getMyBackupStatus, backupWords } from '../src/api/backup.js';

/* The backup face talks to the member's own Core through the
 * desktop IPC road, like every other ward: assert the path the
 * wiring sends, with fetch forbidden. */
function mockInvoke(answer) {
  const calls = [];
  globalThis.window = {
    __TAURI_INTERNALS__: {
      invoke: async (command, args) => {
        calls.push({ command, args });
        return answer;
      },
    },
  };
  const originalFetch = globalThis.fetch;
  globalThis.fetch = () => { throw new Error('desktop must not use HTTP fetch'); };
  return { calls, restore: () => { globalThis.fetch = originalFetch; } };
}

test('backup status road: the member reads their own standing from their Core', async () => {
  const { calls, restore } = mockInvoke({ last_run_at: 1767225600, next_run_at: 1767312000 });
  try {
    const status = await getMyBackupStatus();
    assert.deepEqual(calls.map((call) => [call.args.method || 'GET', call.args.path]), [
      ['GET', '/api/v1/accounts/me/backup'],
    ]);
    assert.equal(status.last_run_at, 1767225600);
  } finally { restore(); }
});

test('backup words: last and next run lines are plain and labelled', () => {
  const words = backupWords({ last_run_at: 1767225600, next_run_at: 1767312000, last_outcome: 'complete' });
  assert.match(words.last, /^Last backup: /);
  assert.match(words.last, /(2025|2026)/);
  assert.match(words.next, /^Next backup: /);
  assert.match(words.next, /(2025|2026)/);
});

test('backup words: a member who has never run is told so plainly', () => {
  const words = backupWords({ last_run_at: null, next_run_at: null, last_outcome: 'never' });
  assert.equal(words.last, 'Last backup: never yet');
  assert.match(words.next, /^Next backup: soon/);
  const empty = backupWords(null);
  assert.equal(empty.last, 'Last backup: never yet');
});

test('backup words: a cap-paused run says it resumes on its own', () => {
  const words = backupWords({ last_run_at: 1767225600, next_run_at: 1767312000, last_outcome: 'progressing' });
  assert.match(words.last, /still copying/);
  assert.match(words.last, /resumes on its own/);
});
