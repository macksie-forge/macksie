/* Sheets' formula engine (Office, the Chancery). Macksie's own, small and
 * readable: numbers, text in quotes, cell references (A1, $B$2), ranges
 * (A1:C3), + - * / ^ & comparisons, and the everyday functions. Cycles and
 * bad references show as #CYCLE! and #REF!, never a crash. */

export const COLS = 26;
export const colName = (i) => String.fromCharCode(65 + i);
export const cellId = (r, c) => `${colName(c)}${r + 1}`;

export function parseRef(ref) {
  const m = /^\$?([A-Z])\$?(\d+)$/.exec(String(ref).toUpperCase());
  if (!m) return null;
  return { c: m[1].charCodeAt(0) - 65, r: Number(m[2]) - 1 };
}

class FormulaError extends Error {
  constructor(code) { super(code); this.code = code; }
}

function tokenize(src) {
  const out = [];
  let i = 0;
  while (i < src.length) {
    const ch = src[i];
    if (/\s/.test(ch)) { i++; continue; }
    if (ch === '"') {
      let j = i + 1, s = "";
      while (j < src.length && src[j] !== '"') s += src[j++];
      if (j >= src.length) throw new FormulaError("#ERROR!");
      out.push({ t: "str", v: s }); i = j + 1; continue;
    }
    const num = /^\d+(\.\d+)?([eE][+-]?\d+)?%?/.exec(src.slice(i));
    if (num) {
      let v = parseFloat(num[0]);
      if (num[0].endsWith("%")) v /= 100;
      out.push({ t: "num", v }); i += num[0].length; continue;
    }
    const ref = /^\$?[A-Za-z]\$?\d+(:\$?[A-Za-z]\$?\d+)?/.exec(src.slice(i));
    const name = /^[A-Za-z_][A-Za-z0-9_.]*/.exec(src.slice(i));
    if (ref && !(name && name[0].length > ref[0].length && src[i + name[0].length] === "(")) {
      out.push({ t: "ref", v: ref[0].toUpperCase() }); i += ref[0].length; continue;
    }
    if (name) { out.push({ t: "name", v: name[0].toUpperCase() }); i += name[0].length; continue; }
    const op = /^(<=|>=|<>|[-+*/^&=<>(),:])/.exec(src.slice(i));
    if (op) { out.push({ t: "op", v: op[0] }); i += op[0].length; continue; }
    throw new FormulaError("#ERROR!");
  }
  return out;
}

const num = (v) => {
  if (Array.isArray(v)) v = v[0];
  if (typeof v === "number") return v;
  if (typeof v === "boolean") return v ? 1 : 0;
  if (v === "" || v == null) return 0;
  const n = Number(v);
  if (Number.isNaN(n)) throw new FormulaError("#VALUE!");
  return n;
};
const flat = (args) => args.flat(Infinity);
const nums = (args) => flat(args).filter((v) => typeof v === "number");
const text = (v) => (Array.isArray(v) ? text(v[0]) : v == null ? "" : typeof v === "boolean" ? (v ? "TRUE" : "FALSE") : String(v));

const FUNCS = {
  SUM: (a) => nums(a).reduce((s, x) => s + x, 0),
  AVERAGE: (a) => { const n = nums(a); if (!n.length) throw new FormulaError("#DIV/0!"); return n.reduce((s, x) => s + x, 0) / n.length; },
  MIN: (a) => { const n = nums(a); return n.length ? Math.min(...n) : 0; },
  MAX: (a) => { const n = nums(a); return n.length ? Math.max(...n) : 0; },
  COUNT: (a) => nums(a).length,
  COUNTA: (a) => flat(a).filter((v) => v !== "" && v != null).length,
  ROUND: ([x, d]) => { const p = 10 ** num(d ?? 0); return Math.round(num(x) * p) / p; },
  ABS: ([x]) => Math.abs(num(x)),
  SQRT: ([x]) => { const n = num(x); if (n < 0) throw new FormulaError("#NUM!"); return Math.sqrt(n); },
  POWER: ([x, y]) => num(x) ** num(y),
  MOD: ([x, y]) => { const d = num(y); if (d === 0) throw new FormulaError("#DIV/0!"); return num(x) % d; },
  IF: ([c, a, b]) => (num(c) ? a ?? true : b ?? false),
  AND: (a) => flat(a).every((v) => num(v)),
  OR: (a) => flat(a).some((v) => num(v)),
  NOT: ([x]) => !num(x),
  LEN: ([x]) => text(x).length,
  UPPER: ([x]) => text(x).toUpperCase(),
  LOWER: ([x]) => text(x).toLowerCase(),
  TRIM: ([x]) => text(x).trim().replace(/\s+/g, " "),
  CONCAT: (a) => flat(a).map(text).join(""),
  LEFT: ([x, n]) => text(x).slice(0, num(n ?? 1)),
  RIGHT: ([x, n]) => { const s = text(x); return s.slice(Math.max(0, s.length - num(n ?? 1))); },
  TODAY: () => new Date().toISOString().slice(0, 10),
  SUMIF: ([range, crit, sumRange]) => {
    const r = flat([range]); const s = sumRange ? flat([sumRange]) : r;
    const test = criterion(crit);
    return r.reduce((acc, v, i) => (test(v) ? acc + (typeof s[i] === "number" ? s[i] : 0) : acc), 0);
  },
  COUNTIF: ([range, crit]) => { const test = criterion(crit); return flat([range]).filter(test).length; },
};
FUNCS.CONCATENATE = FUNCS.CONCAT;

function criterion(c) {
  const s = text(c);
  const m = /^(<=|>=|<>|<|>|=)?(.*)$/.exec(s);
  const op = m[1] || "=", rhs = m[2];
  const rn = Number(rhs);
  return (v) => {
    const rhsNum = rhs !== "" && !Number.isNaN(rn);
    if (rhsNum && typeof v !== "number") return op === "<>";
    const isNum = rhsNum;
    const a = isNum ? v : text(v).toLowerCase(), b = isNum ? rn : rhs.toLowerCase();
    switch (op) {
      case "<": return a < b; case ">": return a > b; case "<=": return a <= b; case ">=": return a >= b;
      case "<>": return a !== b; default: return a === b;
    }
  };
}

/* Recursive descent: compare < concat < add < mul < power < unary < atom. */
function parser(tokens, getCell, getRange) {
  let p = 0;
  const peek = () => tokens[p];
  const eat = (v) => { const t = tokens[p]; if (!t || (v && t.v !== v)) throw new FormulaError("#ERROR!"); p++; return t; };
  function compare() {
    let a = concat();
    while (peek() && ["=", "<>", "<", ">", "<=", ">="].includes(peek().v)) {
      const op = eat().v, b = concat();
      const x = typeof a === "number" || typeof b === "number" ? num(a) : text(a), y = typeof a === "number" || typeof b === "number" ? num(b) : text(b);
      a = { "=": x === y, "<>": x !== y, "<": x < y, ">": x > y, "<=": x <= y, ">=": x >= y }[op];
    }
    return a;
  }
  function concat() { let a = add(); while (peek() && peek().v === "&") { eat(); a = text(a) + text(add()); } return a; }
  function add() {
    let a = mul();
    while (peek() && (peek().v === "+" || peek().v === "-")) { const op = eat().v; const b = mul(); a = op === "+" ? num(a) + num(b) : num(a) - num(b); }
    return a;
  }
  function mul() {
    let a = pow();
    while (peek() && (peek().v === "*" || peek().v === "/")) {
      const op = eat().v; const b = pow();
      if (op === "/") { if (num(b) === 0) throw new FormulaError("#DIV/0!"); a = num(a) / num(b); } else a = num(a) * num(b);
    }
    return a;
  }
  function pow() { let a = unary(); while (peek() && peek().v === "^") { eat(); a = num(a) ** num(unary()); } return a; }
  function unary() {
    if (peek() && peek().v === "-") { eat(); return -num(unary()); }
    if (peek() && peek().v === "+") { eat(); return num(unary()); }
    return atom();
  }
  function atom() {
    const t = peek();
    if (!t) throw new FormulaError("#ERROR!");
    if (t.t === "num" || t.t === "str") { p++; return t.v; }
    if (t.t === "ref") { p++; return t.v.includes(":") ? getRange(t.v) : getCell(t.v); }
    if (t.t === "name") {
      p++;
      if (t.v === "TRUE") return true;
      if (t.v === "FALSE") return false;
      const fn = FUNCS[t.v];
      if (!fn) throw new FormulaError("#NAME?");
      eat("(");
      const args = [];
      if (peek() && peek().v !== ")") {
        args.push(compare());
        while (peek() && peek().v === ",") { eat(); args.push(compare()); }
      }
      eat(")");
      return fn(args);
    }
    if (t.v === "(") { eat("("); const v = compare(); eat(")"); return v; }
    throw new FormulaError("#ERROR!");
  }
  return () => { const v = compare(); if (p !== tokens.length) throw new FormulaError("#ERROR!"); return v; };
}

/* Evaluate a whole sheet: `cells` maps "A1" to what was typed. Returns a
 * map of "A1" to its shown value (number, text, boolean, or an #ERROR). */
export function evaluateSheet(cells) {
  const done = new Map();
  const visiting = new Set();
  function valueOf(id) {
    if (done.has(id)) return done.get(id);
    if (visiting.has(id)) throw new FormulaError("#CYCLE!");
    const raw = cells[id];
    let v;
    if (raw == null || raw === "") v = "";
    else if (typeof raw === "string" && raw.startsWith("=")) {
      visiting.add(id);
      try {
        v = parser(tokenize(raw.slice(1)), getCell, getRange)();
        if (Array.isArray(v)) v = v[0] ?? "";
        if (typeof v === "number" && !Number.isFinite(v)) v = "#NUM!";
      } catch (e) {
        if (e.code === "#CYCLE!") { visiting.delete(id); throw e; }
        v = e.code || "#ERROR!";
      }
      visiting.delete(id);
    } else {
      const n = Number(raw);
      v = String(raw).trim() !== "" && !Number.isNaN(n) ? n : raw;
    }
    done.set(id, v);
    return v;
  }
  function getCell(ref) {
    const at = parseRef(ref);
    if (!at) throw new FormulaError("#REF!");
    const v = valueOf(cellId(at.r, at.c));
    if (typeof v === "string" && v.startsWith("#") && v.endsWith("!")) throw new FormulaError(v);
    return v;
  }
  function getRange(range) {
    const [a, b] = range.split(":").map(parseRef);
    if (!a || !b) throw new FormulaError("#REF!");
    const out = [];
    for (let r = Math.min(a.r, b.r); r <= Math.max(a.r, b.r); r++) {
      for (let c = Math.min(a.c, b.c); c <= Math.max(a.c, b.c); c++) out.push(getCell(cellId(r, c)));
    }
    return out;
  }
  const shown = {};
  for (const id of Object.keys(cells)) {
    try { shown[id] = valueOf(id); }
    catch (e) { shown[id] = e.code || "#ERROR!"; done.set(id, shown[id]); }
  }
  return shown;
}

export function display(v) {
  if (typeof v === "number") return Number.isInteger(v) ? String(v) : String(Math.round(v * 1e10) / 1e10);
  if (typeof v === "boolean") return v ? "TRUE" : "FALSE";
  return v == null ? "" : String(v);
}

/* CSV in and out, so a sheet travels to and from every other spreadsheet. */
export function toCsv(cells, rows, cols) {
  const shown = evaluateSheet(cells);
  const lines = [];
  for (let r = 0; r < rows; r++) {
    const row = [];
    for (let c = 0; c < cols; c++) {
      const s = display(shown[cellId(r, c)] ?? "");
      row.push(/[",\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s);
    }
    lines.push(row.join(","));
  }
  while (lines.length && /^,*$/.test(lines[lines.length - 1])) lines.pop();
  return lines.join("\n");
}

export function fromCsv(textIn) {
  const cells = {};
  let r = 0, c = 0, cur = "", q = false;
  const push = () => { if (cur !== "" && c < COLS) cells[cellId(r, c)] = cur; cur = ""; c++; };
  for (let i = 0; i < textIn.length; i++) {
    const ch = textIn[i];
    if (q) {
      if (ch === '"' && textIn[i + 1] === '"') { cur += '"'; i++; }
      else if (ch === '"') q = false;
      else cur += ch;
    } else if (ch === '"') q = true;
    else if (ch === ",") push();
    else if (ch === "\n") { push(); r++; c = 0; }
    else if (ch !== "\r") cur += ch;
  }
  if (cur !== "" || c > 0) push();
  return cells;
}
