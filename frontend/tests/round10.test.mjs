import test from "node:test"; import assert from "node:assert/strict"; import fs from "node:fs";
const r = (p) => fs.readFileSync(new URL("../" + p, import.meta.url), "utf8");
test("round 10: guild columns size to content, not the viewport", () => {
  const css = r("src/styles/GuildPage.css");
  const rule = css.split("\n").find((l) => l.startsWith(".guild-layout {"));
  assert.ok(rule); assert.ok(!/100vh|height:|overflow:hidden/.test(rule.replace("align-items", "")));
  assert.match(rule, /align-items:start/);
});
test("round 10: Scoped means scoped note uses the lavender wash tokens", () => {
  const rule = r("src/styles/GuildPage.css").split("\n").find((l) => l.startsWith(".guild-role-boundary {"));
  assert.match(rule, /background:var\(--m-wash\)/); assert.match(rule, /var\(--m-wash-line\)/); assert.ok(!/rgba/.test(rule));
});
test("round 10: dashboard Public label has no inline hex", () => {
  const jsx = r("src/pages/DashboardPage.jsx");
  assert.match(jsx, /className="dash-public-label"/); assert.ok(!/#5C6862/i.test(jsx));
  assert.match(r("src/styles/DashboardPage.css"), /\.dash-public-label \{[^}]*var\(--m-muted\)/);
});
test("round 10: unused imports/declarations are gone", () => {
  for (const p of ["Court", "Herald", "Plaza"]) assert.ok(!r(`src/pages/${p}Page.jsx`).includes("FiFileText"));
  assert.ok(!r("src/api/qr.js").includes("QR_TOTAL_CODEWORDS"));
});
