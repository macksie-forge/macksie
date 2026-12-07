'use strict';
/* TIP LINES — run #14 (2026-12-06). Every free-content page carries
   tip lines and a donate slot pointing at /bank. While the founder's
   Bitcoin wallet is not set up yet (the one config value in
   site-config.js is empty), that is ALL they do — the Bank page says
   the wallet is coming, in plain words. When the address is set,
   this script reads it from the Bank's own endpoint — the single
   config source, never a copy pasted into a page — and stands the
   address under each tip line and donate slot, so a reader can copy
   it without leaving the page. The pinned words of the tip lines
   themselves never change. */
(function () {
  function stand(address) {
    var lines = document.querySelectorAll('.tipline, .donate');
    lines.forEach(function (el) {
      if (el.querySelector('.tipaddr')) return;
      var s = document.createElement('span');
      s.className = 'tipaddr';
      s.textContent = ' Bitcoin address: ' + address;
      s.style.display = 'block';
      s.style.fontSize = '13px';
      s.style.wordBreak = 'break-all';
      el.appendChild(s);
    });
  }
  function load() {
    fetch('/api/v1/bank').then(function (r) { return r.json(); }).then(function (v) {
      if (v && v.configured && v.address) stand(v.address);
    }).catch(function () { /* no address shown; the /bank link still stands */ });
  }
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', load);
  else load();
})();
