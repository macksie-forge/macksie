import { useEffect, useMemo, useRef, useState } from "react";
import { COLS, cellId, colName, display, evaluateSheet, fromCsv, parseRef, toCsv } from "../../api/sheetFormula";

/* Sheets: tabs of cells that add themselves up. Type a number, words or a
 * formula (=SUM(A1:A9)); arrows and Enter move, typing starts editing, Delete
 * clears, Ctrl+C and Ctrl+V copy blocks to and from other spreadsheets. */

const ROWS = 200;
const blank = () => ({ name: "Sheet 1", cells: {}, fmt: {}, widths: {} });

function parse(body) {
  try {
    const d = JSON.parse(body || "{}");
    if (Array.isArray(d.sheets) && d.sheets.length) return d.sheets.map((s, i) => ({ name: s.name || `Sheet ${i + 1}`, cells: s.cells || {}, fmt: s.fmt || {}, widths: s.widths || {} }));
  } catch { /* a fresh sheet */ }
  return [blank()];
}

function download(name, type, data) {
  const url = URL.createObjectURL(new Blob([data], { type }));
  const a = document.createElement("a");
  a.href = url; a.download = name; a.click();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export default function SheetEditor({ paper, body, readOnly, onChange }) {
  const [sheets, setSheets] = useState(() => parse(body));
  const [tab, setTab] = useState(0);
  const [at, setAt] = useState({ r: 0, c: 0 });
  const [anchor, setAnchor] = useState(null);
  const [editing, setEditing] = useState(null); // text being typed, or null
  const grid = useRef(null);
  const sheet = sheets[Math.min(tab, sheets.length - 1)];
  const shown = useMemo(() => evaluateSheet(sheet.cells), [sheet.cells]);
  const id = cellId(at.r, at.c);

  useEffect(() => { setSheets(parse(body)); }, [paper && paper.id]); // eslint-disable-line react-hooks/exhaustive-deps

  function commit(next) {
    setSheets(next);
    onChange(JSON.stringify({ sheets: next }));
  }
  function setSheet(patch) {
    const next = sheets.map((s, i) => (i === tab ? { ...s, ...patch } : s));
    commit(next);
  }
  function setCell(cid, raw) {
    const cells = { ...sheet.cells };
    if (raw === "" || raw == null) delete cells[cid]; else cells[cid] = raw;
    setSheet({ cells });
  }

  const sel = () => {
    const a = anchor || at;
    return { r0: Math.min(a.r, at.r), r1: Math.max(a.r, at.r), c0: Math.min(a.c, at.c), c1: Math.max(a.c, at.c) };
  };
  const inSel = (r, c) => { const s = sel(); return r >= s.r0 && r <= s.r1 && c >= s.c0 && c <= s.c1; };

  function move(dr, dc, extend) {
    if (extend) setAnchor((a) => a || at); else setAnchor(null);
    setAt((p) => ({ r: Math.max(0, Math.min(ROWS - 1, p.r + dr)), c: Math.max(0, Math.min(COLS - 1, p.c + dc)) }));
  }

  function finish(dr, dc) {
    if (editing != null) setCell(id, editing);
    setEditing(null);
    move(dr, dc, false);
    grid.current && grid.current.focus();
  }

  function fmtSel(patch) {
    if (readOnly) return;
    const s = sel();
    const fmt = { ...sheet.fmt };
    for (let r = s.r0; r <= s.r1; r++) for (let c = s.c0; c <= s.c1; c++) {
      const k = cellId(r, c);
      fmt[k] = { ...(fmt[k] || {}), ...patch };
    }
    setSheet({ fmt });
  }

  function clearSel() {
    const s = sel();
    const cells = { ...sheet.cells };
    for (let r = s.r0; r <= s.r1; r++) for (let c = s.c0; c <= s.c1; c++) delete cells[cellId(r, c)];
    setSheet({ cells });
  }

  function onKey(e) {
    if (editing != null) return;
    const mod = e.ctrlKey || e.metaKey;
    const keys = { ArrowUp: [-1, 0], ArrowDown: [1, 0], ArrowLeft: [0, -1], ArrowRight: [0, 1] };
    if (keys[e.key]) { e.preventDefault(); move(...keys[e.key], e.shiftKey); return; }
    if (e.key === "Enter") { e.preventDefault(); if (!readOnly) setEditing(sheet.cells[id] ?? ""); return; }
    if (e.key === "Tab") { e.preventDefault(); move(0, e.shiftKey ? -1 : 1, false); return; }
    if (e.key === "F2" && !readOnly) { e.preventDefault(); setEditing(sheet.cells[id] ?? ""); return; }
    if ((e.key === "Delete" || e.key === "Backspace") && !readOnly) { e.preventDefault(); clearSel(); return; }
    if (mod && e.key === "b") { e.preventDefault(); fmtSel({ b: !(sheet.fmt[id] && sheet.fmt[id].b) }); return; }
    if (mod && e.key === "d" && !readOnly) {
      e.preventDefault();
      const s = sel(); const cells = { ...sheet.cells };
      for (let c = s.c0; c <= s.c1; c++) {
        const top = sheet.cells[cellId(s.r0, c)];
        for (let r = s.r0 + 1; r <= s.r1; r++) { const v = shift(top, r - s.r0, 0); if (v == null) delete cells[cellId(r, c)]; else cells[cellId(r, c)] = v; }
      }
      setSheet({ cells });
      return;
    }
    if (!mod && e.key.length === 1 && !readOnly) { e.preventDefault(); setEditing(e.key); }
  }

  function onCopy(e) {
    if (editing != null) return;
    const s = sel(); const lines = [];
    for (let r = s.r0; r <= s.r1; r++) {
      const row = [];
      for (let c = s.c0; c <= s.c1; c++) row.push(display(shown[cellId(r, c)] ?? ""));
      lines.push(row.join("\t"));
    }
    e.clipboardData.setData("text/plain", lines.join("\n"));
    e.preventDefault();
  }

  function onPaste(e) {
    if (editing != null || readOnly) return;
    const text = e.clipboardData.getData("text/plain");
    if (!text) return;
    e.preventDefault();
    const cells = { ...sheet.cells };
    text.replace(/\r/g, "").split("\n").forEach((line, dr) => line.split("\t").forEach((v, dc) => {
      const r = at.r + dr, c = at.c + dc;
      if (r < ROWS && c < COLS) { if (v === "") delete cells[cellId(r, c)]; else cells[cellId(r, c)] = v; }
    }));
    setSheet({ cells });
  }

  function addSheet() { const next = [...sheets, { ...blank(), name: `Sheet ${sheets.length + 1}` }]; commit(next); setTab(next.length - 1); }
  function renameSheet(i) { const n = window.prompt("Name this sheet", sheets[i].name); if (n && n.trim()) commit(sheets.map((s, j) => (j === i ? { ...s, name: n.trim().slice(0, 40) } : s))); }
  function removeSheet(i) { if (sheets.length < 2 || !window.confirm(`Remove ${sheets[i].name}?`)) return; const next = sheets.filter((_, j) => j !== i); commit(next); setTab(0); }

  async function importCsv(file) {
    if (!file || readOnly) return;
    setSheet({ cells: fromCsv(await file.text()) });
  }

  function sortBy(desc) {
    if (readOnly) return;
    const s = sel();
    if (s.r1 === s.r0) return;
    const rows = [];
    for (let r = s.r0; r <= s.r1; r++) { const row = []; for (let c = s.c0; c <= s.c1; c++) row.push(sheet.cells[cellId(r, c)]); rows.push({ key: shown[cellId(r, at.c)], row }); }
    rows.sort((a, b) => { const x = a.key ?? "", y = b.key ?? ""; const o = typeof x === "number" && typeof y === "number" ? x - y : String(x).localeCompare(String(y)); return desc ? -o : o; });
    const cells = { ...sheet.cells };
    rows.forEach(({ row }, i) => row.forEach((v, j) => { const k = cellId(s.r0 + i, s.c0 + j); if (v == null) delete cells[k]; else cells[k] = v; }));
    setSheet({ cells });
  }

  const f = sheet.fmt[id] || {};
  const s = sel();
  const selNums = [];
  for (let r = s.r0; r <= s.r1; r++) for (let c = s.c0; c <= s.c1; c++) { const v = shown[cellId(r, c)]; if (typeof v === "number") selNums.push(v); }
  const fmtNum = (v, k) => {
    const ff = sheet.fmt[k] || {};
    if (typeof v !== "number") return display(v);
    if (ff.n === "money") return v.toLocaleString(undefined, { style: "currency", currency: "USD" });
    if (ff.n === "pct") return `${Math.round(v * 10000) / 100}%`;
    if (ff.n === "fixed") return v.toFixed(2);
    return display(v);
  };

  return (
    <div className="office-sheet">
      <div className="office-toolbar" role="toolbar" aria-label="Sheet tools">
        {!readOnly ? <>
          <button type="button" title="Bold (Ctrl+B)" onClick={() => fmtSel({ b: !f.b })}><b>B</b></button>
          <button type="button" title="Italic" onClick={() => fmtSel({ i: !f.i })}><i>I</i></button>
          <button type="button" title="Align left" onClick={() => fmtSel({ a: "left" })}>⯇</button>
          <button type="button" title="Centre" onClick={() => fmtSel({ a: "center" })}>≡</button>
          <button type="button" title="Align right" onClick={() => fmtSel({ a: "right" })}>⯈</button>
          <select aria-label="Number style" value={f.n || ""} onChange={(e) => fmtSel({ n: e.target.value })}>
            <option value="">Number</option><option value="fixed">0.00</option><option value="money">$ Money</option><option value="pct">% Percent</option>
          </select>
          <button type="button" title="Fill colour" onClick={() => fmtSel({ bg: f.bg ? "" : "rgba(94,43,151,.35)" })}>▮ Fill</button>
          <button type="button" title="Sort the selection A to Z by this column" onClick={() => sortBy(false)}>Sort A→Z</button>
          <button type="button" title="Sort Z to A" onClick={() => sortBy(true)}>Z→A</button>
          <button type="button" title="Sum below the selection" onClick={() => { const r = Math.min(ROWS - 1, s.r1 + 1); setCell(cellId(r, s.c0), `=SUM(${cellId(s.r0, s.c0)}:${cellId(s.r1, s.c0)})`); }}>Σ Sum</button>
          <label className="office-file">Open CSV<input type="file" accept=".csv,text/csv" onChange={(e) => importCsv(e.target.files[0])} /></label>
        </> : <span className="office-readonly">Read only</span>}
        <button type="button" onClick={() => download(`${paper ? paper.title : "Sheet"} - ${sheet.name}.csv`, "text/csv", toCsv(sheet.cells, ROWS, COLS))}>Save as CSV</button>
      </div>
      <div className="office-formula">
        <b>{anchor ? `${cellId(s.r0, s.c0)}:${cellId(s.r1, s.c1)}` : id}</b>
        <input
          aria-label="Cell contents"
          readOnly={readOnly}
          value={editing != null ? editing : sheet.cells[id] ?? ""}
          onFocus={() => { if (editing == null && !readOnly) setEditing(sheet.cells[id] ?? ""); }}
          onChange={(e) => setEditing(e.target.value)}
          onKeyDown={(e) => { if (e.key === "Enter") { e.preventDefault(); finish(1, 0); } if (e.key === "Escape") { setEditing(null); grid.current.focus(); } }}
        />
      </div>
      <div className="office-grid-wrap" ref={grid} tabIndex={0} onKeyDown={onKey} onCopy={onCopy} onPaste={onPaste} aria-label="Cells">
        <table className="office-grid">
          <thead><tr><th />{Array.from({ length: COLS }, (_, c) => <th key={c} style={{ width: sheet.widths[c] || 96 }}>{colName(c)}</th>)}</tr></thead>
          <tbody>
            {Array.from({ length: ROWS }, (_, r) => (
              <tr key={r}>
                <th>{r + 1}</th>
                {Array.from({ length: COLS }, (_, c) => {
                  const k = cellId(r, c);
                  const here = r === at.r && c === at.c;
                  const ff = sheet.fmt[k] || {};
                  const v = shown[k];
                  const err = typeof v === "string" && /^#.+[!?]$/.test(v);
                  return (
                    <td
                      key={c}
                      className={`${here ? "at" : ""}${inSel(r, c) ? " sel" : ""}${err ? " err" : ""}`}
                      style={{ fontWeight: ff.b ? 700 : undefined, fontStyle: ff.i ? "italic" : undefined, textAlign: ff.a || (typeof v === "number" ? "right" : "left"), background: ff.bg || undefined }}
                      onMouseDown={(e) => { if (editing != null) finish(0, 0); if (e.shiftKey) setAnchor((a) => a || at); else setAnchor(null); setAt({ r, c }); }}
                      onDoubleClick={() => { if (!readOnly) setEditing(sheet.cells[k] ?? ""); }}
                    >
                      {here && editing != null ? (
                        <input
                          autoFocus
                          className="office-cellin"
                          value={editing}
                          onChange={(e) => setEditing(e.target.value)}
                          onKeyDown={(e) => {
                            if (e.key === "Enter") { e.preventDefault(); finish(e.shiftKey ? -1 : 1, 0); }
                            else if (e.key === "Tab") { e.preventDefault(); finish(0, e.shiftKey ? -1 : 1); }
                            else if (e.key === "Escape") { setEditing(null); grid.current.focus(); }
                          }}
                          onBlur={() => editing != null && finish(0, 0)}
                        />
                      ) : fmtNum(v ?? "", k)}
                    </td>
                  );
                })}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <footer className="office-sheetfoot">
        <nav className="office-tabs" aria-label="Sheets">
          {sheets.map((sh, i) => (
            <button key={i} type="button" className={i === tab ? "on" : ""} onClick={() => setTab(i)} onDoubleClick={() => !readOnly && renameSheet(i)} onContextMenu={(e) => { e.preventDefault(); if (!readOnly) removeSheet(i); }}>{sh.name}</button>
          ))}
          {!readOnly ? <button type="button" onClick={addSheet} title="Add a sheet">+</button> : null}
        </nav>
        {selNums.length > 1 ? <span>Sum {display(selNums.reduce((a, b) => a + b, 0))} · Average {display(selNums.reduce((a, b) => a + b, 0) / selNums.length)} · Count {selNums.length}</span> : <span>Double-click a tab to rename it; right-click to remove it.</span>}
      </footer>
    </div>
  );
}

/* Fill down: move relative references the way every spreadsheet does. */
function shift(raw, dr, dc) {
  if (typeof raw !== "string" || !raw.startsWith("=")) return raw;
  return raw.replace(/(\$?)([A-Z])(\$?)(\d+)/g, (m, dcol, col, drow, row) => {
    const at = parseRef(`${col}${row}`);
    if (!at) return m;
    const c = dcol ? at.c : Math.max(0, Math.min(COLS - 1, at.c + dc));
    const r = drow ? at.r : Math.max(0, at.r + dr);
    return `${dcol}${colName(c)}${drow}${r + 1}`;
  });
}
