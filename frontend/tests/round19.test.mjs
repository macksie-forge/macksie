import test from "node:test"; import assert from "node:assert/strict"; import fs from "node:fs";
const src = (p) => fs.readFileSync(new URL("../src/" + p, import.meta.url), "utf8");
const COUNTS = [
  ["pages/ChroniclePage.jsx", /\{events\?\.length \?\? "Unknown"\} records/],
  ["pages/SentinelPage.jsx", /\{items\?\.length \?\? "Unknown"\} total/],
  ["pages/SanctuaryPage.jsx", /\{snapshot\?\.posts\.length \?\? "Unknown"\} posts/],
  ["pages/IvyPage.jsx", /\{videos\?\.length \?\? "Unknown"\} items/],
];
for (const [file, re] of COUNTS) {
  test(`round 19: ${file} shows "Unknown", never a bare ellipsis, for a count that is not loaded`, () => {
    const s = src(file);
    assert.match(s, re);
    assert.doesNotMatch(s, /\?\? "…"/);
  });
}
test("round 19: no page uses a bare ellipsis as a count placeholder", () => {
  for (const f of fs.readdirSync(new URL("../src/pages/", import.meta.url))) {
    assert.doesNotMatch(src("pages/" + f), /length \?\? ["']…["']/, f);
  }
});
test("round 19: Patronage update form placeholders do not clip at phone width", () => {
  const c = src("styles/PatronagePage.css");
  assert.match(c, /\.patronage-page input \{ text-overflow: ellipsis; \}/);
  assert.match(c, /@media \(max-width: 600px\) \{ \.patronage-update-form textarea \{ min-height: 7\.5rem; \} \}/);
});
test("round 19: Vault sharing heading icon sits at the top of the heading at phone width", () => {
  const c = src("styles/VaultPage.css");
  assert.match(c, /@media \(max-width: 600px\) \{[^@]*\.vault-heading \{ align-items: flex-start;[^}]*\}\s*\.vault-heading > svg \{ flex: none;[^}]*margin-top: 4px;[^}]*\}/);
});
test("round 19: new CSS adds no hex colours", () => {
  for (const f of ["styles/PatronagePage.css", "styles/VaultPage.css"]) {
    const tail = src(f).split("/* round 19")[1];
    assert.doesNotMatch(tail, /#[0-9a-fA-F]{3,6}\b/);
  }
});
