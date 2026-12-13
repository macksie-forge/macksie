/* ================= the language stone, whole-site =================
   The founder's language law (2026-11-29, executed site-wide 2026-11-30):
   Selwa symbols are the universal spine; simple, plain, idiom-free words
   ride beside them; and ONE button switches the whole experience
   between EN → ES → FR → DE → PT.

   This is the porch stone's own machinery, lifted out of index.html so
   every public page carries the same stone. It reads and writes the
   porch's key (porch-lang-v1), so a choice made on any page — the porch
   included — is the choice every page opens with.

   A page teaches this script its words by setting, before this file:
     window.MACKSIE_PAGE_I18N = { EN: {...}, ES: {...}, FR: {...},
                                  DE: {...}, PT: {...} };
   and marking each plain-word element with data-i18n="key" (the word
   only — never a sign, never a person's content). Placeholder text is
   marked data-i18n-ph="key".

   Rules that bind every dictionary:
   - Words stay short and plain in every language — no idioms.
   - Room names (Plaza, Commons, Ivy, Harp, Macksie) are names; they
     stand in every language, exactly as on the porch.
   - The Charter is NEVER translated and the Scroll's consent sentence
     is NEVER translated: no key may ever point at them.
   - A string with no translation keeps the original words. Nothing is
     ever machine-guessed. */
(function () {
  var LANGS = ["EN", "ES", "FR", "DE", "PT"];
  var LANG_KEY = "porch-lang-v1";

  /* Words shared by every page: the door words, in the porch's own
     translations (index.html's I18N, copied verbatim). */
  var SHARED = {
    EN: {
      doorLibrary: "Library", doorBank: "Bank", doorForge: "Forge",
      doorGames: "Games", doorCharter: "Charter", doorWrite: "Write", doorLive: "Live"
    },
    ES: {
      doorLibrary: "Biblioteca", doorBank: "Banco", doorForge: "La Fragua",
      doorGames: "Juegos", doorCharter: "La Carta", doorWrite: "Escribir", doorLive: "En vivo"
    },
    FR: {
      doorLibrary: "Bibliothèque", doorBank: "Banque", doorForge: "La Forge",
      doorGames: "Jeux", doorCharter: "La Charte", doorWrite: "Écrire", doorLive: "En direct"
    },
    DE: {
      doorLibrary: "Bibliothek", doorBank: "Bank", doorForge: "Die Schmiede",
      doorGames: "Spiele", doorCharter: "Die Charta", doorWrite: "Schreiben", doorLive: "Live"
    },
    PT: {
      doorLibrary: "Biblioteca", doorBank: "Banco", doorForge: "A Forja",
      doorGames: "Jogos", doorCharter: "A Carta", doorWrite: "Escrever", doorLive: "Ao vivo"
    }
  };

  var PAGE = window.MACKSIE_PAGE_I18N || {};

  function dictFor(code) {
    var out = {}, s = SHARED[code] || {}, p = PAGE[code] || {}, k;
    for (k in s) if (Object.prototype.hasOwnProperty.call(s, k)) out[k] = s[k];
    for (k in p) if (Object.prototype.hasOwnProperty.call(p, k)) out[k] = p[k];
    return out;
  }

  var lang = "EN";
  try {
    var saved = window.localStorage.getItem(LANG_KEY);
    if (LANGS.indexOf(saved) >= 0) lang = saved;
  } catch (e) {}

  /* The stone itself: the porch's stone, same dress, fixed at the
     page's edge. Pages do not draw their own — this script stands it
     up, so no page can forget it. */
  var stone = document.getElementById("langStone");
  if (!stone) {
    var style = document.createElement("style");
    style.id = "langStoneStyle";
    style.textContent =
      "#langStone{position:fixed;right:18px;bottom:18px;z-index:6000;" +
      "font-family:'Inter',system-ui,-apple-system,'Segoe UI',sans-serif;font-size:.78rem;font-weight:700;letter-spacing:.14em;" +
      "color:#1D2521;background:#FFFFFF;" +
      "border:1px solid #D8DED9;border-radius:999px;" +
      "padding:9px 16px;cursor:pointer;" +
      "box-shadow:0 1px 2px rgba(20,30,25,.06),0 6px 18px rgba(20,30,25,.10)}" +
      "#langStone:hover{background:#FFFFFF;border-color:#5E2B97;color:#5E2B97}" +
      "#langStone:focus-visible{outline:2px solid #5E2B97;outline-offset:3px}" +
      /* On a phone the fixed stone could cover a line of the page at
         some scroll positions (the Porch row's named limit, struck
         2026-11-30). At phone widths the stone leaves the corner and
         stands in the flow at the foot of the page — it can never lie
         over a word. Desktop keeps the fixed corner, unmoved. The
         locked full-screen scenes (the journey gates) override this
         back to fixed in their own sheets, lifted clear of their
         bottom bar: their pages do not scroll, so a stone in the
         flow would be clipped out of sight entirely. */
      "@media (max-width:640px){" +
      "#langStone{position:static;display:block;width:fit-content;" +
      "margin:22px 16px 28px auto;box-shadow:0 1px 2px rgba(20,30,25,.06),0 6px 18px rgba(20,30,25,.10)}" +
      "}";
    document.head.appendChild(style);
    stone = document.createElement("button");
    stone.id = "langStone";
    stone.type = "button";
    stone.setAttribute("aria-label", "Language");
    document.body.appendChild(stone);
  }

  /* The room bar (redesign 2026-12-12): every room opens with the same
     way home, in words, and says that no account is needed to look. */
  var BAR = {
    EN: { barHome: "All rooms", barLook: "No account needed to look around", barSign: "Sign in" },
    ES: { barHome: "Todas las salas", barLook: "No necesitas cuenta para mirar", barSign: "Entrar" },
    FR: { barHome: "Toutes les salles", barLook: "Aucun compte pour regarder", barSign: "Se connecter" },
    DE: { barHome: "Alle Räume", barLook: "Zum Umschauen kein Konto nötig", barSign: "Anmelden" },
    PT: { barHome: "Todas as salas", barLook: "Não precisas de conta para ver", barSign: "Entrar" }
  };
  var bar = null;
  try {
    var main = document.querySelector("main");
    if (main && document.body.insertBefore && !document.querySelector(".roombar")) {
      bar = document.createElement("header");
      bar.className = "roombar";
      bar.innerHTML = '<a class="rb-home" href="/">← <b></b></a><span class="rb-look"></span><a class="rb-sign" href="/#signin"></a>';
      document.body.insertBefore(bar, document.body.firstChild);
    }
  } catch (e) { bar = null; }
  function paintBar() {
    if (!bar || !bar.querySelector) return;
    var w = BAR[lang] || BAR.EN;
    var h = bar.querySelector(".rb-home b"), l = bar.querySelector(".rb-look"), s = bar.querySelector(".rb-sign");
    if (h) h.textContent = w.barHome;
    if (l) l.textContent = w.barLook;
    if (s) s.textContent = w.barSign;
  }
  paintBar();

  var listeners = [];
  function applyLang(next) {
    if (LANGS.indexOf(next) < 0) next = "EN";
    lang = next;
    var dict = dictFor(lang), en = dictFor("EN");
    document.querySelectorAll("[data-i18n]").forEach(function (node) {
      var k = node.getAttribute("data-i18n");
      if (dict[k]) node.textContent = dict[k];
      else if (en[k]) node.textContent = en[k];
    });
    document.querySelectorAll("[data-i18n-ph]").forEach(function (node) {
      var k = node.getAttribute("data-i18n-ph");
      if (dict[k]) node.setAttribute("placeholder", dict[k]);
      else if (en[k]) node.setAttribute("placeholder", en[k]);
    });
    stone.textContent = lang;
    paintBar();
    document.documentElement.lang = lang.toLowerCase();
    try { window.localStorage.setItem(LANG_KEY, lang); } catch (e) {}
    listeners.forEach(function (fn) { try { fn(lang); } catch (e) {} });
  }

  stone.addEventListener("click", function () {
    applyLang(LANGS[(LANGS.indexOf(lang) + 1) % LANGS.length]);
  });

  window.MacksieLang = {
    lang: function () { return lang; },
    apply: applyLang,
    t: function (key) {
      var dict = dictFor(lang);
      if (dict[key]) return dict[key];
      var en = dictFor("EN");
      return en[key] || key;
    },
    onChange: function (fn) { if (typeof fn === "function") listeners.push(fn); }
  };

  if (lang !== "EN") applyLang(lang);
  else stone.textContent = lang;
})();
