"use strict";
/* qr.js — a compact QR Code encoder (byte mode, error level M,
 * versions 1-10), written for Macksie so the Bank face can draw a
 * Bitcoin QR from the address string alone, with no network calls
 * and no outside library. Modelled on the QR specification's
 * standard construction (the same one Nayuki's qrcodegen and the
 * segno library implement); validated module-for-module against
 * segno during the run-14 lane D work.
 *
 * API:
 *   qrEncode(text) -> { version, size, modules } | null
 *     modules: array of rows, each an array of 0 (light) / 1 (dark),
 *     WITHOUT the quiet zone. null when the text does not fit.
 *   qrSvgPath(text, scale?) -> { size, path } | null
 *     an SVG path string drawing every dark module, for use with a
 *     light rect behind it (the caller adds the quiet zone).
 * Works as a CommonJS module and as a browser global (MacksieQr).
 */

/* ---- Galois field GF(256), primitive polynomial 0x11D ---- */
const QR_EXP = new Array(512);
const QR_LOG = new Array(256);
(function initGf() {
  let x = 1;
  for (let i = 0; i < 255; i++) {
    QR_EXP[i] = x;
    QR_LOG[x] = i;
    x <<= 1;
    if (x & 0x100) x ^= 0x11d;
  }
  for (let i = 255; i < 512; i++) QR_EXP[i] = QR_EXP[i - 255];
})();

function qrGfMultiply(a, b) {
  return a === 0 || b === 0 ? 0 : QR_EXP[QR_LOG[a] + QR_LOG[b]];
}

/* Reed-Solomon divisor of the given degree (coefficients, highest first, leading 1 omitted). */
function qrRsDivisor(degree) {
  const result = new Array(degree).fill(0);
  result[degree - 1] = 1;
  let root = 1;
  for (let i = 0; i < degree; i++) {
    for (let j = 0; j < result.length; j++) {
      result[j] = qrGfMultiply(result[j], root);
      if (j + 1 < result.length) result[j] ^= result[j + 1];
    }
    root = qrGfMultiply(root, 0x02);
  }
  return result;
}

function qrRsRemainder(data, divisor) {
  const result = new Array(divisor.length).fill(0);
  for (const b of data) {
    const factor = b ^ result.shift();
    result.push(0);
    divisor.forEach((coef, i) => {
      result[i] ^= qrGfMultiply(coef, factor);
    });
  }
  return result;
}

/* ---- Capacity tables, error level M, versions 1..10 ---- */
/* [ecCodewordsPerBlock, [[blocks, dataCodewordsEach], ...group2]] */
const QR_M_TABLE = [
  null,
  [10, [[1, 16]]],
  [16, [[1, 28]]],
  [26, [[1, 44]]],
  [18, [[2, 32]]],
  [24, [[2, 43]]],
  [16, [[4, 27]]],
  [18, [[4, 31]]],
  [22, [[2, 38], [2, 39]]],
  [22, [[3, 36], [2, 37]]],
  [26, [[4, 43], [1, 44]]],
];
const QR_TOTAL_CODEWORDS = [0, 26, 44, 70, 100, 134, 172, 196, 242, 292, 346];
const QR_ALIGNMENT = [
  [], [], [6, 18], [6, 22], [6, 26], [6, 30], [6, 34],
  [6, 22, 38], [6, 24, 42], [6, 26, 46], [6, 28, 50],
];
const QR_REMAINDER_BITS = [0, 0, 7, 7, 7, 7, 7, 0, 0, 0, 0];

function qrDataCapacityBytes(version) {
  const [, groups] = QR_M_TABLE[version];
  let dataCodewords = 0;
  for (const [blocks, each] of groups) dataCodewords += blocks * each;
  const countBits = version <= 9 ? 8 : 16;
  return Math.floor((dataCodewords * 8 - 4 - countBits) / 8);
}

/* ---- Bit buffer ---- */
function qrBits() {
  return {
    bits: [],
    push(value, length) {
      for (let i = length - 1; i >= 0; i--) this.bits.push((value >>> i) & 1);
    },
  };
}

function qrBuildDataCodewords(bytes, version) {
  const [, groups] = QR_M_TABLE[version];
  let dataCodewords = 0;
  for (const [blocks, each] of groups) dataCodewords += blocks * each;
  const capacityBits = dataCodewords * 8;
  const buf = qrBits();
  buf.push(0x4, 4); // byte mode
  buf.push(bytes.length, version <= 9 ? 8 : 16);
  for (const b of bytes) buf.push(b, 8);
  buf.push(0, Math.min(4, capacityBits - buf.bits.length)); // terminator
  // Pad to the codeword boundary the way the reference encoders do:
  // 1-8 zero bits (a whole zero byte when already aligned), never
  // past capacity. Decoders read exactly the counted bytes, so the
  // padded tail is inert either way; matching the reference keeps
  // this encoder byte-identical to it.
  if (buf.bits.length < capacityBits) buf.push(0, 8 - (buf.bits.length % 8));
  const out = [];
  for (let i = 0; i < buf.bits.length; i += 8) {
    let byte = 0;
    for (let j = 0; j < 8; j++) byte = (byte << 1) | buf.bits[i + j];
    out.push(byte);
  }
  for (let pad = 0xec; out.length < dataCodewords; pad = pad === 0xec ? 0x11 : 0xec) out.push(pad);
  return out;
}

function qrAddEccAndInterleave(data, version) {
  const [ecLength, groups] = QR_M_TABLE[version];
  const divisor = qrRsDivisor(ecLength);
  const blocks = [];
  let offset = 0;
  for (const [count, each] of groups) {
    for (let i = 0; i < count; i++) {
      const block = data.slice(offset, offset + each);
      offset += each;
      const ecc = qrRsRemainder(block, divisor);
      blocks.push({ data: block, ecc });
    }
  }
  const out = [];
  const maxData = Math.max(...blocks.map((b) => b.data.length));
  for (let i = 0; i < maxData; i++) {
    for (const b of blocks) if (i < b.data.length) out.push(b.data[i]);
  }
  for (let i = 0; i < ecLength; i++) {
    for (const b of blocks) out.push(b.ecc[i]);
  }
  return out;
}

/* ---- Matrix drawing ---- */
function qrNewMatrix(version) {
  const size = version * 4 + 17;
  const modules = Array.from({ length: size }, () => new Array(size).fill(0));
  const isFunction = Array.from({ length: size }, () => new Array(size).fill(false));
  return { size, modules, isFunction };
}

function qrSet(ctx, x, y, dark) {
  if (0 <= x && x < ctx.size && 0 <= y && y < ctx.size) {
    ctx.modules[y][x] = dark ? 1 : 0;
    ctx.isFunction[y][x] = true;
  }
}

function qrDrawFunctionPatterns(ctx, version) {
  const { size } = ctx;
  // Timing patterns
  for (let i = 0; i < size; i++) {
    qrSet(ctx, 6, i, i % 2 === 0);
    qrSet(ctx, i, 6, i % 2 === 0);
  }
  // Finder patterns
  const drawFinder = (x, y) => {
    for (let dy = -4; dy <= 4; dy++) {
      for (let dx = -4; dx <= 4; dx++) {
        const dist = Math.max(Math.abs(dx), Math.abs(dy));
        qrSet(ctx, x + dx, y + dy, dist !== 2 && dist !== 4);
      }
    }
  };
  drawFinder(3, 3);
  drawFinder(size - 4, 3);
  drawFinder(3, size - 4);
  // Alignment patterns
  const centers = QR_ALIGNMENT[version];
  for (const y of centers) {
    for (const x of centers) {
      // Skip overlaps with finder patterns
      const nearCorner = (x < 10 && y < 10) || (x > size - 11 && y < 10) || (x < 10 && y > size - 11);
      if (nearCorner && ((x === 6 && y === 6) || (x === 6 && y === size - 7) || (x === size - 7 && y === 6))) continue;
      let overlaps = false;
      // A centre overlaps a finder when it sits inside a finder square
      for (const [fx, fy] of [[3, 3], [size - 4, 3], [3, size - 4]]) {
        if (Math.abs(x - fx) <= 4 && Math.abs(y - fy) <= 4) overlaps = true;
      }
      if (overlaps) continue;
      for (let dy = -2; dy <= 2; dy++) {
        for (let dx = -2; dx <= 2; dx++) {
          qrSet(ctx, x + dx, y + dy, Math.max(Math.abs(dx), Math.abs(dy)) !== 1);
        }
      }
    }
  }
  // Dark module
  qrSet(ctx, 8, size - 8, true);
}

function qrDrawFormatBits(ctx, mask) {
  const { size } = ctx;
  // Error level M = 0b00; BCH(15,5) with generator 0x537, xor mask 0x5412
  const data = (0b00 << 3) | mask;
  let rem = data;
  for (let i = 0; i < 10; i++) rem = (rem << 1) ^ ((rem >>> 9) * 0x537);
  const bits = ((data << 10) | rem) ^ 0x5412;
  const get = (i) => ((bits >>> i) & 1) !== 0;
  // First copy, around the top-left finder
  for (let i = 0; i <= 5; i++) qrSet(ctx, 8, i, get(i));
  qrSet(ctx, 8, 7, get(6));
  qrSet(ctx, 8, 8, get(7));
  qrSet(ctx, 7, 8, get(8));
  for (let i = 9; i < 15; i++) qrSet(ctx, 14 - i, 8, get(i));
  // Second copy, split along the other two finders
  for (let i = 0; i < 8; i++) qrSet(ctx, size - 1 - i, 8, get(i));
  for (let i = 8; i < 15; i++) qrSet(ctx, 8, size - 15 + i, get(i));
}

function qrDrawVersionBits(ctx, version) {
  if (version < 7) return;
  let rem = version;
  for (let i = 0; i < 12; i++) rem = (rem << 1) ^ ((rem >>> 11) * 0x1f25);
  const bits = (version << 12) | rem;
  const { size } = ctx;
  for (let i = 0; i < 18; i++) {
    const dark = ((bits >>> i) & 1) !== 0;
    qrSet(ctx, Math.floor(i / 3), i % 3 + size - 11, dark);
    qrSet(ctx, i % 3 + size - 11, Math.floor(i / 3), dark);
  }
}

function qrPlaceData(ctx, codewords, version) {
  const { size } = ctx;
  const bits = [];
  for (const b of codewords) for (let i = 7; i >= 0; i--) bits.push((b >>> i) & 1);
  for (let i = 0; i < QR_REMAINDER_BITS[version]; i++) bits.push(0);
  let idx = 0;
  for (let right = size - 1; right >= 1; right -= 2) {
    if (right === 6) right = 5;
    for (let vert = 0; vert < size; vert++) {
      for (let j = 0; j < 2; j++) {
        const x = right - j;
        const upward = ((right + 1) & 2) === 0;
        const y = upward ? size - 1 - vert : vert;
        if (!ctx.isFunction[y][x] && idx < bits.length) {
          ctx.modules[y][x] = bits[idx];
          idx++;
        }
      }
    }
  }
}

function qrApplyMask(ctx, mask) {
  const { size } = ctx;
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      if (ctx.isFunction[y][x]) continue;
      let invert = false;
      switch (mask) {
        case 0: invert = (x + y) % 2 === 0; break;
        case 1: invert = y % 2 === 0; break;
        case 2: invert = x % 3 === 0; break;
        case 3: invert = (x + y) % 3 === 0; break;
        case 4: invert = (Math.floor(x / 3) + Math.floor(y / 2)) % 2 === 0; break;
        case 5: invert = ((x * y) % 2) + ((x * y) % 3) === 0; break;
        case 6: invert = (((x * y) % 2) + ((x * y) % 3)) % 2 === 0; break;
        case 7: invert = (((x + y) % 2) + ((x * y) % 3)) % 2 === 0; break;
      }
      if (invert) ctx.modules[y][x] ^= 1;
    }
  }
}

function qrPenalty(ctx) {
  const { size, modules } = ctx;
  let score = 0;
  // Rule 1: runs of 5+ in rows and columns
  for (let y = 0; y < size; y++) {
    let run = 1;
    for (let x = 1; x < size; x++) {
      if (modules[y][x] === modules[y][x - 1]) { run++; if (run === 5) score += 3; else if (run > 5) score += 1; }
      else run = 1;
    }
  }
  for (let x = 0; x < size; x++) {
    let run = 1;
    for (let y = 1; y < size; y++) {
      if (modules[y][x] === modules[y - 1][x]) { run++; if (run === 5) score += 3; else if (run > 5) score += 1; }
      else run = 1;
    }
  }
  // Rule 2: 2x2 blocks
  for (let y = 0; y < size - 1; y++) {
    for (let x = 0; x < size - 1; x++) {
      const v = modules[y][x];
      if (modules[y][x + 1] === v && modules[y + 1][x] === v && modules[y + 1][x + 1] === v) score += 3;
    }
  }
  // Rule 3: finder-like patterns 1011101 with a 4-module light run on either side
  const pattern = [1, 0, 1, 1, 1, 0, 1];
  const matchesAt = (line, i) => pattern.every((v, j) => line[i + j] === v);
  const lightRun = (line, from, step) => {
    let n = 0;
    for (let i = from; i >= 0 && i < line.length && line[i] === 0 && n < 4; i += step) n++;
    return n >= 4;
  };
  const scanLine = (line) => {
    for (let i = 0; i + 7 <= line.length; i++) {
      if (matchesAt(line, i) && (lightRun(line, i - 1, -1) || lightRun(line, i + 7, 1))) score += 40;
    }
  };
  for (let y = 0; y < size; y++) scanLine(modules[y]);
  for (let x = 0; x < size; x++) scanLine(modules.map((row) => row[x]));
  // Rule 4: dark ratio
  let dark = 0;
  for (const row of modules) for (const v of row) dark += v;
  const total = size * size;
  const k = Math.ceil(Math.abs(dark * 20 - total * 10) / total) - 1;
  if (k > 0) score += k * 10;
  return score;
}

function qrEncodeWithMask(text, mask) {
  const bytes = Array.from(new TextEncoder().encode(text));
  let version = 0;
  for (let v = 1; v <= 10; v++) {
    if (bytes.length <= qrDataCapacityBytes(v)) { version = v; break; }
  }
  if (version === 0) return null;
  const data = qrBuildDataCodewords(bytes, version);
  const codewords = qrAddEccAndInterleave(data, version);
  const ctx = qrNewMatrix(version);
  qrDrawFunctionPatterns(ctx, version);
  // Reserve format-bit cells so data placement skips them: draw with mask 0 first
  qrDrawFormatBits(ctx, 0);
  qrDrawVersionBits(ctx, version);
  qrPlaceData(ctx, codewords, version);
  if (mask != null) {
    qrApplyMask(ctx, mask);
    qrDrawFormatBits(ctx, mask);
  }
  return { version, size: ctx.size, modules: ctx.modules, ctx };
}

function qrEncode(text) {
  let best = null;
  for (let mask = 0; mask < 8; mask++) {
    const candidate = qrEncodeWithMask(text, mask);
    if (!candidate) return null;
    const score = qrPenalty(candidate.ctx);
    if (!best || score < best.score) best = { ...candidate, score };
  }
  return { version: best.version, size: best.size, modules: best.modules };
}

function qrSvgPath(text) {
  const encoded = qrEncode(text);
  if (!encoded) return null;
  const { size, modules } = encoded;
  let path = "";
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      if (modules[y][x]) path += `M${x} ${y}h1v1h-1z`;
    }
  }
  return { size, path };
}

const MacksieQr = { encode: qrEncode, encodeWithMask: qrEncodeWithMask, svgPath: qrSvgPath };
if (typeof window !== "undefined") window.MacksieQr = MacksieQr;
if (typeof module !== "undefined" && module.exports) module.exports = MacksieQr;
