/* Macksie — macksie.com front gate.
   The Keep's single behavior file, externalized so the server can serve it
   behind a strict `script-src 'self'` Content-Security-Policy (no inline JS).

   Two concerns:
     1. The early-access form — honest state, the same discipline the Keep
        holds itself to. It reports only what actually happened. It never
        claims a save the Keeper did not confirm.
     2. Progressive reveal + live nav — honors reduced motion and shows
        everything at once when the IntersectionObserver API is unavailable.
*/

(function () {
  "use strict";

  /* ---- SIGNUP FORM ---------------------------------------------------- */
  var form = document.getElementById("signup-form");
  var message = document.getElementById("signup-message");
  if (form && message) {
    var button = form.querySelector("button[type=submit]");
    var FALLBACK = "maxwell@macksie.com";

    function say(state, text, offerFallback) {
      message.dataset.state = state;
      message.textContent = text;
      if (offerFallback) {
        message.append(" ");
        var link = document.createElement("a");
        link.href = "mailto:" + FALLBACK +
          "?subject=" + encodeURIComponent("Macksie waitlist");
        link.textContent = "Email " + FALLBACK + " instead.";
        message.append(link);
      }
    }

    form.addEventListener("submit", async function (event) {
      event.preventDefault();
      var email = document.getElementById("signup-email").value.trim();
      if (!email) return;

      button.disabled = true;
      say("pending", "Sending\u2026", false);

      try {
        var response = await fetch("/api/v1/signup", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ email: email, source: "macksie.com" })
        });

        var body = null;
        try { body = await response.json(); }
        catch (parseError) { body = null; }

        if (!response.ok) {
          var detail = (body && (body.message || body.error));
          var rejected = response.status >= 400 && response.status < 500;
          if (rejected && detail) {
            say("error", detail, false);
            return;
          }
          throw new Error(detail || ("HTTP " + response.status));
        }

        say("ok", (body && body.message) || "Saved.", false);
        form.reset();
      } catch (error) {
        say("error", "Not saved \u2014 the Keeper did not answer (" +
          error.message + ").", true);
      } finally {
        button.disabled = false;
      }
    });
  }

  /* ---- LIVE REVEAL + NAV --------------------------------------------- */
  var reduce = window.matchMedia &&
    window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  document.documentElement.classList.add("js");

  var bar = document.querySelector(".top-bar");
  function paintNav() {
    if (bar) bar.classList.toggle("nav-scrolled", window.scrollY > 8);
  }
  paintNav();
  window.addEventListener("scroll", paintNav, { passive: true });

  var targets = document.querySelectorAll(
    ".hero-inner, .section-inner, .realm-seal"
  );

  if (!("IntersectionObserver" in window) || reduce) {
    targets.forEach(function (el) { el.classList.add("in"); });
    return;
  }

  targets.forEach(function (el) { el.classList.add("reveal"); });
  var io = new IntersectionObserver(function (entries) {
    entries.forEach(function (entry) {
      if (!entry.isIntersecting) return;
      entry.target.classList.add("in");
      io.unobserve(entry.target);
    });
  }, { threshold: 0.12 });
  targets.forEach(function (el) { io.observe(el); });
})();