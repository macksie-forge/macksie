import test from "node:test"; import assert from "node:assert/strict"; import fs from "node:fs";
const css = (n) => fs.readFileSync(new URL(`../src/styles/${n}.css`, import.meta.url), "utf8");
const tail = (n, marker) => css(n).split("round 15:")[1] ?? assert.fail(`${n}: round 15 phone rule missing`);
test("round 15 herald: RSS desk and list collapse to one shrinkable column on a phone", () => {
  const t = tail("HeraldPage");
  assert.match(t, /max-width: 760px/);
  assert.match(t, /\.herald-rss-desk \{ grid-template-columns: minmax\(0, 1fr\); \}/);
  assert.match(t, /\.herald-rss-list \{ grid-template-columns: minmax\(0, 1fr\); \}/);
  assert.match(t, /flex-wrap: wrap; min-width: 0/);
});
test("round 15 melee: empty-state column can shrink so its text is not clipped", () => {
  const t = tail("MeleePage");
  assert.match(t, /max-width: 600px/);
  assert.match(t, /\.melee-screen \{ grid-template-columns: minmax\(0, 1fr\); width: 100%; aspect-ratio: auto; \}/);
  assert.match(t, /min-width: 0/);
});
test("round 15 forge: ward rows give the description a real measure", () => {
  assert.match(tail("ForgePage"), /\.forge-app > span \{ flex: 1 1 9rem; \}/);
});
test("round 15 vault sharing: row button wraps under the file name", () => {
  const t = tail("VaultPage");
  assert.match(t, /\.vault-row \{ flex-wrap: wrap; \}/);
  assert.match(t, /\.vault-row > span \{ flex: 1 1 9rem; \}/);
});
