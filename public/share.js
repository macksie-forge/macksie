/* Share links — every public piece, post, film, track and work on the
   porch has a stable address: this page plus #its-id. A page marks an
   element with data-share="<id>"; this file gives it that id, a plain
   "Copy link" button, and — when someone opens the link — scrolls to it
   and rings it. Nothing is counted, ranked, or sent anywhere: copying
   a link only writes to the reader's own clipboard. */
(function () {
  'use strict';
  var WORDS = {
    en: ['Copy link', 'Link copied', 'Copy this address by hand:'],
    es: ['Copiar enlace', 'Enlace copiado', 'Copia esta dirección a mano:'],
    fr: ['Copier le lien', 'Lien copié', 'Copiez cette adresse à la main :'],
    de: ['Link kopieren', 'Link kopiert', 'Kopiere diese Adresse von Hand:'],
    pt: ['Copiar ligação', 'Ligação copiada', 'Copia este endereço à mão:']
  };
  function words() {
    var l = String(document.documentElement.lang || 'en').slice(0, 2).toLowerCase();
    return WORDS[l] || WORDS.en;
  }
  var style = document.createElement('style');
  style.textContent =
    '.sharebtn{margin:6px 0 0;background:transparent;color:#C9B3E8;border:1px solid #5E2B97;border-radius:8px;padding:4px 10px;font:inherit;font-size:.8em;cursor:pointer}' +
    '.sharebtn:hover,.sharebtn:focus{background:#5E2B97;color:#fff}' +
    '.shared-target{outline:2px solid #5E2B97;outline-offset:4px;border-radius:6px}';
  document.head.appendChild(style);

  function addressOf(id) {
    return location.origin + location.pathname + '#' + encodeURIComponent(id);
  }
  function attach(el) {
    var id = el.getAttribute('data-share');
    if (!id || el.querySelector(':scope > .sharebtn')) return;
    el.id = id;
    var b = document.createElement('button');
    b.type = 'button'; b.className = 'sharebtn'; b.textContent = '⧉ ' + words()[0];
    b.setAttribute('aria-label', words()[0]);
    b.addEventListener('click', function () {
      var url = addressOf(id);
      var done = function () { b.textContent = '✓ ' + words()[1]; setTimeout(function () { b.textContent = '⧉ ' + words()[0]; }, 2000); };
      if (navigator.clipboard && navigator.clipboard.writeText) navigator.clipboard.writeText(url).then(done, function () { window.prompt(words()[2], url); });
      else window.prompt(words()[2], url);
    });
    el.appendChild(b);
  }
  var rung = '';
  function ring() {
    var h = decodeURIComponent((location.hash || '').slice(1));
    if (!h || h === rung) return;
    var el = document.getElementById(h);
    if (!el || !el.hasAttribute('data-share')) return;
    rung = h;
    el.classList.add('shared-target');
    el.scrollIntoView({ block: 'center' });
  }
  function sweep() {
    var all = document.querySelectorAll('[data-share]');
    for (var i = 0; i < all.length; i++) attach(all[i]);
    ring();
  }
  var pending = false;
  new MutationObserver(function () {
    if (pending) return; pending = true;
    setTimeout(function () { pending = false; sweep(); }, 50);
  }).observe(document.documentElement, { childList: true, subtree: true });
  window.addEventListener('hashchange', function () { rung = ''; ring(); });
  window.MacksieShare = { sweep: sweep, address: addressOf };
  if (document.readyState !== 'loading') sweep(); else document.addEventListener('DOMContentLoaded', sweep);
}());
