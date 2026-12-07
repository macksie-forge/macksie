import test from "node:test"; import assert from "node:assert/strict"; import fs from "node:fs";
const css = (n) => fs.readFileSync(new URL("../src/styles/" + n, import.meta.url), "utf8");
test("round 17: the Bank card's heading drops the page-level 30px top margin (was 53px of empty space above the label)", () => {
  const c = css("TreasuryPage.css");
  assert.match(c, /\.treasury-bank\s*>\s*\.treasury-section-heading\s*\{\s*margin-top:\s*0;?\s*\}/);
  // the page-level heading keeps its margin; only the in-card one is zeroed
  assert.match(c, /\.treasury-section-heading\{display:flex;align-items:center;justify-content:space-between;margin:30px 0 15px\}/);
});
test("round 17: the Bank card still renders its heading as the first child of the card", () => {
  const jsx = fs.readFileSync(new URL("../src/pages/TreasuryPage.jsx", import.meta.url), "utf8");
  assert.match(jsx, /<section className="treasury-bank"[^>]*>\s*<header className="treasury-section-heading">/);
});
test("round 17: no new colours in the round-17 Treasury rule", () => {
  const tail = css("TreasuryPage.css").split("round17")[1];
  assert.ok(!/#[0-9a-f]{3,6}\b|rgb|teal/i.test(tail.split("\n").slice(1).join("\n")));
});
test("round 17: guild task assignee is shown in full (button wraps below instead of clipping the name)", () => {
  const c = css("GuildPage.css").split("round17")[1];
  assert.match(c, /\.guild-task-grid footer\s*\{\s*flex-wrap:wrap;gap:6px 8px\s*\}/);
  assert.match(c, /\.guild-task-grid footer span\s*\{\s*min-width:0;max-width:100%;overflow:visible;overflow-wrap:anywhere\s*\}/);
  assert.match(c, /\.guild-task-grid footer span\s*>\s*svg\s*\{\s*flex:none\s*\}/);
  assert.ok(!/#[0-9a-f]{3,6}\b|rgb|teal/i.test(c.split("\n").slice(1).join("\n")));
});
test("round 17: manor hero text and state pill keep clear of the card edge and the explainer is not letter-spaced like the eyebrow", () => {
  const c = fs.readFileSync(new URL("../src/styles/LauncherPage.css", import.meta.url), "utf8").split("round17")[1];
  assert.match(c, /\.launcher-hero\s*\{\s*padding:\s*var\(--m-s4\);\s*\}/);
  assert.match(c, /\.launcher-hero p\.hero-what\s*\{\s*letter-spacing:\s*normal;\s*font-size:\s*0\.9375rem;\s*\}/);
  assert.match(c, /\.card-heading small\s*\{\s*line-height:\s*1\.25;\s*text-align:\s*right;\s*\}/);
  assert.ok(!/#[0-9a-f]{3,6}\b|rgb|teal/i.test(c.split("\n").slice(1).join("\n")));
});
test("round 17: treasury Bank heading stacks its label over the title (the last-child flex rule was meant for the button group)", () => {
  const c = css("TreasuryPage.css");
  assert.match(c, /\.treasury-bank\s*>\s*\.treasury-section-heading\s*>\s*div\s*\{\s*display:\s*block;\s*\}/);
});
test("round 17: treasury section heading is left-aligned when it stacks on phones", () => {
  const c = css("room.css");
  assert.match(c, /@media \(max-width: 520px\) \{ \.treasury-section-heading \{ align-items: flex-start; \} \}/);
  assert.ok(c.indexOf("align-items: end; }") < c.indexOf("round17: on phones the heading stacks"));
});
test("round 17: forge 'Found a repository' form fields stay inside the card padding", () => {
  const c = css("ForgePage.css").split("round17")[1];
  assert.match(c, /\.forge-create, \.forge-create label \{ grid-template-columns: minmax\(0, 1fr\); \}/);
  assert.match(c, /\.forge-create input, \.forge-create select \{ min-width: 0; width: 100%; box-sizing: border-box; \}/);
  assert.ok(!/#[0-9a-f]{3,6}\b|rgb|teal/i.test(c.split("\n").slice(1).join("\n")));
});
test("round 17: court 'Closes' clock icon cannot be squashed beside a wrapping date", () => {
  const c = css("CourtPage.css").split("round17")[1];
  assert.match(c, /\.court-detail > header > small > svg \{ flex: none; \}/);
});
