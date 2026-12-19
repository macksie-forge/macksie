import test from "node:test";
import assert from "node:assert/strict";
import {
  buildSetup, fromMaster, fromRecovery, unwrapKey, rawOf, randomBytes, newRecoveryKey,
  sealItem, openItem, totp, generatePassword, generatePhrase, strength, recoveryBytes,
} from "../src/api/vaultCrypto.js";

const LIGHT = { algorithm: "argon2id", memory_kib: 19 * 1024, iterations: 2, parallelism: 1 };

test("a vault opens with its master password or its recovery key, and nothing else", async () => {
  const raw = randomBytes(32);
  const recovery = newRecoveryKey();
  assert.match(recovery, /^([0-9A-Z]{4}-){7}[0-9A-Z]{4}$/);
  const setup = await buildSetup("correct horse battery staple", recovery, raw, LIGHT);
  assert.equal(setup.kdf.algorithm, "argon2id");
  assert.ok(!JSON.stringify(setup).includes("correct horse"), "the password never travels");

  const master = await fromMaster("correct horse battery staple", setup.kdf);
  assert.equal(master.proof, setup.proof, "the same password gives the same proof");
  const key = await unwrapKey(master.wrap, setup.wrapped_by_master);
  assert.deepEqual(await rawOf(key), raw);

  const fromRec = await fromRecovery(recovery.toLowerCase());
  assert.equal(fromRec.proof, setup.recovery_proof);
  assert.deepEqual(await rawOf(await unwrapKey(fromRec.wrap, setup.wrapped_by_recovery)), raw);

  const wrong = await fromMaster("correct horse battery stapler", setup.kdf);
  assert.notEqual(wrong.proof, setup.proof);
  await assert.rejects(unwrapKey(wrong.wrap, setup.wrapped_by_master));
});

test("items seal to their id and cannot be moved or read without the key", async () => {
  const raw = randomBytes(32);
  const setup = await buildSetup("pw pw pw pw pw", newRecoveryKey(), raw, LIGHT);
  const key = await unwrapKey((await fromMaster("pw pw pw pw pw", setup.kdf)).wrap, setup.wrapped_by_master);
  const blob = await sealItem(key, "item-1", { kind: "login", password: "s3cret" });
  assert.ok(!Buffer.from(blob, "base64").toString("latin1").includes("s3cret"));
  assert.deepEqual(await openItem(key, "item-1", blob), { kind: "login", password: "s3cret" });
  await assert.rejects(openItem(key, "item-2", blob), "a blob moved to another id will not open");
  const blob2 = await sealItem(key, "item-1", { kind: "login", password: "s3cret" });
  assert.notEqual(blob, blob2, "a fresh nonce every time");
});

test("one-time codes match RFC 6238", async () => {
  // RFC 6238 SHA-1 secret "12345678901234567890", t=59 -> 94287082 (8 digits)
  const secret = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";
  assert.equal((await totp(secret, 59 * 1000, 30, 8)).code, "94287082");
  assert.equal((await totp(secret, 1111111109 * 1000, 30, 8)).code, "07081804");
  assert.equal((await totp(`otpauth://totp/x?secret=${secret}`, 59 * 1000, 30, 8)).code, "94287082");
});

test("generated passwords use every set, and strength reads sensibly", () => {
  const pw = generatePassword({ length: 24 });
  assert.equal(pw.length, 24);
  assert.match(pw, /[a-z]/); assert.match(pw, /[A-Z]/); assert.match(pw, /[0-9]/); assert.match(pw, /[^a-zA-Z0-9]/);
  assert.notEqual(generatePassword(), generatePassword());
  assert.match(generatePhrase(4), /^[a-z]+(-[a-z]+){3}\d{2}$/);
  assert.equal(strength("password1").word, "Weak");
  assert.equal(strength(pw).word, "Very strong");
  assert.throws(() => recoveryBytes("short"));
});
