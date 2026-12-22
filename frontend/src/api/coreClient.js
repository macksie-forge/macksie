const DEVELOPMENT_CORE_URL = "http://127.0.0.1:7331";

export function coreBaseUrl() {
  return window.location.port === "7331" ? window.location.origin : DEVELOPMENT_CORE_URL;
}

// The desktop shell's bridge to the Core. A room framed inside the shell
// (same origin) is not always given its own Tauri internals, so it
// borrows the shell's. Founder 2026-12-16: framed rooms said "Macksie is
// not running" because they could not reach the bridge.
export function tauriInvoke() {
  const own = window.__TAURI_INTERNALS__?.invoke;
  if (own) return own.bind(window.__TAURI_INTERNALS__);
  try {
    const parent = window.parent !== window ? window.parent.__TAURI_INTERNALS__ : null;
    if (parent?.invoke) return parent.invoke.bind(parent);
  } catch { /* a cross-origin parent: no bridge */ }
  return null;
}

// The member's own session, from the desktop shell around a framed
// room (same origin). Roads that act as a member (Ivy follows, Forge
// repos, Talk...) refuse the house key; they get this instead.
export function memberToken() {
  try {
    const own = window.macksieMemberToken?.();
    if (own) return own;
    return window.parent !== window ? window.parent.macksieMemberToken?.() || null : null;
  } catch { return null; }
}

function wantsMember(message, status) {
  return status === 401 || status === 403 || /HTTP 40[13]\b|rejected every local desktop credential|sign in|name or word not accepted|belongs to the owner|save your account/i.test(String(message || ""));
}

// A request that never reached the Core reads in plain words. The
// browser says "Failed to fetch" (WebKit: "Load failed"), the desktop
// bridge says "Core request failed: error sending request ..."; a room
// would show either raw. An HTTP answer from the Core keeps its words.
export const CORE_UNREACHABLE_WORDS = "Macksie is not answering just now, so this part is waiting. Try again in a moment.";

export function coreErrorText(error) {
  const text = String((error && error.message) || error || "").replace(/^(TypeError|Error):\s*/, "");
  if (!text || /^(Failed to fetch|Load failed|NetworkError\b|Could not connect to the server)|^Core request failed: (?!HTTP)/i.test(text)) {
    return CORE_UNREACHABLE_WORDS;
  }
  return text;
}

async function reachCore(url, init) {
  try {
    return await fetch(url, init);
  } catch (error) {
    if (error?.name === "AbortError") throw error;
    throw new Error(CORE_UNREACHABLE_WORDS);
  }
}

export async function coreRequest(path, options = {}) {
  const invoke = tauriInvoke();
  const body = options.body ? JSON.parse(options.body) : null;
  if (invoke) {
    try {
      return await invoke("core_request", { method: options.method || "GET", path, body });
    } catch (error) {
      const member = memberToken();
      if (!member || !wantsMember(error)) throw new Error(coreErrorText(error));
      try {
        return await invoke("session_request", { method: options.method || "GET", path, body, token: member });
      } catch (second) { throw new Error(coreErrorText(second)); }
    }
  }
  // No house key here (a visitor's browser): a signed-in member goes
  // straight in with their own session instead of knocking twice.
  const token = window.MACKSIE_AUTH_TOKEN || memberToken();
  const headers = new Headers(options.headers || {});
  if (token) headers.set("Authorization", `Bearer ${token}`);

  let response = await reachCore(`${coreBaseUrl()}${path}`, { ...options, headers });
  const member = memberToken();
  if ((response.status === 401 || response.status === 403) && member && member !== token) {
    headers.set("Authorization", `Bearer ${member}`);
    response = await reachCore(`${coreBaseUrl()}${path}`, { ...options, headers });
  }
  const text = await response.text();
  let data = null;
  try {
    data = text ? JSON.parse(text) : null;
  } catch {
    throw new Error(`Core returned an invalid response for ${path}`);
  }
  if (!response.ok) {
    throw new Error(data?.error || `Core request failed: HTTP ${response.status}`);
  }
  return data;
}

export async function optionalCoreRequest(path, options = {}) {
  try {
    return await coreRequest(path, options);
  } catch {
    return null;
  }
}

export async function coreBlobRequest(path, options = {}) {
  const invoke = tauriInvoke();
  if (invoke) {
    try {
      const response = await invoke("core_binary_request", { path });
      return new Blob([new Uint8Array(response.bytes)], { type: response.content_type });
    } catch (error) {
      const member = memberToken();
      if (!member || !wantsMember(error)) throw new Error(coreErrorText(error));
      try {
        const response = await invoke("session_binary_request", { method: "GET", path, body: null, token: member });
        return new Blob([new Uint8Array(response.bytes)], { type: response.content_type });
      } catch (second) { throw new Error(coreErrorText(second)); }
    }
  }
  // No house key here (a visitor's browser): a signed-in member goes
  // straight in with their own session instead of knocking twice.
  const token = window.MACKSIE_AUTH_TOKEN || memberToken();
  const headers = new Headers(options.headers || {});
  if (token) headers.set("Authorization", `Bearer ${token}`);
  let response = await reachCore(`${coreBaseUrl()}${path}`, { ...options, headers });
  const member = memberToken();
  if ((response.status === 401 || response.status === 403) && member && member !== token) {
    headers.set("Authorization", `Bearer ${member}`);
    response = await reachCore(`${coreBaseUrl()}${path}`, { ...options, headers });
  }
  if (!response.ok) {
    let message = `Core request failed: HTTP ${response.status}`;
    try { message = (await response.json())?.error || message; } catch { /* binary or empty error */ }
    throw new Error(message);
  }
  return response.blob();
}

export async function coreSnapshot() {
  const [protocol, identity, announce, mesh] = await Promise.all([
    optionalCoreRequest("/api/v1/protocol/info"),
    optionalCoreRequest("/api/v1/identity"),
    optionalCoreRequest("/api/v1/protocol/announce"),
    optionalCoreRequest("/api/v1/mesh/peers"),
  ]);
  return { protocol, identity, announce, mesh };
}

/** Send raw bytes (a file chunk) as the signed-in member: the desktop's
 *  raw bridge when inside the app, a plain fetch in a browser. */
export async function coreRawPost(path, blob) {
  const token = memberToken();
  if (!token) throw new Error("Sign in first.");
  const invoke = tauriInvoke();
  if (invoke) {
    const bodyBase64 = await new Promise((resolve, reject) => {
      const r = new FileReader();
      r.onload = () => resolve(String(r.result).split(",")[1] || "");
      r.onerror = () => reject(new Error("That file could not be read."));
      r.readAsDataURL(blob);
    });
    try { return await invoke("session_raw_request", { method: "POST", path, bodyBase64, token, uploadHeaders: {} }); }
    catch (error) { throw new Error(coreErrorText(error)); }
  }
  const response = await reachCore(`${coreBaseUrl()}${path}`, { method: "POST", headers: { "Content-Type": "application/octet-stream", Authorization: `Bearer ${token}` }, body: blob });
  const data = await response.json().catch(() => null);
  if (!response.ok) throw new Error(data?.error || `Core request failed: HTTP ${response.status}`);
  return data;
}
