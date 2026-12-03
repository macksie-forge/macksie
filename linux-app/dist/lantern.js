"use strict";

/**
 * Lantern — the built-in browser's pure heart (Run #3, Lane 4).
 *
 * Audit note (2026-12-03): no Lantern existed in code before this
 * file. The name lived only in the Charter ("The Lantern in Hard
 * Places"), in the entrance door-game's ward names (Hearth /
 * Lantern / Bridge), and as a fictional Forge item ("Pocket
 * Lantern"). This module is the first Lantern code, and the face
 * in app.js (route #/lantern) is its first room.
 *
 * THE RANKING (founder canon, settled — do not relitigate).
 * Opening a link tries, in this order:
 *   1. a native app window first;
 *   2. remote-browser streaming, only when the member opted in;
 *   3. an allowed iframe, when the page allows framing;
 *   4. the public-pages proxy, only for public logged-out pages.
 * A signed-in-looking page is NEVER proxied, silently or
 * otherwise: the proxy step is removed from its plan entirely.
 *
 * SEARCH. Lantern's default search is Macksie's own search — the
 * audit found no web crawler or web index anywhere in the trees.
 * What exists and is wired is (a) the desktop's unifiedSearch
 * (modules, apps, people, files — the #/search face) and (b) the
 * Core's Commons directory index behind /api/v1/directory/search.
 * Words typed into Lantern go to that search. Inside Tor mode,
 * words go to Ahmia (ahmia.fi), the onion search provider.
 *
 * TOR. Tor mode is an explicit, per-window, opt-in choice. Its
 * context is separate and carries NO Macksie sign-in: Macksie
 * addresses refuse Tor mode outright, and .onion addresses open
 * ONLY inside Tor mode. NO FAKE TOR: no tor program and no Arti
 * crate exists on the build machine or in the tree (checked
 * 2026-12-03), so the transport is a named gap — TOR_HONESTY is
 * the exact words the face shows, and a Tor window never silently
 * falls back to a direct connection.
 */

const TOR_HONESTY = "Tor mode is on for this window. This window is separate and signed out — it carries no Macksie sign-in. Honest limit: no Tor program is installed on this computer yet, so .onion addresses are recognised and held for Tor, but nothing here travels the Tor network until a Tor transport is installed. This window will not quietly use a direct connection instead.";

/** Hosts that are Macksie itself: its pages are the member's own
 *  signed-in world, so they never travel over Tor or a proxy. */
function isMacksieHost(host) {
  const h = String(host || "").toLowerCase();
  return h === "macksie.com" || h.endsWith(".macksie.com");
}

function isOnionHost(host) {
  return String(host || "").toLowerCase().endsWith(".onion");
}

function parseUrl(raw) {
  try {
    return new URL(raw);
  } catch {
    return null;
  }
}

/** Does this address look like a signed-in / authenticated page?
 *  Heuristic and deliberately cautious: auth-shaped paths or
 *  credential-shaped query keys. When in doubt it answers true,
 *  which only ever REMOVES the proxy road — the safe direction. */
function looksAuthenticated(url) {
  const u = typeof url === "string" ? parseUrl(url) : url;
  if (!u) return true;
  const path = u.pathname.toLowerCase();
  if (/\/(login|log-in|signin|sign-in|signup|sign-up|account|oauth|auth|session|sso)(\/|$)/.test(path)) return true;
  const keys = [...u.searchParams.keys()].map((k) => k.toLowerCase());
  return keys.some((k) => ["token", "access_token", "session", "sessionid", "auth", "code", "api_key", "apikey", "password"].includes(k));
}

/** What the member typed: an in-app door, an address, or words
 *  to search for. Bare words are a search; anything host-shaped
 *  is an address. */
function normalizeInput(raw) {
  const text = String(raw || "").trim();
  if (!text) return { kind: "empty" };
  if (text.startsWith("#/")) return { kind: "route", route: text };
  if (/^https?:\/\//i.test(text) || /\.onion($|\/)/i.test(text)) {
    return { kind: "url", url: text };
  }
  if (!/\s/.test(text) && /^[^\s]+\.[a-z]{2,}([/?#]\S*)?$/i.test(text)) {
    return { kind: "url", url: `https://${text}` };
  }
  return { kind: "search", query: text };
}

/** Ahmia — the onion search provider offered inside Tor mode. */
function ahmiaSearchUrl(query) {
  return `https://ahmia.fi/search/?q=${encodeURIComponent(String(query || ""))}`;
}

/** The Tor window's context. Separate by construction: it is a
 *  description the face enforces — no Macksie sign-in, no shared
 *  cookies — and Macksie addresses are refused into it. */
function torContext() {
  return {
    name: "tor",
    separate: true,
    carriesMacksieAuth: false,
    cookiesPersist: false,
    label: "Tor window — separate and signed out",
    honesty: TOR_HONESTY,
  };
}

/**
 * Plan how Lantern opens what the member typed. The plan lists
 * every road in the canon's order; `chosen` is the first road.
 * opts: { torMode, remoteOptIn, iframeAllowed } — iframeAllowed
 * is true only when the page is known to allow framing.
 */
function planOpen(raw, opts = {}) {
  const torMode = !!opts.torMode;
  const input = normalizeInput(raw);
  if (input.kind === "empty") {
    return { input, steps: [], chosen: null, refused: "Type an address, or words to search for." };
  }
  if (input.kind === "route") {
    return { input, steps: [{ how: "in-app-route", label: "Open inside Macksie", route: input.route }], chosen: "in-app-route", refused: null };
  }
  if (input.kind === "search") {
    if (torMode) {
      const url = ahmiaSearchUrl(input.query);
      return { input, steps: [{ how: "ahmia", label: "Search Ahmia (onion search)", url }], chosen: "ahmia", refused: null, note: TOR_HONESTY };
    }
    return {
      input,
      steps: [{ how: "macksie-search", label: "Search Macksie — spaces, apps, people, files and the Commons directory", route: "#/search", query: input.query }],
      chosen: "macksie-search",
      refused: null,
    };
  }

  const url = input.url;
  const u = parseUrl(url);
  if (!u) {
    return { input, steps: [], chosen: null, refused: "That address could not be read. Check it and try again." };
  }

  // Macksie itself: never over Tor, never through a proxy.
  if (isMacksieHost(u.hostname)) {
    return {
      input,
      steps: [{ how: "native-window", label: "Open in its own window (your normal signed-in window)", url }],
      chosen: "native-window",
      refused: null,
      note: torMode ? "Macksie addresses never travel over Tor. This opens in your normal signed-in window, outside the Tor window." : null,
    };
  }

  // .onion: Tor mode only, and the transport gap is named.
  if (isOnionHost(u.hostname)) {
    if (!torMode) {
      return { input, steps: [], chosen: null, refused: "That is a .onion address. It opens only in Tor mode — turn Tor mode on for this window first." };
    }
    return {
      input,
      steps: [{ how: "tor-onion", label: "Open the .onion address in this Tor window", url }],
      chosen: "tor-onion",
      refused: null,
      note: TOR_HONESTY,
      transport: "missing",
    };
  }

  // Inside a Tor window, a clearnet address may not fall back to
  // a direct connection — that would be fake Tor. It is held,
  // in words, until a transport exists.
  if (torMode) {
    return {
      input,
      steps: [{ how: "tor-clearnet", label: "Open in this Tor window", url }],
      chosen: "tor-clearnet",
      refused: null,
      note: TOR_HONESTY,
      transport: "missing",
    };
  }

  // The canon ranking, in order.
  const steps = [{ how: "native-window", label: "Open in its own window", url }];
  if (opts.remoteOptIn) {
    steps.push({ how: "remote-stream", label: "Open as a streamed remote browser (you turned this on)", url });
  }
  if (opts.iframeAllowed === true) {
    steps.push({ how: "iframe", label: "Show here, inside Lantern", url });
  }
  const authenticated = looksAuthenticated(u);
  if (!authenticated) {
    steps.push({ how: "proxy", label: "Open through the public-pages proxy", url, available: false, whyUnavailable: "The public-pages proxy is not built into the Core yet — this road is named in the ranking, not open yet." });
  }
  return {
    input,
    steps,
    chosen: "native-window",
    refused: null,
    note: authenticated ? "This looks like a signed-in page, so the public-pages proxy is not offered for it — a signed-in session is never proxied." : null,
  };
}

const LanternLib = { TOR_HONESTY, isMacksieHost, isOnionHost, looksAuthenticated, normalizeInput, ahmiaSearchUrl, torContext, planOpen };

if (typeof window !== "undefined") {
  window.LanternLib = LanternLib;
}
if (typeof module !== "undefined" && module.exports) {
  module.exports = LanternLib;
}
