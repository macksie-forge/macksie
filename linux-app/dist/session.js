/* Macksie — the desktop member session, with LOG IN ONCE.
 *
 * The desktop speaks to its node-local Core through the same
 * accounts door the phone uses:
 *
 *   POST /api/v1/accounts/login            {username, password} -> session
 *   POST /api/v1/accounts/activate         {username, code} -> {account_name, ticket, ticket_expires_at_ms}
 *   POST /api/v1/accounts/activate/complete {ticket, password, backup_email, device_pubkey, claim?} -> session
 *   POST /api/v1/door/device-join          {device_pubkey, class, name} -> code
 *   POST /api/v1/door/device-join/poll     {join_id, poll_secret} -> session, once
 *   POST /api/v1/accounts/refresh/challenge {refresh_token} -> nonce
 *   POST /api/v1/accounts/refresh          {refresh_token, nonce, signature} -> session
 *   GET  /api/v1/accounts/me               (Bearer access token) -> the member
 *   GET  /api/v1/accounts/devices/pending  (Bearer) -> joins waiting for a word
 *   POST /api/v1/accounts/devices/approve  {user_code, signature} (Bearer)
 *   POST /api/v1/accounts/devices/deny     {user_code} (Bearer)
 *   POST /api/v1/accounts/logout           {refresh_token} -> family dies
 *
 * This computer holds its OWN device key (ECDSA P-256, made and
 * kept by the Rust bridge in the platform Secret Service; the
 * private half never enters this file). Joining works like
 * this: this computer asks to join and shows a short code; a
 * member signed in on another device approves the code; the
 * session that comes back is bound to THIS computer's key, so
 * the Core's sender-constrained refresh — challenge, sign the
 * nonce with the device key, rotate — runs silently here, at
 * restore, before expiry, and once after a 401. A sign-in on a
 * joined computer lasts until the device is revoked or the
 * member signs out.
 *
 * With no account at all the app walks in as a troll, on this
 * computer's own key and with no screen asked of anyone:
 *
 *   POST /api/v1/accounts/troll/challenge {device_pubkey} -> nonce
 *   POST /api/v1/accounts/troll           {device_pubkey, nonce, signature} -> session
 *   POST /api/v1/accounts/troll/save      (Bearer) {name, password}
 *
 * A troll's account name is its permanent key; `displayName` is
 * the name to show, once saving has given it one.
 *
 * Password sign-in stays as the fallback door. Its session
 * rides the member's first device key, which this machine does
 * not hold, so a password sign-in still lasts about fifteen
 * minutes and cannot renew quietly — the dialog says so.
 *
 * The access token lives in memory only. The refresh token,
 * the joined device's id, and the member's name rest in the
 * platform Secret Service through the Rust bridge
 * (secret_store / secret_lookup / secret_clear), never in
 * localStorage, never in a file this code writes.
 *
 * Transport and the device key are injected ({request,
 * secretStore, secretLookup, secretClear, devicePublicKey,
 * deviceSignNonce, deviceSignJoin, deviceName}) so the whole
 * flow is testable in Node; the shell wires them to the Tauri
 * bridge.
 */
"use strict";

const SESSION_SECRET_NAME = "session-refresh-token";
const DEVICE_ID_SECRET_NAME = "session-device-id";
const ACCOUNT_SECRET_NAME = "session-account-name";
/** Renew a little before the access token dies. */
const REFRESH_SKEW_MS = 60_000;

function createSession(deps) {
  const request = deps.request; // (method, path, body, token|null) -> Promise<any>
  const secretStore = deps.secretStore;
  const secretLookup = deps.secretLookup;
  const secretClear = deps.secretClear;
  const devicePublicKey = deps.devicePublicKey || null; // () -> Promise<spki base64>
  const deviceSignNonce = deps.deviceSignNonce || null; // (nonce) -> Promise<signature base64>
  const deviceSignJoin = deps.deviceSignJoin || null; // ({joinId, devicePubkey, userCode}) -> Promise<signature base64>
  const deviceName = deps.deviceName || null; // () -> Promise<string>
  const now = deps.now || (() => Date.now());
  const onChange = deps.onChange || function () {};

  let current = null; // {accountName, accessToken, refreshToken, familyId, deviceId, joined, accessExpiresAtMs, refreshExpiresAtMs}
  let pendingActivation = null; // {accountName, ticket, expiresAtMs}
  let pendingJoin = null; // {joinId, userCode, pollSecret, expiresAtMs}
  let refreshInFlight = null;

  /** Only what differs from a plain member is added. */
  function troll_marks() {
    const marks = {};
    if (current.troll) marks.troll = true;
    if (current.displayName && current.displayName !== current.accountName) marks.displayName = current.displayName;
    return marks;
  }

  function publish() {
    onChange(current ? { accountName: current.accountName, familyId: current.familyId, ...troll_marks() } : null);
  }

  async function storeSecret(name, value) {
    if (!secretStore || value == null) return;
    try { await secretStore(name, value); } catch { /* the session still stands for this run */ }
  }

  async function clearSecret(name) {
    if (!secretClear) return;
    try { await secretClear(name); } catch { /* already gone */ }
  }

  async function adopt(session, joinedDeviceId) {
    // joinedDeviceId a string: this session was delivered to
    // this computer's own joined device. null: a password
    // session, which rides another device's key. undefined: a
    // renewal — the standing joined standing carries over.
    const previous = current;
    let deviceId;
    let joined;
    if (typeof joinedDeviceId === "string" && joinedDeviceId) {
      deviceId = joinedDeviceId;
      joined = true;
    } else if (joinedDeviceId === null) {
      deviceId = session.device_id || null;
      joined = false;
    } else {
      deviceId = session.device_id || (previous ? previous.deviceId : null);
      joined = previous ? previous.joined : false;
    }
    current = {
      accountName: session.account_name,
      displayName: session.display_name || session.account_name,
      troll: Boolean(session.troll),
      accessToken: session.access_token,
      refreshToken: session.refresh_token,
      familyId: session.family_id,
      deviceId,
      joined,
      accessExpiresAtMs: session.access_expires_at_ms,
      refreshExpiresAtMs: session.refresh_expires_at_ms,
    };
    await storeSecret(SESSION_SECRET_NAME, current.refreshToken);
    await storeSecret(ACCOUNT_SECRET_NAME, current.accountName);
    if (current.deviceId) await storeSecret(DEVICE_ID_SECRET_NAME, current.deviceId);
    publish();
    return publicMember();
  }

  function publicMember() {
    return current
      ? { accountName: current.accountName, familyId: current.familyId, deviceId: current.deviceId, joined: current.joined, ageBand: current.ageBand || "adult", ...troll_marks() }
      : null;
  }

  function dropSession() {
    current = null;
    publish();
  }

  /** Silent refresh: challenge, sign the nonce with this
   *  computer's device key, rotate. Only a joined device can
   *  do this — the session family must ride this computer's
   *  key. Answers the renewed member, or null when renewal is
   *  not possible (no stored token, no device key, or the
   *  Core refused — a revoked device's refresh is refused). */
  async function refresh() {
    if (refreshInFlight) return refreshInFlight;
    refreshInFlight = (async () => {
      try {
        if (!deviceSignNonce) return null;
        const refreshToken = current ? current.refreshToken : (secretLookup ? await secretLookup(SESSION_SECRET_NAME).catch(() => null) : null);
        if (!refreshToken) return null;
        const challenge = await request("POST", "/api/v1/accounts/refresh/challenge", { refresh_token: refreshToken }, null);
        const signature = await deviceSignNonce(challenge.nonce);
        const session = await request("POST", "/api/v1/accounts/refresh", {
          refresh_token: refreshToken,
          nonce: challenge.nonce,
          signature,
        }, null);
        const storedDeviceId = secretLookup ? await secretLookup(DEVICE_ID_SECRET_NAME).catch(() => null) : null;
        return await adopt(session, storedDeviceId || undefined);
      } catch {
        return null;
      } finally {
        refreshInFlight = null;
      }
    })();
    return refreshInFlight;
  }

  /** Refresh when the access token is near its end. */
  async function ensureFresh() {
    if (!current) return null;
    if (current.accessExpiresAtMs && now() < current.accessExpiresAtMs - REFRESH_SKEW_MS) return publicMember();
    return refresh();
  }

  /** One member request with the session's token: renews
   *  before expiry, and on a 401 renews once and retries once. */
  async function authedRequest(method, path, body) {
    if (!current) throw new Error("Sign in first.");
    await ensureFresh();
    if (!current) throw new Error("This sign-in has ended. Sign in again.");
    try {
      return await request(method, path, body || null, current.accessToken);
    } catch (error) {
      if (!/401|not accepted/i.test(String(error && error.message ? error.message : error))) throw error;
      const renewed = await refresh();
      if (!renewed || !current) throw error;
      return request(method, path, body || null, current.accessToken);
    }
  }

  /** Who the Core says this is: the name to show, and whether
   *  the account is still a troll. */
  function learn(me) {
    current.accountName = me.account_name || current.accountName;
    current.displayName = me.display_name || current.accountName;
    current.troll = Boolean(me.troll);
    current.ageBand = me.age_band || "adult";
  }

  return {
    member: publicMember,
    accessToken: () => (current ? current.accessToken : null),
    /** True when this session rides this computer's own joined device key. */
    isJoinedDevice: () => !!(current && current.joined),
    refresh,
    ensureFresh,
    authedRequest,

    async login(username, password) {
      const session = await request("POST", "/api/v1/accounts/login", {
        username: String(username || "").trim(),
        password: String(password || ""),
      }, null);
      // A password session rides the member's first device, not
      // this computer's key: it is not a joined-device session.
      await adopt(session, null);
      return publicMember();
    },

    /** First activation, step 1: the name and the one-time code
     *  become a ticket that lives fifteen minutes. The code is
     *  consumed by this call. */
    async beginActivation(username, code) {
      const answer = await request("POST", "/api/v1/accounts/activate", {
        username: String(username || "").trim(),
        code: String(code || "").trim(),
      }, null);
      pendingActivation = {
        accountName: answer.account_name,
        ticket: answer.ticket,
        expiresAtMs: answer.ticket_expires_at_ms,
      };
      return { accountName: pendingActivation.accountName, expiresAtMs: pendingActivation.expiresAtMs };
    },

    /** Milliseconds the standing ticket still lives (0 when none). */
    activationTicketLeftMs() {
      return pendingActivation ? Math.max(0, pendingActivation.expiresAtMs - now()) : 0;
    },

    cancelActivation() {
      pendingActivation = null;
    },

    /** First activation, step 2: password, backup email, this
     *  computer's own device key, and the optional sealed note
     *  (claim). The session that comes back rides THIS computer's
     *  key, so it is adopted as a joined device through the same
     *  adopt() path login uses. A failed step 2 keeps the ticket
     *  so the caller can retry while it lives. */
    async completeActivation({ password, backupEmail, claim }) {
      if (!pendingActivation) throw new Error("This activation has no ticket. Start over with your name and code.");
      if (!devicePublicKey) throw new Error("This computer cannot hold a device key here, so it cannot activate an account.");
      const devicePubkey = await devicePublicKey();
      const body = {
        ticket: pendingActivation.ticket,
        password: String(password || ""),
        backup_email: String(backupEmail || "").trim(),
        device_pubkey: devicePubkey,
      };
      const note = String(claim || "").trim();
      if (note) body.claim = note;
      const session = await request("POST", "/api/v1/accounts/activate/complete", body, null);
      pendingActivation = null;
      await adopt(session, session.device_id || null);
      return publicMember();
    },

    /** Join this computer: make (or reuse) this computer's
     *  device key, open a join at the door, and answer the code
     *  to show big. Poll with pollJoin() until it lands. */
    async startJoin() {
      if (!devicePublicKey) throw new Error("This computer cannot hold a device key here, so it cannot join. Sign in with your name and word instead.");
      const publicKey = await devicePublicKey();
      let name = "This computer";
      if (deviceName) { try { name = (await deviceName()) || name; } catch { /* the plain fallback stands */ } }
      const created = await request("POST", "/api/v1/door/device-join", {
        device_pubkey: publicKey,
        class: "desktop",
        name,
      }, null);
      pendingJoin = {
        joinId: created.join_id,
        userCode: created.user_code,
        pollSecret: created.poll_secret,
        expiresAtMs: created.expires_at_ms,
      };
      return { userCode: pendingJoin.userCode, expiresAtMs: pendingJoin.expiresAtMs };
    },

    /** Ask how the standing join stands. On approval the
     *  delivered session is adopted (exactly once — the Core
     *  wipes it after this delivery) and this computer stands
     *  as a joined device. */
    async pollJoin() {
      if (!pendingJoin) return { status: "none" };
      const outcome = await request("POST", "/api/v1/door/device-join/poll", {
        join_id: pendingJoin.joinId,
        poll_secret: pendingJoin.pollSecret,
      }, null);
      if (outcome.status === "approved" && outcome.access_token) {
        const join = pendingJoin;
        pendingJoin = null;
        await adopt({
          account_name: outcome.account_name,
          access_token: outcome.access_token,
          refresh_token: outcome.refresh_token,
          family_id: outcome.family_id,
          access_expires_at_ms: outcome.access_expires_at_ms,
          refresh_expires_at_ms: outcome.refresh_expires_at_ms,
        }, outcome.device_id || undefined);
        void join;
        return { status: "approved", member: publicMember() };
      }
      if (outcome.status === "denied" || outcome.status === "expired") pendingJoin = null;
      return { status: outcome.status };
    },

    cancelJoin() {
      pendingJoin = null;
    },

    /** The joins waiting for this house's word — shown in the
     *  account dialog when this computer is itself a joined
     *  device that can grant them. */
    async pendingJoins() {
      const answer = await authedRequest("GET", "/api/v1/accounts/devices/pending", null);
      return answer.pending || [];
    },

    /** Grant a waiting join: sign the join with this
     *  computer's device key; the Core verifies the signature
     *  against this device's registered key. */
    async approveJoin(join) {
      if (!deviceSignJoin) throw new Error("This computer holds no device key, so it cannot approve a join.");
      const signature = await deviceSignJoin({
        joinId: join.join_id,
        devicePubkey: join.device_pubkey,
        userCode: join.user_code,
      });
      return authedRequest("POST", "/api/v1/accounts/devices/approve", {
        user_code: join.user_code,
        signature,
      });
    },

    /** Refuse a waiting join by its code. */
    async denyJoin(join) {
      return authedRequest("POST", "/api/v1/accounts/devices/deny", { user_code: join.user_code });
    },

    /** Restore after a restart: a joined computer renews its
     *  stored session silently with its device key — no
     *  password. Anything else honestly reports signed out. */
    async restore() {
      if (current) {
        try {
          const me = await authedRequest("GET", "/api/v1/accounts/me", null);
          learn(me);
          publish();
          return publicMember();
        } catch {
          dropSession();
          return null;
        }
      }
      const renewed = await refresh();
      if (!renewed) return null;
      try {
        const me = await authedRequest("GET", "/api/v1/accounts/me", null);
        learn(me);
        publish();
        return publicMember();
      } catch {
        dropSession();
        return null;
      }
    },

    /** No account on this computer: walk in as its troll. A
     *  computer that remembers a member stays signed out, and
     *  the Core refuses a key whose account was saved. Quiet on
     *  every failure: the app works without it. */
    async enterTroll() {
      if (current) return publicMember();
      if (!devicePublicKey || !deviceSignNonce) return null;
      try {
        const remembered = secretLookup ? await secretLookup(ACCOUNT_SECRET_NAME).catch(() => null) : null;
        if (remembered && !String(remembered).startsWith("troll:")) return null;
        const publicKey = await devicePublicKey();
        const challenge = await request("POST", "/api/v1/accounts/troll/challenge", { device_pubkey: publicKey }, null);
        const signature = await deviceSignNonce(challenge.nonce);
        const session = await request("POST", "/api/v1/accounts/troll", {
          device_pubkey: publicKey,
          nonce: challenge.nonce,
          signature,
        }, null);
        if (current) return publicMember();
        return await adopt(session, session.device_id || null);
      } catch {
        return null;
      }
    },

    /** Save the troll: a name and a password, nothing else. The
     *  session and everything in the rooms carry straight on. */
    async saveTroll({ name, password }) {
      const answer = await authedRequest("POST", "/api/v1/accounts/troll/save", {
        name: String(name || "").trim(),
        password: String(password || ""),
      });
      current.troll = false;
      current.displayName = answer.display_name || current.displayName;
      publish();
      return publicMember();
    },

    async me() {
      if (!current) return null;
      return authedRequest("GET", "/api/v1/accounts/me", null);
    },

    async logout() {
      const refreshToken = current ? current.refreshToken : null;
      dropSession();
      pendingJoin = null;
      pendingActivation = null;
      await clearSecret(SESSION_SECRET_NAME);
      await clearSecret(DEVICE_ID_SECRET_NAME);
      await clearSecret(ACCOUNT_SECRET_NAME);
      if (refreshToken) {
        try { await request("POST", "/api/v1/accounts/logout", { refresh_token: refreshToken }, null); } catch { /* the secret is already cleared */ }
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
  window.MacksieSession = { createSession, SESSION_SECRET_NAME, DEVICE_ID_SECRET_NAME };
}
if (typeof module !== "undefined" && module.exports) {
  module.exports = { createSession, SESSION_SECRET_NAME, DEVICE_ID_SECRET_NAME };
}
