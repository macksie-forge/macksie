// The lapis butterfly home for the website, built from the app's own parts.
//
//   node web/lapis-home/build.mjs            writes web/lapis-home/index.html
//   node web/lapis-home/build.mjs --check    exits 1 if index.html is stale
//
// One home for the app and the website (UI-Overhaul brief, 2026-12-21).
// Nothing here is drawn twice: the geometry comes from linux-app/dist/faces.js,
// the icons from space-icons.js, the stone from app.js, the Xu mark from
// index.html and the tile rules from lapis.css. Change the app and rebuild,
// and the website follows. The page is static: no script, no gate, works
// signed-out, and every tile is a plain link.
import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const dist = path.join(here, "..", "..", "linux-app", "dist");
const require = createRequire(import.meta.url);
const Faces = require(path.join(dist, "faces.js"));
const { SPACE_ICONS } = require(path.join(dist, "space-icons.js"));
const appSource = fs.readFileSync(path.join(dist, "app.js"), "utf8");
const indexSource = fs.readFileSync(path.join(dist, "index.html"), "utf8");
const lapisCss = fs.readFileSync(path.join(dist, "lapis.css"), "utf8");
const config = JSON.parse(fs.readFileSync(path.join(here, "routes.json"), "utf8"));

const esc = (s) => String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);

/** One top-level function from app.js, so the stone is the app's stone. */
function appFunction(name) {
  const start = appSource.indexOf(`function ${name}(`);
  if (start < 0) throw new Error(`${name} is missing from app.js`);
  let depth = 0;
  let end = appSource.indexOf("{", start);
  for (; end < appSource.length; end += 1) {
    if (appSource[end] === "{") depth += 1;
    else if (appSource[end] === "}" && (depth -= 1) === 0) break;
  }
  return new Function(`${appSource.slice(start, end + 1)}; return ${name};`)();
}
const lapisStoneDefs = appFunction("lapisStoneDefs");

function between(text, from, to) {
  const a = text.indexOf(from);
  const b = text.indexOf(to, a + from.length);
  if (a < 0 || b < 0) throw new Error(`cannot find ${from} .. ${to}`);
  return text.slice(a, b);
}

// The Xu mark and its two gradients, exactly as the app draws them.
const xuDefs = [
  between(indexSource, '<linearGradient id="xu-up"', "</linearGradient>") + "</linearGradient>",
  between(indexSource, '<linearGradient id="xu-low"', "</linearGradient>") + "</linearGradient>",
  between(indexSource, '<symbol id="xu-symbol"', "</symbol>") + "</symbol>",
].join("\n");

// The tile, wing, disc and Round Table rules, exactly as the app styles them.
const gridCss = between(lapisCss, "\n.lapis-grid ", "/* the line under the butterfly */")
  .split("\n").filter((line) => !/^body\.(kbd|pad-seen)/.test(line)).join("\n");
const tableCss = between(lapisCss, "/* the Round Table, the butterfly's body */", "/* phones */");

/* Each grid keeps its own gradients: the hidden one's defs cannot paint the
 * shown one. The phone grid's ids carry "-n". */
function suffixIds(svgDefs, suffix) {
  return svgDefs.replace(/id="(lz-[\w-]+)"/g, `id="$1${suffix}"`).replace(/url\(#(lz-[\w-]+)\)/g, `url(#$1${suffix})`);
}
const narrowCss = `
.lapis-grid.is-narrow .lz-body-glow { fill: url(#lz-body-glow-n); }
.lapis-grid.is-narrow .lz-wing { fill: url(#lz-wing-grad-n) !important; }
.lapis-grid.is-narrow .lz-tile .shape,
.lapis-grid.is-narrow .lz-tile:hover .shape,
.lapis-grid.is-narrow .lz-tile:focus .shape { fill: url(#lz-stone-n) !important; }
.lapis-grid.is-narrow .lz-tile .lz-melt { fill: url(#lz-melt-grad-n); }
.lapis-grid.is-narrow .bfly-centre-ring { fill: url(#lz-disc-grad-n) !important; }`;

function tileHtml(cell, r, route) {
  const small = r < 48;
  const label = String(cell.name || "");
  const iconSize = small ? 18 : 22;
  const size = small ? (label.length > 7 ? 11 : 12) : (label.length > 7 ? 12.5 : 13.5);
  return `<a class="bfly-hex lz-tile door" href="${esc(route)}" aria-label="${esc(cell.name)}: ${esc(cell.line)}"><title>${esc(cell.name)}: ${esc(cell.line)}</title><g class="lz-lift">
      <polygon class="shape" points="${cell.points}"></polygon>
      <polygon class="lz-melt" points="${cell.points}" aria-hidden="true"></polygon>
      <polygon class="lz-seam" points="${cell.points}" aria-hidden="true"></polygon>
      <svg class="bfly-icon" x="${(cell.x - iconSize / 2).toFixed(2)}" y="${(cell.y - r * 0.46).toFixed(2)}" width="${iconSize}" height="${iconSize}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${SPACE_ICONS[cell.n] || ""}</svg>
      <text class="bfly-name" x="${cell.x.toFixed(2)}" y="${(cell.y + r * 0.3).toFixed(2)}" text-anchor="middle" font-size="${size}">${esc(label)}</text></g></a>`;
}

const missing = [];
function gridSvg(narrow) {
  const lattice = Faces.lapisHomeCells(undefined, narrow);
  const c = lattice.centre;
  const R = lattice.hexRadius;
  const xu = narrow ? 0.46 : 0.82;
  const defs = narrow ? suffixIds(lapisStoneDefs(c, narrow), "-n") : lapisStoneDefs(c, narrow);
  const tiles = lattice.cells.map((cell) => {
    const key = cell.name;
    let route = config.tiles[key];
    if (!route) { missing.push(key); route = config.soon; }
    return tileHtml(cell, R, route);
  }).join("\n    ");
  return `<svg class="bfly-grid lapis-grid${narrow ? " is-narrow" : " is-wide"}" viewBox="${lattice.viewBox}" role="group" aria-label="The butterfly: sixteen apps in four wings, around the Round Table.">
    <defs>${defs}</defs>
    <circle class="lz-body-glow" cx="${c.x}" cy="${c.y}" r="${c.r * 3.2}" aria-hidden="true"></circle>
    <g class="lz-wings" aria-hidden="true">${lattice.wings.map((w) => `<path class="lz-wing lz-wing-${w.lobe}" d="${w.d}"></path>`).join("")}</g>
    <g class="lz-antennae" aria-hidden="true">${lattice.antennae.map((d) => `<path d="${d}"></path>`).join("")}</g>
    ${tiles}
    <a class="bfly-centre" href="${esc(config.roundTable)}" aria-label="The Round Table: reports, holds and appeals, in the open.">
      <circle class="bfly-centre-halo" cx="${c.x}" cy="${c.y}" r="${c.r + 7}"></circle>
      <circle class="bfly-centre-ring" cx="${c.x}" cy="${c.y}" r="${c.r}"></circle>
      <circle class="lz-disc-inner" cx="${c.x}" cy="${c.y}" r="${c.r - 6}"></circle>
    </a>
    <g transform="translate(${c.x} ${c.y}) scale(${xu}) translate(-50 -50)" aria-hidden="true" class="lz-xu-wrap"><g class="bfly-xu"><use href="#xu-symbol" width="100" height="100"></use></g></g>
  </svg>`;
}

const wide = gridSvg(false);
const narrow = gridSvg(true);

const page = `<!doctype html>
<!-- Built by web/lapis-home/build.mjs from the desktop app's own parts. Do not edit by hand: edit the app or routes.json and rebuild. -->
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Macksie</title>
<meta name="description" content="Your own internet: talk, post, watch, read and keep your files, on your own computer. Open any space, no account needed.">
<meta name="theme-color" content="#07051A">
<link rel="icon" href="${esc(config.favicon)}">
<style>
:root {
  --lz-violet: #5E2B97; --lz-violet-hover: #4C2080; --lz-violet-press: #3B1768;
  --lz-lapis: #2B47C4; --lz-accent: #B391F0; --lz-wash: #EDE5F7;
  --lz-night: #07051A; --lz-ink: #F2EEFF; --lz-dim: #B9B2D6; --lz-faint: #8E87B0;
  --lz-line: rgba(179, 145, 240, 0.22); --lz-lapis-text: #B391F0;
  --lz-grad: linear-gradient(135deg, #5E2B97, #2B47C4);
  --lz-spring: cubic-bezier(.34, 1.56, .64, 1);
  color-scheme: dark;
}
* { box-sizing: border-box; }
html, body { margin: 0; }
body {
  min-height: 100vh; color: var(--lz-ink); background: radial-gradient(ellipse at 50% 38%, #1E1250 0%, #0C0826 48%, #07051A 100%);
  font: 15px/1.5 Inter, "Segoe UI", system-ui, -apple-system, sans-serif; -webkit-font-smoothing: antialiased;
}
a { color: inherit; }
.lz-bar { display: flex; align-items: center; gap: 12px; padding: 12px 20px; }
.lz-brand { display: flex; align-items: center; gap: 10px; font-weight: 650; text-decoration: none; letter-spacing: -0.01em; }
.lz-brand svg { width: 30px; height: 30px; }
.lz-bar nav { margin-left: auto; display: flex; gap: 8px; }
.btn { display: inline-flex; align-items: center; justify-content: center; min-height: 40px; padding: 8px 18px; border-radius: 999px; font-weight: 600; font-size: 14px; text-decoration: none; border: 1px solid var(--lz-line); background: transparent; color: var(--lz-ink); transition: transform 160ms var(--lz-spring), background 160ms ease; }
.btn:hover { background: rgba(179, 145, 240, 0.12); }
.btn:active { transform: scale(0.96); }
.btn-primary { border-color: transparent; background: var(--lz-grad); color: #FFFFFF; }
.btn-primary:hover { background: linear-gradient(135deg, #4C2080, #2440B0); }
.btn-primary:active { background: linear-gradient(135deg, #3B1768, #1F35A6); }
.btn:focus-visible, .lz-tile:focus-visible, .bfly-centre:focus-visible { outline: 2px solid var(--lz-accent); outline-offset: 3px; }
main { padding: 8px 20px 48px; text-align: center; }
h1 { margin: 18px 0 0; font-size: 34px; font-weight: 650; letter-spacing: -0.025em; }
.lz-sub { margin: 6px 0 0; color: var(--lz-dim); font-size: 16px; }
.lapis-grid { display: block; width: min(100%, 1080px); height: auto; max-height: max(420px, calc(100vh - 290px)); margin: 10px auto 0; overflow: visible; }
.lapis-grid.is-narrow { display: none; }
.lz-hint { margin: 4px 0 18px; color: var(--lz-faint); font-size: 14px; }
.lz-kicker { margin: 0 0 4px; color: var(--lz-lapis-text); font-size: 12px; font-weight: 700; letter-spacing: 0.14em; text-transform: uppercase; }
footer { padding: 0 20px 32px; text-align: center; color: var(--lz-faint); font-size: 13px; }
footer a { display: inline-block; margin: 2px 8px; color: var(--lz-dim); white-space: nowrap; }
@media (max-width: 760px) {
  .lapis-grid.is-wide { display: none; }
  .lapis-grid.is-narrow { display: block; width: 100%; max-height: none; }
  h1 { font-size: 26px; }
  .lz-bar { padding: 10px 14px; }
  .lz-bar .lz-brand span { display: none; }
}
@media (prefers-reduced-motion: reduce) { .lapis-grid .lz-tile .lz-lift, .btn { transition: none !important; } }
/* From linux-app/dist/lapis.css: */
${gridCss}
${narrowCss}
${tableCss}
</style>
</head>
<body>
<svg width="0" height="0" style="position:absolute" aria-hidden="true"><defs>
${xuDefs}
</defs></svg>
<header class="lz-bar">
  <a class="lz-brand" href="/"><svg viewBox="0 0 100 100" aria-hidden="true"><use href="#xu-symbol"></use></svg><span>Macksie</span></a>
  <nav aria-label="Your account">
    <a class="btn" href="${esc(config.join)}">Start without an account</a>
    <a class="btn btn-primary" href="${esc(config.signIn)}">Sign in</a>
  </nav>
</header>
<main>
  <h1>Welcome to Macksie</h1>
  <p class="lz-sub">Pick a space to open it. No account needed.</p>
  ${wide}
  ${narrow}
  <p class="lz-hint">Every tile opens. Sign in later and what you made comes with you.</p>
  <section class="lz-table" aria-labelledby="lz-table-name">
    <p class="lz-kicker">Heaven and Hell</p>
    <h2 id="lz-table-name" class="lz-table-name">The Round Table</h2>
    <p class="lz-table-line">The Round Table keeps Macksie fair: reports, holds and appeals, in the open.</p>
    <a class="btn" href="${esc(config.roundTable)}">Open the Round Table</a>
  </section>
</main>
<footer>
  ${config.footer.map(([label, href]) => `<a href="${esc(href)}">${esc(label)}</a>`).join("\n  ")}
</footer>
</body>
</html>
`;

if (/\u2014/.test(page.replace(/<!--[\s\S]*?-->/g, "").replace(/<style>[\s\S]*?<\/style>/, ""))) {
  throw new Error("an em dash reached the page text");
}
if (missing.length) console.error(`no website page yet, sent to ${config.soon}: ${[...new Set(missing)].join(", ")}`);

const out = path.join(here, "index.html");
if (process.argv.includes("--check")) {
  const now = fs.existsSync(out) ? fs.readFileSync(out, "utf8") : "";
  if (now !== page) { console.error("web/lapis-home/index.html is stale: run node web/lapis-home/build.mjs"); process.exit(1); }
  console.log("web/lapis-home/index.html is current");
} else {
  fs.writeFileSync(out, page);
  console.log(`wrote ${path.relative(process.cwd(), out)} (${page.length} bytes)`);
}
