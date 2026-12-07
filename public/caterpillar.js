'use strict';
/* Macksie caterpillar — the beginning. Deterministic SVG creature:
   character tints the body, the ward tints the glow, the seals spot
   the back. States arrive as CSS classes (blink, react, crawl, rest).
   UMD: browsers use window.Caterpillar, node tests require() it. */
(function (root, factory) {
  if (typeof module !== 'undefined' && module.exports) module.exports = factory();
  else root.Caterpillar = factory();
}(typeof self !== 'undefined' ? self : this, function () {

  var CHARACTERS = ['dame', 'knight', 'troll'];
  var WARDS = ['hearth', 'lantern', 'bridge'];
  var BODY = {
    dame:   { skin: '#8a7a3a', belly: '#5c5226', line: '#3a3418' },
    knight: { skin: '#5a6a72', belly: '#39434a', line: '#232a30' },
    troll:  { skin: '#5e7038', belly: '#3c4a24', line: '#242c14' },
  };
  var GLOW = { hearth: '#e8a83e', lantern: '#eed88a', bridge: '#b28df3' };
  var SEAL_HUES = { dame: 42, knight: 210, troll: 140, good: 48, bad: 12, evil: 0, time: 200, work: 28, treasure: 46, lore: 280, kin: 160, liberty: 190 };
  function sealHue(s) {
    if (typeof root !== 'undefined' && root.Butterfly && root.Butterfly.SEAL_ART && root.Butterfly.SEAL_ART[s]) {
      return root.Butterfly.SEAL_ART[s].hue;
    }
    if (Object.prototype.hasOwnProperty.call(SEAL_HUES, s)) return SEAL_HUES[s];
    var h = 0;
    for (var i = 0; i < s.length; i++) h = (h * 31 + s.charCodeAt(i)) % 360;
    return h;
  }

  function esc(s) { return String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/"/g, '&quot;'); }

  // cfg: {character, ward, seals[0..3]}. Missing pieces fall back; the
  // creature is always renderable, even before any choice is made.
  function render(cfg, uid) {
    cfg = cfg || {};
    var ch = CHARACTERS.indexOf(cfg.character) >= 0 ? cfg.character : 'dame';
    var ward = WARDS.indexOf(cfg.ward) >= 0 ? cfg.ward : 'hearth';
    var seals = Array.isArray(cfg.seals) ? cfg.seals.slice(0, 3) : [];
    var body = BODY[ch], glow = GLOW[ward];
    var gid = 'cat' + (uid || 'x');
    var s = '<svg class="cat-svg" viewBox="0 0 220 120" role="img" aria-label="A small luminous caterpillar" xmlns="http://www.w3.org/2000/svg">';
    s += '<defs><radialGradient id="' + gid + 'g" cx="50%" cy="50%" r="55%">' +
      '<stop offset="0%" stop-color="' + glow + '" stop-opacity="0.45"/>' +
      '<stop offset="100%" stop-color="' + glow + '" stop-opacity="0"/></radialGradient>' +
      '<filter id="' + gid + 'b" x="-40%" y="-40%" width="180%" height="180%"><feGaussianBlur stdDeviation="2.4"/></filter></defs>';
    s += '<ellipse cx="110" cy="66" rx="104" ry="48" fill="url(#' + gid + 'g)" class="cat-aura"/>';
    s += '<g class="cat-crawl"><g class="cat-face">';
    // legs first (behind body); each leg keeps its own stride
    var legs = '';
    for (var l = 0; l < 5; l++) {
      var lx = 52 + l * 30;
      legs += '<path d="M' + lx + ',82 l-5,12 M' + (lx + 12) + ',82 l5,12" stroke="' + body.line + '" stroke-width="3" stroke-linecap="round" class="cat-leg leg-' + l + '"/>';
    }
    s += legs;
    // segments, tail to head
    var seg = '';
    for (var i = 0; i < 5; i++) {
      var cx = 52 + i * 30, cy = 66 - Math.sin(i / 4 * Math.PI) * 7;
      var rx = 21 - i, ry = 17 - (i === 4 ? 2 : 0);
      seg += '<ellipse cx="' + cx + '" cy="' + cy.toFixed(1) + '" rx="' + rx + '" ry="' + ry + '" fill="' + (i % 2 ? body.belly : body.skin) + '" stroke="' + body.line + '" stroke-width="1.6" class="cat-seg"/>';
    }
    s += seg;
    // seal spots along the back
    var spots = '';
    seals.forEach(function (seal, i) {
      var sx = 74 + i * 34, sy = 46 - (i % 2) * 5;
      spots += '<circle cx="' + sx + '" cy="' + sy + '" r="5.5" fill="hsl(' + sealHue(seal) + ',75%,62%)" filter="url(#' + gid + 'b)" class="cat-spot"/>' +
        '<circle cx="' + sx + '" cy="' + sy + '" r="2.2" fill="' + glow + '" class="cat-spot-core"/>';
    });
    s += spots;
    // head: a caterpillar-cat. Ears listen, whiskers feel, eyes follow.
    s += '<g class="cat-head">' +
      '<path d="M179,50 L176,36 L187,44 Z" fill="' + body.skin + '" stroke="' + body.line + '" stroke-width="1.4" class="cat-ear"/>' +
      '<path d="M197,50 L200,36 L189,44 Z" fill="' + body.skin + '" stroke="' + body.line + '" stroke-width="1.4" class="cat-ear"/>' +
      '<circle cx="188" cy="60" r="13" fill="' + body.skin + '" stroke="' + body.line + '" stroke-width="1.6"/>' +
      '<g class="cat-whiskers" stroke="' + body.line + '" stroke-width="1.1" stroke-linecap="round" opacity="0.85">' +
      '<path d="M177,62 L164,59 M177,66 L164,68 M199,62 L212,59 M199,66 L212,68"/></g>' +
      '<g class="cat-eye"><circle cx="184" cy="57" r="3.4" fill="#0d0b07"/><circle cx="193" cy="57" r="3.4" fill="#0d0b07"/>' +
      '<g class="cat-gaze"><circle cx="185" cy="56" r="1.1" fill="' + glow + '"/><circle cx="194" cy="56" r="1.1" fill="' + glow + '"/></g></g>' +
      '<g class="cat-lids"><ellipse cx="184" cy="57" rx="4.4" ry="0.6" fill="' + body.skin + '"/><ellipse cx="193" cy="57" rx="4.4" ry="0.6" fill="' + body.skin + '"/></g>' +
      '<path d="M186,47 C184,38 179,33 174,31 M191,47 C193,38 198,33 203,31" fill="none" stroke="' + body.line + '" stroke-width="2" stroke-linecap="round" class="cat-antennae"/>' +
      '<circle cx="174" cy="31" r="2.4" fill="' + glow + '" filter="url(#' + gid + 'b)" class="cat-tip"/><circle cx="203" cy="31" r="2.4" fill="' + glow + '" filter="url(#' + gid + 'b)" class="cat-tip"/></g>';
    s += '</g></g></svg>';
    return s;
  }

  function chrysalis(uid) {
    var gid = 'chr' + (uid || 'x');
    return '<svg class="chr-svg" viewBox="0 0 120 140" role="img" aria-label="A chrysalis, changing" xmlns="http://www.w3.org/2000/svg">' +
      '<defs><linearGradient id="' + gid + 'c" x1="0" y1="0" x2="0" y2="1">' +
      '<stop offset="0%" stop-color="#7a6a34"/><stop offset="55%" stop-color="#4c421e"/><stop offset="100%" stop-color="#2c2612"/></linearGradient></defs>' +
      '<path d="M60,8 C92,34 96,84 60,132 C24,84 28,34 60,8 Z" fill="url(#' + gid + 'c)" stroke="#201c0e" stroke-width="2" class="chr-shell"/>' +
      '<path d="M60,20 C78,42 80,84 60,120 M60,20 C42,42 40,84 60,120" fill="none" stroke="#a8944e" stroke-width="1.4" opacity="0.7" class="chr-vein"/>' +
      '<circle cx="60" cy="66" r="7" fill="#eed88a" filter="url(#' + gid + 'f)" class="chr-heart" opacity="0"/>' +
      '<defs><filter id="' + gid + 'f" x="-60%" y="-60%" width="220%" height="220%"><feGaussianBlur stdDeviation="3"/></filter></defs>' +
      '<path d="M60,8 C60,2 60,2 60,2 M44,14 C38,8 36,6 34,4 M76,14 C82,8 84,6 86,4" stroke="#a8944e" stroke-width="2" fill="none"/>' +
      '</svg>';
  }

  // Growth: the creature begins as a spore and grows by touch and by
  // patient time -- spore, sprout, grub, and at last the cat itself.
  // Deterministic: the same stage and the same kindness always agree.
  var GROWTH = ['spore', 'sprout', 'grub', 'cat'];
  var GROW_MS = 600000; // ten quiet minutes grow a stage on their own

  function next(stage, input) {
    var i = GROWTH.indexOf(stage);
    if (i < 0) return { stage: 'spore', changed: false };
    input = input || {};
    var grows = input.touch === true ||
      (typeof input.elapsedMs === 'number' && input.elapsedMs >= GROW_MS);
    if (!grows || i === GROWTH.length - 1) return { stage: GROWTH[i], changed: false };
    return { stage: GROWTH[i + 1], changed: true };
  }

  // Stage portraits for the growing creature. The grown cat is the
  // caterpillar itself (render, above); the young stages are smaller
  // lights -- limbless until the grub buds its first legs.
  function grow(cfg, stage, uid) {
    cfg = cfg || {};
    var st = GROWTH.indexOf(stage) >= 0 ? stage : 'spore';
    if (st === 'cat') return render(cfg, uid);
    var ch = CHARACTERS.indexOf(cfg.character) >= 0 ? cfg.character : 'dame';
    var ward = WARDS.indexOf(cfg.ward) >= 0 ? cfg.ward : 'hearth';
    var body = BODY[ch], glow = GLOW[ward];
    var gid = 'gr' + (uid || 'x');
    var head = '<svg class="grow-svg grow-' + st + '" viewBox="0 0 220 120" role="img" aria-label="A growing creature: ' + st + '" xmlns="http://www.w3.org/2000/svg">' +
      '<defs><radialGradient id="' + gid + 'g" cx="50%" cy="50%" r="55%">' +
      '<stop offset="0%" stop-color="' + glow + '" stop-opacity="0.5"/>' +
      '<stop offset="100%" stop-color="' + glow + '" stop-opacity="0"/></radialGradient></defs>';
    if (st === 'sprout') {
      return head +
        '<ellipse cx="110" cy="66" rx="70" ry="40" fill="url(#' + gid + 'g)"/>' +
        '<path d="M110,92 C96,74 96,54 110,34 C124,54 124,74 110,92 Z" fill="' + body.skin + '" stroke="' + body.line + '" stroke-width="1.6"/>' +
        '<path d="M110,34 C110,22 116,16 124,12" fill="none" stroke="' + body.line + '" stroke-width="2" stroke-linecap="round"/>' +
        '<circle cx="103" cy="58" r="3" fill="#0d0b07" class="grow-nub"/><circle cx="117" cy="58" r="3" fill="#0d0b07" class="grow-nub"/>' +
        '</svg>';
    }
    if (st === 'grub') {
      var seg = '', i, cx, cy;
      for (i = 0; i < 4; i++) {
        cx = 66 + i * 28; cy = 68 - Math.sin(i / 3 * Math.PI) * 5;
        seg += '<ellipse cx="' + cx + '" cy="' + cy.toFixed(1) + '" rx="19" ry="15" fill="' + (i % 2 ? body.belly : body.skin) + '" stroke="' + body.line + '" stroke-width="1.6"/>';
        if (i < 3) seg += '<circle cx="' + (cx + 12) + '" cy="84" r="3.4" fill="' + body.line + '" class="grow-legbud"/>';
      }
      return head +
        '<ellipse cx="110" cy="66" rx="92" ry="42" fill="url(#' + gid + 'g)"/>' + seg +
        '<g class="cat-gaze"><circle cx="152" cy="58" r="3.2" fill="#0d0b07"/><circle cx="161" cy="58" r="3.2" fill="#0d0b07"/></g>' +
        '</svg>';
    }
    return head +
      '<ellipse cx="110" cy="66" rx="58" ry="34" fill="url(#' + gid + 'g)"/>' +
      '<circle cx="110" cy="66" r="13" fill="' + body.skin + '" stroke="' + body.line + '" stroke-width="1.6" class="grow-orb"/>' +
      '<path d="M96,66 a14,14 0 1,1 14,14 a10,10 0 1,0 -10,-10" fill="none" stroke="' + glow + '" stroke-width="2" stroke-linecap="round" class="grow-swirl"/>' +
      '</svg>';
  }

  return { CHARACTERS: CHARACTERS, WARDS: WARDS, render: render, chrysalis: chrysalis, GROWTH: GROWTH, next: next, grow: grow };
}));
