import test from 'node:test';
import assert from 'node:assert/strict';
import { coreRequest, optionalCoreRequest, coreBlobRequest, coreSnapshot, coreBaseUrl, coreErrorText, CORE_UNREACHABLE_WORDS } from '../src/api/coreClient.js';

// The web (fetch) road of coreClient: the desktop tests pin the
// Tauri IPC road; these pin the browser road the website rides —
// base URL by port, the bearer header, and every error shape.

function stubWindow({ port = '7331', origin = 'http://127.0.0.1:7331', token } = {}) {
  globalThis.window = { location: { port, origin } };
  if (token !== undefined) globalThis.window.MACKSIE_AUTH_TOKEN = token;
}

function stubFetch(handler) {
  const calls = [];
  globalThis.fetch = async (url, options) => { calls.push({ url, options }); return handler(url, options); };
  return calls;
}

function jsonResponse(body, { ok = true, status = 200 } = {}) {
  return { ok, status, text: async () => (body === null ? '' : JSON.stringify(body)), json: async () => body, blob: async () => new Blob(['x']) };
}

test('web road: a request round-trips JSON and carries the bearer token', async () => {
  stubWindow({ token: 'tok-123' });
  const calls = stubFetch(async () => jsonResponse({ identity: 'knight.example' }));
  const data = await coreRequest('/api/v1/identity');
  assert.deepEqual(data, { identity: 'knight.example' });
  assert.equal(calls[0].url, 'http://127.0.0.1:7331/api/v1/identity');
  assert.equal(calls[0].options.headers.get('Authorization'), 'Bearer tok-123');
});

test('web road: off the dev port the base is the development Core URL', async () => {
  stubWindow({ port: '5173', origin: 'http://localhost:5173' });
  assert.equal(coreBaseUrl(), 'http://127.0.0.1:7331');
  const calls = stubFetch(async () => jsonResponse({ ok: true }));
  await coreRequest('/api/v1/health');
  assert.equal(calls[0].url, 'http://127.0.0.1:7331/api/v1/health');
  // No token in the window: no Authorization header is invented.
  assert.equal(calls[0].options.headers.get('Authorization'), null);
});

test('web road: server error words surface; a wordless failure names its HTTP status', async () => {
  stubWindow({});
  stubFetch(async () => jsonResponse({ error: 'That name is taken.' }, { ok: false, status: 409 }));
  await assert.rejects(coreRequest('/api/v1/accounts'), /That name is taken\./);
  stubFetch(async () => jsonResponse(null, { ok: false, status: 500 }));
  await assert.rejects(coreRequest('/api/v1/accounts'), /Core request failed: HTTP 500/);
});

test('web road: a Core that never answered reads in plain words, never raw fetch text', async () => {
  stubWindow({});
  stubFetch(async () => { throw new TypeError('Failed to fetch'); });
  await assert.rejects(coreRequest('/api/v1/square'), (error) => error.message === CORE_UNREACHABLE_WORDS);
  await assert.rejects(coreBlobRequest('/api/v1/photos/1'), (error) => error.message === CORE_UNREACHABLE_WORDS);
  assert.doesNotMatch(CORE_UNREACHABLE_WORDS, /fetch|HTTP|\u2014/);
  // The bridge's own "could not send" words read the same way; the Core's
  // HTTP answers and its own words stand.
  assert.equal(coreErrorText('Core request failed: error sending request for url (http://127.0.0.1:7331/api/v1/x)'), CORE_UNREACHABLE_WORDS);
  assert.equal(coreErrorText(new TypeError('Load failed')), CORE_UNREACHABLE_WORDS);
  assert.equal(coreErrorText(new Error('Core request failed: HTTP 500')), 'Core request failed: HTTP 500');
  assert.equal(coreErrorText(new Error('That name is taken.')), 'That name is taken.');
});

test('web road: an unparseable success body is an invalid response, and an empty body is null', async () => {
  stubWindow({});
  stubFetch(async () => ({ ok: true, status: 200, text: async () => '<html>nope</html>' }));
  await assert.rejects(coreRequest('/api/v1/identity'), /invalid response/);
  stubFetch(async () => jsonResponse(null, { status: 204 }));
  assert.equal(await coreRequest('/api/v1/session', { method: 'DELETE' }), null);
});

test('optionalCoreRequest swallows failure to null and passes success through', async () => {
  stubWindow({});
  stubFetch(async () => { throw new Error('Core is down'); });
  assert.equal(await optionalCoreRequest('/api/v1/identity'), null);
  stubFetch(async () => jsonResponse({ status: 'ok' }));
  assert.deepEqual(await optionalCoreRequest('/api/v1/health'), { status: 'ok' });
});

test('coreSnapshot keeps the answered shelves and nulls only the failed one', async () => {
  stubWindow({});
  stubFetch(async (url) => {
    if (url.endsWith('/api/v1/mesh/peers')) throw new Error('mesh down');
    return jsonResponse({ from: url.split('/').pop() });
  });
  const snap = await coreSnapshot();
  assert.deepEqual(snap.protocol, { from: 'info' });
  assert.deepEqual(snap.identity, { from: 'identity' });
  assert.deepEqual(snap.announce, { from: 'announce' });
  assert.equal(snap.mesh, null);
});

test('web road blob: bytes and type survive, and a JSON error body names the failure', async () => {
  stubWindow({});
  stubFetch(async () => ({
    ok: true, status: 200,
    blob: async () => new Blob([new Uint8Array([0, 255, 128])], { type: 'image/png' }),
  }));
  const blob = await coreBlobRequest('/api/v1/library/file/1');
  assert.equal(blob.type, 'image/png');
  assert.deepEqual([...new Uint8Array(await blob.arrayBuffer())], [0, 255, 128]);
  stubFetch(async () => jsonResponse({ error: 'No such file.' }, { ok: false, status: 404 }));
  await assert.rejects(coreBlobRequest('/api/v1/library/file/2'), /No such file\./);
});
