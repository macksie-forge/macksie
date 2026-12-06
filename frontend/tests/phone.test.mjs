import test from "node:test";
import assert from "node:assert/strict";
import { PHONE_ROAD, addPhone, fetchPhone, phoneView, removePhone, verifyPhone } from "../src/api/phone.js";

/* The Phone section talks to Core's phone roads; states read in
 * plain words and refusals keep the road's own words. */

function mockInvoke(answer) {
  const calls = [];
  globalThis.window = {
    __TAURI_INTERNALS__: {
      invoke: async (command, args) => {
        calls.push({ command, args });
        if (answer instanceof Error) throw answer;
        return answer;
      },
    },
  };
  return calls;
}

test("phone view: none / pending / verified in plain words", () => {
  assert.match(phoneView({ state: "none", last4: null }).words, /No phone number is on your account/);
  assert.match(phoneView({ state: "pending", last4: "0142" }).words, /ending 0142/);
  assert.match(phoneView({ state: "verified", last4: "0142" }).words, /proved yours/);
});

test("phone view: not-configured refusal is the off state; other refusals keep their words", () => {
  assert.equal(phoneView(null, new Error("Phone is not configured.")).state, "off");
  const troll = phoneView(null, new Error("Trolls do not get a phone number."));
  assert.equal(troll.state, "refused");
  assert.equal(troll.words, "Trolls do not get a phone number.");
});

test("phone roads: get, add, confirm, remove follow the contract", async () => {
  const calls = mockInvoke({ state: "none", last4: null });
  await fetchPhone();
  await addPhone(" 555 010 0142 ");
  await verifyPhone(" 123456 ");
  await removePhone();
  assert.deepEqual(calls.map((call) => [call.args.method || "GET", call.args.path]), [
    ["GET", PHONE_ROAD],
    ["POST", PHONE_ROAD],
    ["POST", `${PHONE_ROAD}/confirm`],
    ["POST", `${PHONE_ROAD}/remove`],
  ]);
  assert.deepEqual(calls[1].args.body, { number: "555 010 0142" });
  assert.deepEqual(calls[2].args.body, { code: "123456" });
});
