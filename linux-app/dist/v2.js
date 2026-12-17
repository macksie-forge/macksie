"use strict";
/* Macksie shell, UI v2 (2026-12-16).
 *
 * Founder, 2026-12-16: "the restore minimize and shit up top can be
 * more simple like a regular app that goes full screen. it should be
 * able to be controlled with a controller and be more simple."
 *
 * - The four window pills moved into ONE menu (top right). Start on a
 *   controller, the menu button, or F10 opens it; B / Escape closes it.
 * - While the menu is open the focus engine is trapped inside it, the
 *   launcher drawer's pattern (dp0DrawerTrap in app.js).
 * - Dark is the default theme; the menu flips to light and back. The
 *   choice is remembered on this computer.
 */
(function () {
  const doc = document;
  const root = doc.documentElement;
  const THEME_KEY = "macksie.theme";

  function icons() { return window.MacksieIcons; }

  function paintMenuIcons() {
    const set = icons();
    if (!set) return;
    doc.querySelectorAll(".sys-menu-item[data-icon]").forEach((item) => {
      if (item.querySelector(".mk-icon")) return;
      item.insertAdjacentHTML("afterbegin", set.uiIconSvg(item.dataset.icon, 18));
    });
  }

  /* ---------------- theme ---------------- */
  function currentTheme() { return root.dataset.theme === "light" ? "light" : "dark"; }
  function applyTheme(theme) {
    root.dataset.theme = theme;
    try { localStorage.setItem(THEME_KEY, theme); } catch (e) { /* private mode: still applies */ }
    const btn = doc.getElementById("sys-theme");
    if (btn) {
      const next = theme === "dark" ? "light" : "dark";
      btn.dataset.icon = next === "light" ? "sun" : "moon";
      const set = icons();
      const tr = window.MacksieI18n ? window.MacksieI18n.t : (x) => x;
      btn.innerHTML = (set ? set.uiIconSvg(btn.dataset.icon, 18) : "") + `<span>${tr(next === "light" ? "Light theme" : "Dark theme")}</span>`;
    }
  }

  /* ---------------- language ---------------- */
  function paintLangs() {
    const i18n = window.MacksieI18n;
    const box = doc.getElementById("sys-langs");
    if (!i18n || !box) return;
    const now = i18n.lang();
    box.innerHTML = i18n.LANGS.map(([code, name]) =>
      `<button type="button" role="menuitemradio" aria-checked="${code === now}" class="sys-lang${code === now ? " on" : ""}" data-lang="${code}" title="${name}">${code.toUpperCase()}</button>`).join("");
    box.querySelectorAll("[data-lang]").forEach((b) => b.addEventListener("click", () => {
      i18n.setLang(b.dataset.lang);
      paintLangs();
      applyTheme(currentTheme());
    }));
    i18n.paintStatic();
  }

  /* ---------------- the menu ---------------- */
  const menuBtn = () => doc.getElementById("sys-menu");
  const panel = () => doc.getElementById("sys-menu-panel");
  let trapped = false;

  function menuOpen() { const p = panel(); return !!p && !p.hidden; }

  function setMenu(open) {
    const p = panel();
    const b = menuBtn();
    if (!p || !b) return;
    if (open === menuOpen()) return;
    p.hidden = !open;
    b.setAttribute("aria-expanded", open ? "true" : "false");
    doc.body.classList.toggle("menu-open", open);
    if (open) {
      const first = p.querySelector(".sys-menu-item, .sys-btn");
      first && first.focus();
      trapMenu();
    } else {
      releaseMenu();
      b.focus({ preventScroll: true });
    }
  }

  function trapMenu() {
    if (typeof dp0 === "undefined" || !dp0.engine || typeof dp0Collect !== "function") return;
    const p = panel();
    const items = dp0Collect(p);
    const ids = items.filter((item) => p.contains(item.el)).map((item) => item.id);
    if (!ids.length) return;
    dp0.engine.setRoom(currentPage(), items, true);
    trapped = true;
    dp0.engine.pushTrap(ids, () => {
      if (!trapped) return;
      trapped = false;
      setMenu(false);
    });
  }

  function releaseMenu() {
    if (!trapped) return;
    trapped = false;
    if (typeof dp0 !== "undefined" && dp0.engine && dp0.engine.trapDepth()) dp0.engine.popTrap();
  }

  function bind() {
    paintMenuIcons();
    paintLangs();
    applyTheme(currentTheme());
    const b = menuBtn();
    const p = panel();
    if (!b || !p) return;
    b.addEventListener("click", (event) => { event.stopPropagation(); setMenu(!menuOpen()); });
    p.addEventListener("click", (event) => {
      const item = event.target.closest(".sys-menu-item, .sys-btn");
      if (!item) return;
      if (item.id === "sys-theme") { applyTheme(currentTheme() === "dark" ? "light" : "dark"); return; }
      setMenu(false);
    });
    doc.addEventListener("click", (event) => {
      if (menuOpen() && !p.contains(event.target) && event.target !== b) setMenu(false);
    });
    doc.addEventListener("keydown", (event) => { if (event.key === "Tab" || event.key.startsWith("Arrow")) doc.body.classList.add("kbd"); });
    doc.addEventListener("mousedown", () => doc.body.classList.remove("kbd"));
    doc.addEventListener("keydown", (event) => {
      if (event.key === "F10" || (event.key === "m" && event.altKey)) { event.preventDefault(); setMenu(!menuOpen()); }
      else if (event.key === "Escape" && menuOpen()) { event.preventDefault(); setMenu(false); }
    });
    window.addEventListener("hashchange", () => setMenu(false));
    pollStart();
    if (/[?&]menu=1/.test(location.search)) setTimeout(() => setMenu(true), 300); // screenshot rig
  }

  /* ---------------- controller: Start opens the menu ---------------- */
  // The focus engine owns the D-pad, A and B. Start (9) toggles the
  // menu; Select / Back (8) goes home. Edge-triggered.
  const padHeld = { start: false, select: false };
  function pollStart() {
    if (!navigator.getGamepads) return;
    const tick = () => {
      const pads = navigator.getGamepads() || [];
      let pad = null;
      for (const p of pads) { if (p) { pad = p; break; } }
      const down = (i) => !!(pad && pad.buttons && pad.buttons[i] && pad.buttons[i].pressed);
      const start = down(9);
      const select = down(8);
      if (start && !padHeld.start) setMenu(!menuOpen());
      if (select && !padHeld.select) { setMenu(false); if (location.hash !== "#/") location.hash = "#/"; }
      padHeld.start = start;
      padHeld.select = select;
      requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
  }

  if (doc.readyState === "loading") doc.addEventListener("DOMContentLoaded", bind);
  else bind();

  window.MacksieShellV2 = { setMenu, menuOpen, applyTheme, currentTheme };
})();
