/* Macksie DP0 — the desktop member session.
 *
 * The desktop app historically spoke to its node-local Core with the
 * Core's own dashboard token: the node knew the machine, never the
 * member. This module is the minimum honest member wiring on top of
 * the Core's existing accounts door (the same door the phone uses):
 *
 *   POST /api/v1/accounts/login   {username, password} -> session
 *   GET  /api/v1/accounts/me      (Bearer access token) -> the member
 *   POST /api/v1/accounts/logout  {refresh_token}       -> family dies
 *
 * The access token lives in memory only. The refresh token is held by
 * the platform Secret Service through the Rust bridge
 * (secret_store / secret_lookup / secret_clear — secret-tool), never
 * in localStorage, never in a file this code writes.
 *
 * NAMED LIMIT, plainly: silent refresh is NOT possible from the
 * desktop yet. Core refresh is sender-constrained to the member's
 * first registered device key (the phone's activation key), which
 * this machine does not hold — by design, a copied refresh token is
 * useless off-device. So when the access token dies (15 minutes) the
 * shell asks the member to sign in again, and says why. Silent
 * desktop refresh lands with the Core's device-join grant, not by
 * weakening the door here.
 *
 * Transport is injected ({request, secretStore, secretLookup,
 * secretClear}) so the whole flow is testable in Node; the shell
 * wires it to the Tauri bridge.
 */
"use strict";

const SESSION_SECRET_NAME = "session-refresh-token";

function createSession(deps) {
  const request = deps.request; // (method, path, body, token|null) -> Promise<any>
  const secretStore = deps.secretStore;
  const secretLookup = deps.secretLookup;
  const secretClear = deps.secretClear;
  const onChange = deps.onChange || function () {};

  let current = null; // {accountName, accessToken, refreshToken, familyId, accessExpiresAtMs}

  function publish() {
    onChange(current ? { accountName: current.accountName, familyId: current.familyId } : null);
  }

  async function adopt(session) {
    current = {
      accountName: session.account_name,
      accessToken: session.access_token,
      refreshToken: session.refresh_token,
      familyId: session.family_id,
      accessExpiresAtMs: session.access_expires_at_ms,
    };
    if (secretStore) {
      try { await secretStore(SESSION_SECRET_NAME, current.refreshToken); } catch { /* the session still stands for this run */ }
    }
    publish();
    return current;
  }

  return {
    member: () => (current ? { accountName: current.accountName, familyId: current.familyId } : null),
    accessToken: () => (current ? current.accessToken : null),

    async login(username, password) {
      const session = await request("POST", "/api/v1/accounts/login", {
        username: String(username || "").trim(),
        password: String(password || ""),
      }, null);
      return adopt(session);
    },

    /** Restore after a restart: the keyring holds only the refresh
     *  token, which this machine cannot spend (see the header), so
     *  restore honestly reports "signed out" unless a live access
     *  token is still in memory. It never pretends otherwise. */
    async restore() {
      if (current) {
        try {
          const me = await request("GET", "/api/v1/accounts/me", null, current.accessToken);
          current.accountName = me.account_name || current.accountName;
          publish();
          return current;
        } catch {
          current = null;
          publish();
          return null;
        }
      }
      return null;
    },

    async me() {
      if (!current) return null;
      return request("GET", "/api/v1/accounts/me", null, current.accessToken);
    },

    async logout() {
      const refreshToken = current ? current.refreshToken : null;
      current = null;
      publish();
      if (secretClear) { try { await secretClear(SESSION_SECRET_NAME); } catch { /* already gone */ } }
      if (refreshToken) {
        try { await request("POST", "/api/v1/accounts/logout", { refresh_token: refreshToken }, null); } catch { /* local sign-out stands */ }
      }
    },

    /** True when a stored refresh token exists in the Secret Service —
     *  the shell uses this only to word the sign-in door honestly
     *  ("this house knows you; sign in again to open it"). */
    async hasStoredToken() {
      if (!secretLookup) return false;
      try { return !!(await secretLookup(SESSION_SECRET_NAME)); } catch { return false; }
    },
  };
}

if (typeof window !== "undefined") {
  window.MacksieSession = { createSession, SESSION_SECRET_NAME };
}
if (typeof module !== "undefined" && module.exports) {
  module.exports = { createSession, SESSION_SECRET_NAME };
}
