import test from 'node:test';
import assert from 'node:assert/strict';
import { coreRequest, coreBlobRequest } from '../src/api/coreClient.js';

test('desktop CRUD and query strings use IPC without fetching or exposing a token', async () => {
  const calls = [];
  globalThis.window = { __TAURI_INTERNALS__: { invoke: async (command, args) => { calls.push({ command, args }); return { ok: true }; } } };
  const originalFetch = globalThis.fetch;
  globalThis.fetch = () => { throw new Error('desktop must not use HTTP fetch'); };
  try {
    await coreRequest('/api/v1/herald/publications/draft', { method: 'PUT', body: JSON.stringify({ title: 'Updated' }) });
    await coreRequest('/api/v1/ivy/videos/video', { method: 'DELETE' });
    await coreRequest('/api/v1/harp/discover?q=hello%20world');
    assert.deepEqual(calls[0], { command: 'core_request', args: { method: 'PUT', path: '/api/v1/herald/publications/draft', body: { title: 'Updated' } } });
    assert.equal(calls[1].args.method, 'DELETE');
    assert.equal(calls[2].args.path, '/api/v1/harp/discover?q=hello%20world');
    assert.equal(window.MACKSIE_AUTH_TOKEN, undefined);
  } finally { globalThis.fetch = originalFetch; }
});

test('desktop binary media preserves non-UTF8 bytes and MIME type', async () => {
  globalThis.window = { __TAURI_INTERNALS__: { invoke: async (command, args) => {
    assert.equal(command, 'core_binary_request');
    assert.equal(args.path, '/api/v1/ivy/videos/test/stream');
    return { content_type: 'video/mp4', bytes: [0, 255, 128, 42] };
  } } };
  const blob = await coreBlobRequest('/api/v1/ivy/videos/test/stream');
  assert.equal(blob.type, 'video/mp4');
  assert.deepEqual([...new Uint8Array(await blob.arrayBuffer())], [0, 255, 128, 42]);
});

test('IPC failures become Error objects for Ward notices', async () => {
  globalThis.window = { __TAURI_INTERNALS__: { invoke: async () => { throw 'Core unavailable'; } } };
  await assert.rejects(coreRequest('/api/v1/identity'), /Core unavailable/);
});
