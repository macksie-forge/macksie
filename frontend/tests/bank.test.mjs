import test from "node:test";
import assert from "node:assert/strict";
import { BANK_ROAD, bankView, fetchBank, tipLineView } from "../src/api/bank.js";

/* The Bank face reads Core's bank road through the same client as
 * every other room. The test address is the published BIP-173
 * example, not anyone's wallet. */

const TEST_ADDRESS = "bc1qxy2kgdygjrsqtzq2n0yrf2493p83kkfjhx0wlh";

function mockInvoke(answer) {
  const calls = [];
  globalThis.window = {
    __TAURI_INTERNALS__: {
      invoke: async (command, args) => {
        calls.push({ command, args });
        return answer;
      },
    },
  };
  return calls;
}

test("bank view: a set address renders with its uri; a null uri is built", () => {
  const view = bankView({ address: TEST_ADDRESS, uri: `bitcoin:${TEST_ADDRESS}` });
  assert.equal(view.state, "set");
  assert.equal(view.address, TEST_ADDRESS);
  assert.match(view.words, /Send Bitcoin tips to this address/);
  assert.equal(bankView({ address: TEST_ADDRESS, uri: null }).uri, `bitcoin:${TEST_ADDRESS}`);
});

test("bank view: a null address is the honest empty state", () => {
  for (const answer of [{ address: null, uri: null }, null, {}]) {
    const view = bankView(answer);
    assert.equal(view.state, "empty");
    assert.match(view.words, /No Bitcoin address stands here yet/);
  }
});

test("bank road: fetchBank reads /api/v1/bank/bitcoin", async () => {
  const calls = mockInvoke({ address: null, uri: null });
  const view = await fetchBank();
  assert.equal(view.state, "empty");
  assert.deepEqual(calls.map((call) => [call.args.method || "GET", call.args.path]), [["GET", BANK_ROAD]]);
});

test("tip line: address named when set, the Bank when not", () => {
  assert.match(tipLineView(TEST_ADDRESS).text, new RegExp(TEST_ADDRESS));
  const empty = tipLineView(null);
  assert.equal(empty.href, "/treasury");
  assert.match(empty.text, /Tips go through the Bank/);
});
