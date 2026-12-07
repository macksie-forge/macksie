import test from "node:test"; import assert from "node:assert/strict"; import fs from "node:fs";
const css = (n) => fs.readFileSync(new URL("../src/styles/" + n, import.meta.url), "utf8");
test("round 16: guild notice icon cannot be squashed to a dot when the message wraps", () => {
  assert.match(css("GuildPage.css"), /\.guild-notice\s*>\s*svg\s*\{\s*flex:\s*none\s*\}/);
  assert.match(css("GuildPage.css"), /\.guild-notice\s*\{\s*padding-top:\s*8px;\s*padding-bottom:\s*8px\s*\}/);
});
test("round 16: portrait boundary-note icon keeps its size", () => {
  assert.match(css("PortraitPage.css"), /\.portrait-gallery-boundary\s*>\s*svg\s*\{\s*flex:\s*none\s*\}/);
});
test("round 16: forge repo rows wrap inside the card instead of widening past it", () => {
  const c = css("ForgePage.css");
  assert.match(c, /\.forge-repo-list\{grid-template-columns:minmax\(0,1fr\)\}/);
  assert.match(c, /\.forge-repo-list>li\{min-width:0\}/);
  assert.match(c, /\.forge-repo-row>span\{min-width:0;overflow-wrap:anywhere\}/);
});
test("round 16: no teal introduced by the round-16 rules", () => {
  for (const n of ["GuildPage.css", "PortraitPage.css", "ForgePage.css", "PlazaPage.css", "WardPage.css"]) {
    const tail = css(n).split("round16")[1] || "";
    assert.ok(!/teal|#0[0-9a-f]{2}[89a-f][0-9a-f]{2}|#14b8a6|#2dd4bf/i.test(tail));
  }
});
test("round 16: plaza phone empty box no longer overflows its strip by its own margin", () => {
  const c = css("PlazaPage.css").split("round16")[1];
  assert.match(c, /@media \(max-width: 680px\)/);
  assert.match(c, /\.plaza-topics \.plaza-empty \{ min-width: calc\(100% - 2 \* var\(--m-s3\)\); \}/);
});
test("round 16: guild phone empty box fills the strip", () => {
  assert.match(css("GuildPage.css"), /@media\(max-width:680px\)\{\.guild-list>\.guild-empty\{flex:0 0 100%;min-width:100%;min-height:120px\}\}/);
});
test("round 16: ward explainer margin matches the cards beneath it on phones", () => {
  assert.match(css("WardPage.css"), /@media \(max-width: 760px\) \{ \.ward-explainer \{ margin: 10px; padding: 24px; \} \}/);
});
test("round 16: modules phone tile label stacks icon over text so DEVELOPMENT keeps clear of the border", () => {
  assert.match(css("ModulesPage.css"), /@media \(max-width: 650px\) \{\n  \.module-launch-card > small \{ flex-direction: column; justify-content: flex-end; gap: 3px; text-align: center; \}/);
});
