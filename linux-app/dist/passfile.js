/* Macksie pass — reads the .macksie-pass file or the link form.
 * A pass holds a secret, so nothing here logs it, keeps it, or
 * repeats it in an error. Anything odd is refused whole. */
"use strict";

const PASS_MAX_BYTES = 4096;
const PASS_LINK_PREFIXES = ["macksie://pass#", "https://macksie.com/pass#"];
const PASS_NOT_READ = "That is not a Macksie pass.";

function passDecodeLink(text) {
  const prefix = PASS_LINK_PREFIXES.find((start) => text.startsWith(start));
  if (!prefix) return text;
  const body = text.slice(prefix.length).replace(/-/g, "+").replace(/_/g, "/");
  const raw = atob(body + "=".repeat((4 - (body.length % 4)) % 4));
  return new TextDecoder().decode(Uint8Array.from(raw, (c) => c.charCodeAt(0)));
}

function parsePass(input, nowMs) {
  let data;
  try {
    const text = String(input == null ? "" : input).trim();
    if (!text || text.length > PASS_MAX_BYTES * 2) throw new Error();
    data = JSON.parse(passDecodeLink(text));
  } catch {
    throw new Error(PASS_NOT_READ);
  }
  const good = data && typeof data === "object" && data.v === 1
    && typeof data.seat === "string" && /^[^\s<>"'&]{1,64}$/.test(data.seat)
    && typeof data.secret === "string" && /^[A-Za-z0-9_-]{20,128}$/.test(data.secret)
    && Number.isFinite(data.expires);
  if (!good) throw new Error(PASS_NOT_READ);
  if (data.expires * 1000 <= (nowMs == null ? Date.now() : nowMs)) {
    throw new Error("This pass is out of date. Ask for a new one.");
  }
  return { seat: data.seat, secret: data.secret, expiresAtMs: data.expires * 1000 };
}

if (typeof window !== "undefined") window.MacksiePass = { parsePass, PASS_MAX_BYTES };
if (typeof module !== "undefined" && module.exports) module.exports = { parsePass, PASS_MAX_BYTES };
