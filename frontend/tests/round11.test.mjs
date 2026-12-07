import test from "node:test"; import assert from "node:assert/strict"; import fs from "node:fs";
const r = (p) => fs.readFileSync(new URL("../" + p, import.meta.url), "utf8");
const css = () => r("src/styles/GuildPage.css");
test("round 11: guild collapses to two columns before three columns can overflow beside the sidebar", () => {
  const m = css().match(/@media\(max-width:(\d+)px\)\{\.guild-layout\{grid-template-columns:220px minmax\(0,1fr\)\}\.guild-members\{grid-column:1\/-1\}/);
  assert.ok(m, "two-column breakpoint rule present");
  // 3 columns need 245+390+275+22 gap + 2*~48 padding + 204 sidebar ≈ 1232
  assert.ok(+m[1] >= 1240);
});
test("round 11: narrow guild strip items do not shrink, have no rounded notches, and are divided", () => {
  const mob = css().split("@media(max-width:680px)")[1];
  assert.match(mob, /\.guild-list>button\{flex:none;width:175px;min-width:175px;border-radius:0;border-bottom:0;border-right:1px solid var\(--m-line\)\}/);
  assert.match(mob, /\.guild-list>button\.active,\.guild-list>button:hover\{box-shadow:inset 0 -3px var\(--guild-accent\)\}/);
});
import crypto from "node:crypto";
import { encode, svgPath } from "../src/api/qr.js";
test("round 11: qr.js has no new Array(n) and its output is byte-identical to the pre-change encoder", () => {
  assert.ok(!/new Array\(/.test(r("src/api/qr.js")));
  const ins = ["bitcoin:bc1qxy2kgdygjrsqtzq2n0yrf2493p83kkfjhx0wlh", "a", "hello world", "x".repeat(60), "y".repeat(150), "http://192.168.1.40:7331/pair?t=" + "z".repeat(90)];
  const out = ins.map((i) => { const m = encode(i); return JSON.stringify(m) + "|" + svgPath(m); });
  // hash captured from the encoder BEFORE the Array.from rewrite
  assert.equal(crypto.createHash("sha256").update(out.join("\n")).digest("hex"), "f4583f708815d2c81ddd8ea3330e81275bd40fc457d1dcec0ae1bfe1f14c2458");
});
