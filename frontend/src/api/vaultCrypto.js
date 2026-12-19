import { argon2id } from "hash-wasm";

/* The device side of Passwords (docs/PASSWORDS.md). The master password,
 * the master key, the vault key and every secret stay on this device; the
 * house sees a one-way proof, a wrapped key and sealed blobs.
 *
 *   master password --Argon2id(salt, cost)--> master key (32 bytes)
 *   master key --HKDF "wrap"--> wrapping key (AES-256-GCM, never sent)
 *   master key --HKDF "proof"--> unlock proof (sent; the house keeps its SHA-256)
 *   random vault key (32 bytes), wrapped by the wrapping key, and again by
 *   the recovery key (20 random bytes, printed once, same HKDF split)
 *   each item = AES-256-GCM(vault key, fresh 12-byte nonce, aad = item id)
 */

const enc = new TextEncoder();
const dec = new TextDecoder();
const subtle = () => globalThis.crypto.subtle;

export const DEFAULT_KDF = { algorithm: "argon2id", memory_kib: 64 * 1024, iterations: 3, parallelism: 1 };

export function randomBytes(n) {
  const out = new Uint8Array(n);
  globalThis.crypto.getRandomValues(out);
  return out;
}

export function toB64(bytes) {
  let s = "";
  bytes.forEach((b) => { s += String.fromCharCode(b); });
  return btoa(s);
}

export function fromB64(text) {
  const s = atob(text);
  const out = new Uint8Array(s.length);
  for (let i = 0; i < s.length; i += 1) out[i] = s.charCodeAt(i);
  return out;
}

const hex = (bytes) => [...bytes].map((b) => b.toString(16).padStart(2, "0")).join("");

async function split(secretBytes) {
  const base = await subtle().importKey("raw", secretBytes, "HKDF", false, ["deriveKey", "deriveBits"]);
  const salt = enc.encode("macksie-passwords-v1");
  const wrap = await subtle().deriveKey(
    { name: "HKDF", hash: "SHA-256", salt, info: enc.encode("wrap") },
    base, { name: "AES-GCM", length: 256 }, false, ["encrypt", "decrypt"],
  );
  const proofBits = await subtle().deriveBits({ name: "HKDF", hash: "SHA-256", salt, info: enc.encode("proof") }, base, 256);
  return { wrap, proof: hex(new Uint8Array(proofBits)) };
}

export async function fromMaster(password, kdf) {
  const master = await argon2id({
    password: password.normalize("NFKC"),
    salt: fromB64(kdf.salt),
    parallelism: kdf.parallelism,
    iterations: kdf.iterations,
    memorySize: kdf.memory_kib,
    hashLength: 32,
    outputType: "binary",
  });
  return split(master);
}

/* A recovery key: 20 random bytes as 8 groups of 4 letters and digits
 * (Crockford base32: no I, L, O, U). */
const B32 = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";
export function newRecoveryKey() {
  const bytes = randomBytes(20);
  let bits = "";
  bytes.forEach((b) => { bits += b.toString(2).padStart(8, "0"); });
  let out = "";
  for (let i = 0; i < 160; i += 5) out += B32[parseInt(bits.slice(i, i + 5), 2)];
  return out.match(/.{4}/g).join("-");
}

export function recoveryBytes(text) {
  const clean = text.toUpperCase().replace(/[^0-9A-Z]/g, "").replace(/O/g, "0").replace(/[IL]/g, "1");
  if (clean.length !== 32) throw new Error("A recovery key has 32 letters and digits.");
  let bits = "";
  for (const ch of clean) {
    const v = B32.indexOf(ch);
    if (v < 0) throw new Error("That recovery key has a letter that does not belong.");
    bits += v.toString(2).padStart(5, "0");
  }
  const out = new Uint8Array(20);
  for (let i = 0; i < 20; i += 1) out[i] = parseInt(bits.slice(i * 8, i * 8 + 8), 2);
  return out;
}

export async function fromRecovery(text) {
  return split(recoveryBytes(text));
}

async function sealBytes(key, plain, aad) {
  const iv = randomBytes(12);
  const ct = new Uint8Array(await subtle().encrypt({ name: "AES-GCM", iv, additionalData: enc.encode(aad) }, key, plain));
  const out = new Uint8Array(12 + ct.length);
  out.set(iv); out.set(ct, 12);
  return toB64(out);
}

async function openBytes(key, blob, aad) {
  const all = fromB64(blob);
  return new Uint8Array(await subtle().decrypt({ name: "AES-GCM", iv: all.slice(0, 12), additionalData: enc.encode(aad) }, key, all.slice(12)));
}

export async function wrapKey(wrapping, rawVaultKey) {
  return sealBytes(wrapping, rawVaultKey, "vault-key");
}

export async function unwrapKey(wrapping, wrapped) {
  const raw = await openBytes(wrapping, wrapped, "vault-key");
  return subtle().importKey("raw", raw, { name: "AES-GCM" }, true, ["encrypt", "decrypt"]);
}

export async function rawOf(vaultKey) {
  return new Uint8Array(await subtle().exportKey("raw", vaultKey));
}

/* Everything a fresh vault (or a new master password) sends to the house. */
export async function buildSetup(password, recoveryText, rawVaultKey, kdfBase = DEFAULT_KDF) {
  const kdf = { ...kdfBase, salt: toB64(randomBytes(16)) };
  const master = await fromMaster(password, kdf);
  const recovery = await fromRecovery(recoveryText);
  return {
    kdf,
    proof: master.proof,
    wrapped_by_master: await wrapKey(master.wrap, rawVaultKey),
    wrapped_by_recovery: await wrapKey(recovery.wrap, rawVaultKey),
    recovery_proof: recovery.proof,
  };
}

export async function sealItem(vaultKey, id, item) {
  return sealBytes(vaultKey, enc.encode(JSON.stringify(item)), id);
}

export async function openItem(vaultKey, id, blob) {
  return JSON.parse(dec.decode(await openBytes(vaultKey, blob, id)));
}

/* One-time codes (RFC 6238, the authenticator-app kind). */
function base32Bytes(secret) {
  const A = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
  const clean = secret.toUpperCase().replace(/[\s=-]/g, "");
  let bits = "";
  for (const ch of clean) {
    const v = A.indexOf(ch);
    if (v < 0) throw new Error("That is not an authenticator secret.");
    bits += v.toString(2).padStart(5, "0");
  }
  const out = new Uint8Array(Math.floor(bits.length / 8));
  for (let i = 0; i < out.length; i += 1) out[i] = parseInt(bits.slice(i * 8, i * 8 + 8), 2);
  return out;
}

export async function totp(secret, at = Date.now(), step = 30, digits = 6) {
  let text = secret.trim();
  if (text.startsWith("otpauth://")) text = new URL(text).searchParams.get("secret") || "";
  const key = await subtle().importKey("raw", base32Bytes(text), { name: "HMAC", hash: "SHA-1" }, false, ["sign"]);
  const counter = Math.floor(at / 1000 / step);
  const msg = new Uint8Array(8);
  let c = counter;
  for (let i = 7; i >= 0; i -= 1) { msg[i] = c & 0xff; c = Math.floor(c / 256); }
  const mac = new Uint8Array(await subtle().sign("HMAC", key, msg));
  const offset = mac[mac.length - 1] & 0x0f;
  const bin = ((mac[offset] & 0x7f) << 24) | (mac[offset + 1] << 16) | (mac[offset + 2] << 8) | mac[offset + 3];
  return { code: String(bin % 10 ** digits).padStart(digits, "0"), left: step - (Math.floor(at / 1000) % step) };
}

/* Fair random picks (no modulo bias). */
function pick(n) {
  const limit = Math.floor(0x100000000 / n) * n;
  for (;;) {
    const v = new Uint32Array(1);
    globalThis.crypto.getRandomValues(v);
    if (v[0] < limit) return v[0] % n;
  }
}

export function generatePassword({ length = 20, upper = true, lower = true, digits = true, symbols = true } = {}) {
  const sets = [];
  if (lower) sets.push("abcdefghijkmnopqrstuvwxyz");
  if (upper) sets.push("ABCDEFGHJKLMNPQRSTUVWXYZ");
  if (digits) sets.push("23456789");
  if (symbols) sets.push("!@#$%^&*-_=+?");
  if (!sets.length) sets.push("abcdefghijkmnopqrstuvwxyz");
  const all = sets.join("");
  const chars = sets.map((set) => set[pick(set.length)]);
  while (chars.length < length) chars.push(all[pick(all.length)]);
  for (let i = chars.length - 1; i > 0; i -= 1) { const j = pick(i + 1); [chars[i], chars[j]] = [chars[j], chars[i]]; }
  return chars.slice(0, length).join("");
}

const SYLLABLES = "ba be bi bo bu da de di do du fa fe fi fo ga ge go ka ke ki ko ku la le li lo lu ma me mi mo mu na ne ni no nu pa pe pi po ra re ri ro ru sa se si so su ta te ti to tu va ve vi vo wa we za ze zo".split(" ");
export function generatePhrase(words = 5) {
  const out = [];
  for (let i = 0; i < words; i += 1) {
    const n = 2 + pick(2);
    let w = "";
    for (let j = 0; j < n; j += 1) w += SYLLABLES[pick(SYLLABLES.length)];
    out.push(w);
  }
  return `${out.join("-")}${pick(90) + 10}`;
}

/* A plain strength estimate: bits from length and alphabet, cut hard for
 * repeats and common words. Good enough to say weak / fair / strong. */
const COMMON = ["password", "123456", "qwerty", "letmein", "welcome", "admin", "iloveyou", "monkey", "dragon", "macksie"];
export function strength(pw) {
  if (!pw) return { bits: 0, word: "Empty" };
  let pool = 0;
  if (/[a-z]/.test(pw)) pool += 26;
  if (/[A-Z]/.test(pw)) pool += 26;
  if (/[0-9]/.test(pw)) pool += 10;
  if (/[^a-zA-Z0-9]/.test(pw)) pool += 20;
  let bits = pw.length * Math.log2(Math.max(pool, 2));
  if (/(.)\1{2,}/.test(pw)) bits *= 0.7;
  if (COMMON.some((w) => pw.toLowerCase().includes(w))) bits = Math.min(bits, 20);
  const word = bits < 40 ? "Weak" : bits < 64 ? "Fair" : bits < 90 ? "Strong" : "Very strong";
  return { bits: Math.round(bits), word };
}
