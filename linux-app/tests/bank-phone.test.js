"use strict";
const assert = require("node:assert/strict");
const { test } = require("node:test");
const Faces = require("../dist/faces.js");
const Qr = require("../dist/qr.js");

/* Run 14 lane D — the Bank face, the tip line, the Phone section,
 * and the vendored QR encoder. The QR reference matrix below was
 * produced by the independent segno encoder (error level M, byte
 * mode, mask 3) for the test address; this encoder must reproduce
 * it module for module. The address is a published test vector
 * (the BIP-173 example), not anyone's wallet. */

const TEST_ADDRESS = "bc1qxy2kgdygjrsqtzq2n0yrf2493p83kkfjhx0wlh";
const TEST_URI = `bitcoin:${TEST_ADDRESS}`;
const SEGNO_MASK3_ROWS = [
    "111111101001101000011011001111111",
    "100000101010001001001001001000001",
    "101110100000011100100010001011101",
    "101110101010100000110011101011101",
    "101110100010100011100110101011101",
    "100000100110010111000010001000001",
    "111111101010101010101010101111111",
    "000000001111101111010010000000000",
    "101101110010001111100111101001011",
    "010111001111111011011011011100011",
    "011000110010110000100001100010001",
    "010111010100100111001010010101011",
    "110001111111101110000000100011010",
    "001101001010101001001010110001000",
    "010000110000000001010110011010100",
    "100111000111010100000101001100101",
    "111001101110000010101111111010101",
    "010111001100010110101011111111011",
    "010100110111101110101100000000110",
    "100111011010010001101001010010000",
    "011101101111101010000100000100110",
    "101101000001001110000011001001101",
    "001001111100000101001101101111011",
    "010100001001110100110001011010011",
    "101000111100011011011011111111000",
    "000000001010000110110000100011010",
    "111111101011101011110101101011100",
    "100000101111110001101110100011110",
    "101110100011101111101111111111100",
    "101110101011110010001011100000101",
    "101110101001110110000010101001100",
    "100000100110010001000011100111001",
    "111111101111011001100101001101100"
];

test("bank: a set address renders in words, with the BIP-21 uri", () => {
  const view = Faces.bankView({ address: TEST_ADDRESS, uri: TEST_URI });
  assert.equal(view.state, "set");
  assert.equal(view.address, TEST_ADDRESS);
  assert.equal(view.uri, TEST_URI);
  assert.match(view.words, /Send Bitcoin tips to this address/);
});

test("bank: a missing uri is built from the address", () => {
  const view = Faces.bankView({ address: TEST_ADDRESS, uri: null });
  assert.equal(view.uri, TEST_URI);
});

test("bank: a null address is the honest empty state, in plain words", () => {
  for (const answer of [{ address: null, uri: null }, { address: "", uri: null }, null, {}]) {
    const view = Faces.bankView(answer);
    assert.equal(view.state, "empty");
    assert.equal(view.address, null);
    assert.match(view.words, /No Bitcoin address stands here yet/);
    assert.match(view.words, /founder sets up his wallet/);
  }
});

test("bank: the QR data for a set address matches the reference encoder", () => {
  const encoded = Qr.encodeWithMask(TEST_URI, 3);
  assert.equal(encoded.version, 4);
  assert.equal(encoded.size, SEGNO_MASK3_ROWS.length);
  const rows = encoded.modules.map((row) => row.join(""));
  assert.deepEqual(rows, SEGNO_MASK3_ROWS);
  const svg = Qr.svgPath(TEST_URI);
  assert.ok(svg && svg.path.length > 0, "svg path is drawn");
  assert.equal(svg.size, encoded.size);
});

test("tip line: with an address it names the address; without one it points at the Bank", () => {
  const set = Faces.tipLineView(TEST_ADDRESS);
  assert.equal(set.state, "set");
  assert.match(set.text, new RegExp(TEST_ADDRESS));
  assert.equal(set.href, null);
  for (const empty of [null, "", undefined]) {
    const view = Faces.tipLineView(empty);
    assert.equal(view.state, "empty");
    assert.equal(view.href, "#/ward/treasury");
    assert.match(view.text, /Tips go through the Bank/);
  }
});

test("phone: none / pending / verified states read in plain words", () => {
  const none = Faces.phoneView({ state: "none", last4: null });
  assert.equal(none.state, "none");
  assert.match(none.words, /No phone number is on your account/);
  const pending = Faces.phoneView({ state: "pending", last4: "0142" });
  assert.equal(pending.state, "pending");
  assert.match(pending.words, /ending 0142/);
  const verified = Faces.phoneView({ state: "verified", last4: "0142" });
  assert.equal(verified.state, "verified");
  assert.match(verified.words, /proved yours/);
});

test("phone: a not-configured refusal is the honest off state", () => {
  const view = Faces.phoneView(null, new Error("Phone numbers are not switched on yet."));
  assert.equal(view.state, "off");
  assert.match(view.words, /not switched on yet/);
});

test("phone: any other refusal keeps the road's own words", () => {
  const words = "Trolls do not get a phone number.";
  const view = Faces.phoneView(null, new Error(words));
  assert.equal(view.state, "refused");
  assert.equal(view.words, words);
});

test("phone: add / verify / remove requests follow the road contract", () => {
  assert.deepEqual(Faces.phoneAddRequest(" +1 555 010 0142 "), {
    method: "POST", path: "/api/v1/accounts/phone", body: { number: "+1 555 010 0142" },
  });
  assert.deepEqual(Faces.phoneVerifyRequest(" 123456 "), {
    method: "POST", path: "/api/v1/accounts/phone/confirm", body: { code: "123456" },
  });
  assert.deepEqual(Faces.phoneRemoveRequest(), {
    method: "POST", path: "/api/v1/accounts/phone/remove", body: {},
  });
  assert.equal(Faces.BANK_ROAD, "/api/v1/bank/info");
  assert.equal(Faces.PHONE_ROAD, "/api/v1/accounts/phone");
});
