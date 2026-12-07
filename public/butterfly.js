'use strict';
/* Macksie butterfly — deterministic generator + SVG renderer.
   Shared by browser and server (UMD): the same configuration always grows
   the same butterfly. Choices are expressive only; Pulse rules live in Core.
   No network, no dependencies. */
(function (root, factory) {
  if (typeof module !== 'undefined' && module.exports) module.exports = factory();
  else root.Butterfly = factory();
}(typeof self !== 'undefined' ? self : this, function () {

  var CHARACTERS = ['dame', 'knight', 'troll'];
  var WARDS = ['hearth', 'lantern', 'bridge'];
  // Provisional seal art directions. Unknown seals (the list is editable)
  // fall back to a hashed accent motif — never an error, never a judgment.
  var SEAL_ART = {
    dame:     { motif: 'sheen',   hue: 42,  note: 'flowing, luminous' },
    knight:   { motif: 'chevron', hue: 210, note: 'geometric, heraldic' },
    troll:    { motif: 'wobble',  hue: 140, note: 'mischievous, irregular' },
    good:     { motif: 'halo',    hue: 48,  note: 'warm arc' },
    bad:      { motif: 'jagged',  hue: 12,  note: 'rough trailing edge' },
    evil:     { motif: 'veins',   hue: 0,   note: 'dark veins' },
    time:     { motif: 'rings',   hue: 200, note: 'clockwork rings' },
    work:     { motif: 'hatch',   hue: 28,  note: 'hammered lines' },
    treasure: { motif: 'coin',    hue: 46,  note: 'metallic accents' },
    lore:     { motif: 'runes',   hue: 280, note: 'manuscript ticks' },
    kin:      { motif: 'links',   hue: 160, note: 'interlocking arcs' },
    liberty:  { motif: 'chain',   hue: 190, note: 'broken-chain dashes' },
  };

  /* SHA-256 (sync, dependency-free) so browser and server grow identical seeds. */
  function rotr(v, n) { return (v >>> n) | (v << (32 - n)); }
  var SHA_K = [0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2];
  function sha256hex(input) {
    var s = unescape(encodeURIComponent(input)), bytes = [], i;
    for (i = 0; i < s.length; i++) bytes.push(s.charCodeAt(i));
    var bitLen = bytes.length * 8;
    bytes.push(0x80);
    while (bytes.length % 64 !== 56) bytes.push(0);
    var hi = Math.floor(bitLen / 4294967296), lo = bitLen >>> 0;
    bytes.push((hi >>> 24) & 255, (hi >>> 16) & 255, (hi >>> 8) & 255, hi & 255,
      (lo >>> 24) & 255, (lo >>> 16) & 255, (lo >>> 8) & 255, lo & 255);
    var H = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    var w = new Array(64), off, a, b, c, d, e, f, g, h, t1, t2;
    for (off = 0; off < bytes.length; off += 64) {
      for (i = 0; i < 16; i++) w[i] = ((bytes[off + i * 4] << 24) | (bytes[off + i * 4 + 1] << 16) | (bytes[off + i * 4 + 2] << 8) | bytes[off + i * 4 + 3]) | 0;
      for (i = 16; i < 64; i++) {
        var s0 = rotr(w[i - 15], 7) ^ rotr(w[i - 15], 18) ^ (w[i - 15] >>> 3);
        var s1 = rotr(w[i - 2], 17) ^ rotr(w[i - 2], 19) ^ (w[i - 2] >>> 10);
        w[i] = (w[i - 16] + s0 + w[i - 7] + s1) | 0;
      }
      a = H[0]; b = H[1]; c = H[2]; d = H[3]; e = H[4]; f = H[5]; g = H[6]; h = H[7];
      for (i = 0; i < 64; i++) {
        var S1 = rotr(e, 6) ^ rotr(e, 11) ^ rotr(e, 25);
        var ch = (e & f) ^ (~e & g);
        t1 = (h + S1 + ch + SHA_K[i] + w[i]) | 0;
        var S0 = rotr(a, 2) ^ rotr(a, 13) ^ rotr(a, 22);
        var maj = (a & b) ^ (a & c) ^ (b & c);
        t2 = (S0 + maj) | 0;
        h = g; g = f; f = e; e = (d + t1) | 0; d = c; c = b; b = a; a = (t1 + t2) | 0;
      }
      H[0] = (H[0] + a) | 0; H[1] = (H[1] + b) | 0; H[2] = (H[2] + c) | 0; H[3] = (H[3] + d) | 0;
      H[4] = (H[4] + e) | 0; H[5] = (H[5] + f) | 0; H[6] = (H[6] + g) | 0; H[7] = (H[7] + h) | 0;
    }
    var out = '';
    for (i = 0; i < 8; i++) {
      var x = H[i] >>> 0;
      out += ('00000000' + x.toString(16)).slice(-8);
    }
    return out;
  }
  // Canonical string is UTF-8 safe: hash the escaped form so every
  // runtime hashes identical bytes.
  function seedOf(canonical) {
    return sha256hex(unescape(encodeURIComponent(canonical)));
  }
  function mulberry32(seedHex) {
    var a = parseInt(seedHex.slice(0, 8), 16) >>> 0;
    return function () {
      a |= 0; a = (a + 0x6D2B79F5) | 0;
      var t = Math.imul(a ^ (a >>> 15), 1 | a);
      t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
  }

  function validate(input, knownSeals) {
    var character = String((input && input.character) || '').trim().toLowerCase();
    var ward = String((input && input.ward) || 'hearth').trim().toLowerCase();
    var seals = Array.isArray(input && input.seals) ? input.seals.map(function (s) { return String(s).trim().toLowerCase(); }) : [];
    if (CHARACTERS.indexOf(character) < 0) return { error: 'Character must be Dame, Knight, or Troll.' };
    if (WARDS.indexOf(ward) < 0) return { error: 'Ward must be Hearth, Lantern, or Bridge.' };
    if (seals.length !== 3) return { error: 'Exactly three Seals are required.' };
    if (new Set(seals).size !== 3) return { error: 'The three Seals must be three different Seals.' };
    var known = knownSeals || Object.keys(SEAL_ART);
    for (var i = 0; i < seals.length; i++) {
      if (known.indexOf(seals[i]) < 0) return { error: 'Unknown Seal: ' + seals[i] + '.' };
    }
    var prefs = (input && input.prefs) || {};
    var motion = String(prefs.motion || 'full');
    if (['full', 'reduced', 'still'].indexOf(motion) < 0) motion = 'full';
    return {
      canonical: {
        character: character, ward: ward, seals: seals.slice().sort(),
        prefs: { motion: motion, simple: prefs.simple === true, darksideOptIn: prefs.darksideOptIn === true },
      },
    };
  }

  var WARD_SHIFT = {
    hearth:  { hue: 8, glow: 1.15, sway: 1.0 },
    lantern: { hue: -18, glow: 1.35, sway: 0.8 },
    bridge:  { hue: 90, glow: 0.9, sway: 1.2 },
  };
  var CHARACTER_BASE = {
    dame:   { shape: 'flowing', span: 86, sweep: 30, curl: 0.9, asym: 0.02, ground: [38, 62, 34], edge: [48, 80, 44], symbol: 'chalice' },
    knight: { shape: 'angular', span: 80, sweep: 22, curl: 0.2, asym: 0.0, ground: [46, 40, 30], edge: [60, 52, 30], symbol: 'shield' },
    troll:  { shape: 'ragged', span: 82, sweep: 38, curl: 0.5, asym: 0.16, ground: [28, 44, 30], edge: [90, 60, 26], symbol: 'eye' },
  };

  function hsl(h, s, l) {
    h = ((Math.round(h) % 360) + 360) % 360;
    return 'hsl(' + h + ',' + Math.max(0, Math.min(100, Math.round(s))) + '%,' + Math.max(0, Math.min(100, Math.round(l))) + '%)';
  }
  function sealHue(seal, rnd) {
    var art = SEAL_ART[seal];
    if (art) return art.hue;
    var h = 0; // unknown (future) seals hash into an accent hue
    for (var i = 0; i < seal.length; i++) h = (h * 31 + seal.charCodeAt(i)) % 360;
    return h;
  }

  function generate(input) {
    var v = validate(input);
    if (v.error) return v;
    var c = v.canonical;
    var key = c.character + '|' + c.ward + '|' + c.seals.join(',');
    var seedHex = seedOf(key);
    var rnd = mulberry32(seedHex);
    var base = CHARACTER_BASE[c.character];
    var shift = WARD_SHIFT[c.ward];
    var sealHues = c.seals.map(function (s) { return sealHue(s, rnd); });
    var accentHue = Math.round((sealHues[0] + sealHues[1] + sealHues[2]) / 3 + shift.hue);
    var jitter = function (amt) { return (rnd() - 0.5) * 2 * amt; };
    var motifs = c.seals.map(function (seal, i) {
      var art = SEAL_ART[seal] || { motif: 'spark', hue: sealHue(seal, rnd), note: 'a new mark' };
      return {
        seal: seal, kind: art.motif, hue: sealHue(seal, rnd),
        size: 0.7 + rnd() * 0.6, rot: Math.round(rnd() * 360),
        ring: 2 + Math.floor(rnd() * 3), slot: i,
      };
    });
    var spec = {
      version: 1, seed: seedHex.slice(0, 16),
      character: c.character, ward: c.ward, seals: c.seals,
      wings: {
        shape: base.shape,
        span: Math.round(base.span + jitter(6)),
        sweep: Math.round(base.sweep + jitter(6)),
        curl: Math.max(0, Math.min(1, base.curl + jitter(0.15))),
        asym: Math.max(0, base.asym + (c.seals.indexOf('troll') >= 0 ? 0.08 : 0) + jitter(0.03)),
        notch: c.character === 'troll' || c.seals.indexOf('bad') >= 0 ? 2 + Math.floor(rnd() * 3) : (rnd() < 0.25 ? 1 : 0),
      },
      palette: {
        ground: hsl(base.ground[0] + shift.hue * 0.4 + jitter(8), base.ground[1], base.ground[2]),
        lower: hsl(base.ground[0] + shift.hue * 0.4 + jitter(8), base.ground[1] - 6, Math.max(8, base.ground[2] - 10)),
        edge: hsl(base.edge[0] + jitter(6), base.edge[1], base.edge[2]),
        accent: hsl(accentHue, 72, 60),
        glow: hsl(accentHue + (c.ward === 'lantern' ? -20 : 10), 85, 62),
        symbol: hsl(accentHue, 60, 72),
      },
      motifs: motifs,
      symbol: base.symbol,
      motion: {
        hz: Math.round((c.character === 'knight' ? 0.9 : c.character === 'dame' ? 1.4 : 1.1) * 10 + jitter(3)) / 10,
        sway: Math.round(shift.sway * (0.8 + rnd() * 0.5) * 100) / 100,
        pulse: Math.round(shift.glow * 100) / 100,
      },
      particles: {
        tint: hsl(accentHue, 70, 65),
        n: c.ward === 'lantern' ? 14 : c.ward === 'hearth' ? 9 : 6,
        seed: Math.floor(rnd() * 1e9),
      },
      darkside: false,
    };
    return { canonical: c, spec: spec };
  }

  function darken(spec) {
    var d = JSON.parse(JSON.stringify(spec));
    d.darkside = true;
    d.palette.ground = 'hsl(20,18%,7%)';
    d.palette.lower = 'hsl(10,22%,5%)';
    d.palette.edge = 'hsl(16,30%,12%)';
    d.palette.accent = 'hsl(18,85%,52%)';
    d.palette.glow = 'hsl(14,90%,46%)';
    d.palette.symbol = 'hsl(20,70%,60%)';
    d.wings.notch = Math.max(d.wings.notch, 3);
    d.motion.hz = Math.round(d.motion.hz * 0.7 * 10) / 10;
    d.particles.tint = 'hsl(16,80%,50%)';
    d.particles.n = 16;
    return d;
  }

  function esc(s) { return String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/"/g, '&quot;'); }
  function wingPath(shape, w, rnd) {
    var span = w.span, sweep = w.sweep, curl = w.curl;
    var top = 80 - sweep, mid = 82, bot = 84 + sweep * 0.7;
    if (shape === 'angular') {
      return 'M100,' + mid + ' L' + (100 + span * 0.55) + ',' + top + ' L' + (100 + span) + ',' + (top + 14) +
        ' L' + (100 + span * 0.9) + ',' + mid + ' L' + (100 + span * 0.72) + ',' + bot + ' L' + (100 + span * 0.3) + ',' + (bot - 6) + ' Z';
    }
    if (shape === 'ragged') {
      var pts = ['M100,' + mid];
      var n = 4 + w.notch, i, x, y;
      for (i = 1; i <= n; i++) {
        x = 100 + (span * i) / n + (rnd() - 0.5) * 14;
        y = top + ((mid - top) * i) / n + (rnd() - 0.5) * 12;
        pts.push('L' + Math.round(x) + ',' + Math.round(y));
      }
      for (i = n; i >= 1; i--) {
        x = 100 + (span * 0.8 * i) / n + (rnd() - 0.5) * 12;
        y = mid + ((bot - mid) * (n - i + 1)) / (n + 1) + (rnd() - 0.5) * 10;
        pts.push('L' + Math.round(x) + ',' + Math.round(y));
      }
      return pts.join(' ') + ' Z';
    }
    var c = Math.round(curl * 22);
    return 'M100,' + mid + ' C' + (100 + span * 0.4) + ',' + (top - c) + ' ' + (100 + span * 0.8) + ',' + (top - c) +
      ' ' + (100 + span) + ',' + (top + 12) + ' C' + (100 + span * 0.95) + ',' + (mid + 4) + ' ' + (100 + span * 0.8) + ',' + (bot - 10) +
      ' ' + (100 + span * 0.55) + ',' + bot + ' C' + (100 + span * 0.55) + ',' + (bot + 2) + ' ' + (100 + span * 0.3) + ',' + (bot + 2) + ' 100,' + (mid + 8) + ' Z';
  }
  function motifSVG(kind, hue, size, rot, ring, dark) {
    var h = function (d, s, l) { return hsl(hue, s, l); };
    var vein = dark ? 'hsl(14,80%,40%)' : h(hue, 45, 30);
    var mark = dark ? 'hsl(20,85%,55%)' : h(hue, 75, 62);
    var soft = dark ? 'hsl(16,60%,30%)' : h(hue, 60, 70);
    var g = '<g transform="rotate(' + rot + ' 138 66)" opacity="0.9">';
    if (kind === 'sheen') g += '<ellipse cx="138" cy="62" rx="' + (16 * size) + '" ry="' + (7 * size) + '" fill="' + soft + '" opacity="0.45"/>';
    else if (kind === 'chevron') g += '<polyline points="128,' + (72 - 6 * size) + ' 138,' + (62 - 6 * size) + ' 148,' + (72 - 6 * size) + '" fill="none" stroke="' + mark + '" stroke-width="2.4"/>';
    else if (kind === 'wobble') g += '<path d="M126,70 q6,-8 12,0 t12,0" fill="none" stroke="' + mark + '" stroke-width="2.2"/>';
    else if (kind === 'halo') g += '<path d="M122,44 a20,12 0 0 1 32,0" fill="none" stroke="' + mark + '" stroke-width="2.4"/>';
    else if (kind === 'jagged') g += '<polyline points="126,86 132,80 138,86 144,80 150,86" fill="none" stroke="' + mark + '" stroke-width="2.2"/>';
    else if (kind === 'veins') g += '<path d="M110,74 L150,60 M118,78 L148,72 M128,80 L150,82" stroke="' + vein + '" stroke-width="1.8"/>';
    else if (kind === 'rings') {
      g += '<circle cx="138" cy="66" r="' + (5 + ring * 2) + '" fill="none" stroke="' + mark + '" stroke-width="1.8"/>';
      g += '<circle cx="138" cy="66" r="' + (2 + ring) + '" fill="none" stroke="' + mark + '" stroke-width="1.4"/>';
      g += '<path d="M138,' + (58 - ring * 2) + ' l0,-4 M138,' + (74 + ring * 2) + ' l0,4" stroke="' + mark + '" stroke-width="1.6"/>';
    }
    else if (kind === 'hatch') g += '<path d="M126,58 l20,22 M132,54 l20,22 M138,52 l16,18" stroke="' + mark + '" stroke-width="1.6"/>';
    else if (kind === 'coin') g += '<circle cx="132" cy="60" r="' + (3.4 * size) + '" fill="' + mark + '"/><circle cx="144" cy="70" r="' + (2.6 * size) + '" fill="' + mark + '" opacity="0.8"/><circle cx="136" cy="78" r="2" fill="' + soft + '"/>';
    else if (kind === 'runes') g += '<path d="M150,52 l4,7 M156,56 l4,7 M146,62 l4,7 M152,68 l4,7" stroke="' + mark + '" stroke-width="1.8"/>';
    else if (kind === 'links') g += '<circle cx="133" cy="66" r="6" fill="none" stroke="' + mark + '" stroke-width="2"/><circle cx="143" cy="66" r="6" fill="none" stroke="' + soft + '" stroke-width="2"/>';
    else if (kind === 'chain') g += '<path d="M124,84 q14,-10 28,-2" fill="none" stroke="' + mark + '" stroke-width="2.4" stroke-dasharray="5 4"/><circle cx="138" cy="79" r="2.2" fill="' + mark + '"/>';
    else g += '<path d="M138,58 l2,5 5,2 -5,2 -2,5 -2,-5 -5,-2 5,-2 Z" fill="' + mark + '"/>';
    return g + '</g>';
  }
  function symbolSVG(symbol, color) {
    if (symbol === 'shield') return '<path d="M100,58 l9,4 v8 c0,7 -4,11 -9,13 c-5,-2 -9,-6 -9,-13 v-8 Z" fill="none" stroke="' + color + '" stroke-width="2.2"/>';
    if (symbol === 'eye') return '<path d="M91,66 q9,-8 18,0 q-9,8 -18,0 Z" fill="none" stroke="' + color + '" stroke-width="2.2"/><circle cx="100" cy="66" r="2.6" fill="' + color + '"/>';
    return '<path d="M94,58 h12 v3 c0,6 -3,9 -6,11 c-3,-2 -6,-5 -6,-11 Z" fill="none" stroke="' + color + '" stroke-width="2.2"/><path d="M96,56 h8" stroke="' + color + '" stroke-width="2"/>';
  }
  function render(spec, opts) {
    var o = opts || {};
    var gid = 'bf' + (o.uid || 'x');
    var rnd = mulberry32(spec.seed + 'render');
    var dark = !!spec.darkside;
    var right = wingPath(spec.wings.shape, spec.wings, rnd);
    var asymShift = Math.round(spec.wings.asym * 30);
    var motifs = spec.motifs.map(function (m) { return motifSVG(m.kind, m.hue, m.size, m.rot, m.ring, dark); }).join('');
    var s = '<svg class="bfly-svg" viewBox="0 0 200 160" role="img" aria-label="' + esc(dark ? 'Black butterfly, wings folded in shadow' : 'Butterfly of ' + spec.character + ', seals ' + spec.seals.join(', ')) + '" xmlns="http://www.w3.org/2000/svg">';
    s += '<defs><radialGradient id="' + gid + 'g" cx="50%" cy="55%" r="55%">' +
      '<stop offset="0%" stop-color="' + spec.palette.glow + '" stop-opacity="0.5"/>' +
      '<stop offset="100%" stop-color="' + spec.palette.glow + '" stop-opacity="0"/></radialGradient>' +
      '<linearGradient id="' + gid + 'w" x1="0" y1="0" x2="1" y2="1">' +
      '<stop offset="0%" stop-color="' + spec.palette.ground + '"/><stop offset="100%" stop-color="' + spec.palette.lower + '"/></linearGradient></defs>';
    s += '<ellipse cx="100" cy="80" rx="92" ry="66" fill="url(#' + gid + 'g)" class="bfly-aura"/>';
    s += '<g class="bfly-flap bfly-flap-r"><g class="bfly-wing bfly-right"><path d="' + right + '" fill="url(#' + gid + 'w)" stroke="' + spec.palette.edge + '" stroke-width="2"/>' + motifs + '</g></g>';
    s += '<g class="bfly-flap bfly-flap-l"><g class="bfly-wing bfly-left" transform="translate(' + (200 + asymShift) + ',0) scale(-1,1)"><path d="' + right + '" fill="url(#' + gid + 'w)" stroke="' + spec.palette.edge + '" stroke-width="2"/>' + motifs + '</g></g>';
    s += symbolSVG(spec.symbol, spec.palette.symbol);
    if (spec.crown) s += '<ellipse cx="100" cy="46" rx="14" ry="5" fill="none" stroke="' + spec.palette.symbol + '" stroke-width="2" opacity="0.9" class="bfly-crown"/>';
    if (spec.ascended) s = s.replace('class="bfly-svg"', 'class="bfly-svg bfly-ascended"');
    s += '<path d="M100,52 C101,64 101,80 100,96 C99,80 99,64 100,52 Z" fill="' + (dark ? 'hsl(20,25%,10%)' : 'hsl(40,25%,22%)') + '"/>';
    s += '<circle cx="100" cy="48" r="4" fill="' + (dark ? 'hsl(20,25%,10%)' : 'hsl(40,25%,22%)') + '"/>';
    s += '<path d="M99,44 C95,36 89,32 84,30 M101,44 C105,36 111,32 116,30" fill="none" stroke="' + spec.palette.edge + '" stroke-width="1.6"/>';
    if (spec.feline) s += '<g class="bfly-feline" stroke="' + spec.palette.edge + '" stroke-width="1.6" stroke-linecap="round"><path d="M93,45 L90,31 L100,38 Z" fill="' + (dark ? 'hsl(20,25%,10%)' : 'hsl(40,25%,22%)') + '"/><path d="M107,45 L110,31 L100,38 Z" fill="' + (dark ? 'hsl(20,25%,10%)' : 'hsl(40,25%,22%)') + '"/><path d="M91,52 L79,49 M91,56 L79,58 M109,52 L121,49 M109,56 L121,58" fill="none"/></g>';
    s += '</svg>';
    return s;
  }

  // Second transformation: the completed First Six crowns the wings.
  // Grander glow, a halo ring, brighter motes — never a rank, score, or
  // verdict. Pure function of the spec; reversible by re-choosing.
  function ascend(spec) {
    var d = JSON.parse(JSON.stringify(spec));
    if (d.ascended) return d;
    d.ascended = true;
    d.motion.pulse = Math.round((d.motion.pulse + 0.35) * 100) / 100;
    d.particles.n = d.particles.n + 8;
    d.crown = true;
    return d;
  }

  // The entrance butterfly keeps its cat: ears and whiskers ride along
  // on the wings. A pure transformation like ascend -- generate never
  // presumes the cat, and wearing it twice changes nothing more.
  function feline(spec) {
    var d = JSON.parse(JSON.stringify(spec));
    if (d.feline) return d;
    d.feline = true;
    return d;
  }

  return {
    CHARACTERS: CHARACTERS, WARDS: WARDS, SEAL_ART: SEAL_ART,
    validate: validate, generate: generate, darken: darken, ascend: ascend, feline: feline, render: render,
    sha256hex: sha256hex, seedOf: seedOf,
  };
}));
