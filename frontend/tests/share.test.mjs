import test from "node:test";
import assert from "node:assert/strict";
import { SHARE_KEY, shareItem, shareToPlaza, takePendingShare } from "../src/share.js";

function fakeWindow({ framed = false, search = "" } = {}) {
  const store = new Map();
  const win = {
    sessionStorage: { getItem: (k) => store.get(k) ?? null, setItem: (k, v) => store.set(k, v), removeItem: (k) => store.delete(k) },
    location: { href: "", search, hash: "" },
  };
  win.top = framed ? { location: { hash: "" } } : win;
  return win;
}

test("share: a framed room hands the thing over and opens the Plaza in the shell", () => {
  const win = fakeWindow({ framed: true });
  assert.equal(shareToPlaza({ kind: "story", url: "https://x.test/a", title: "A" }, win), true);
  assert.equal(win.top.location.hash, "#/ward/plaza");
  assert.deepEqual(takePendingShare(win), { kind: "story", url: "https://x.test/a", title: "A", image: "", note: "" });
  assert.equal(takePendingShare(win), null, "taken once");
  assert.equal(win.sessionStorage.getItem(SHARE_KEY), null);
});

test("share: the website carries the thing in the Plaza's address", () => {
  const win = fakeWindow();
  shareToPlaza({ kind: "track", url: "https://x.test/s", title: "Song" }, win);
  assert.match(win.location.href, /^\/plaza\?share_url=https%3A%2F%2Fx\.test%2Fs/);
  const landed = fakeWindow({ search: new URL(win.location.href, "https://m.test").search });
  assert.equal(takePendingShare(landed).kind, "track");
});

test("share: unknown kinds become links and nothing without an address is shared", () => {
  assert.equal(shareItem({ kind: "exe", url: "https://x" }).kind, "link");
  assert.equal(shareItem({ title: "no url" }), null);
});
