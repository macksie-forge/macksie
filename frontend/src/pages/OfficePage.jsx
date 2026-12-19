import { useCallback, useEffect, useState } from "react";
import { coreRequest } from "../api/coreClient";
import usePaper, { STATE_WORDS } from "../components/office/usePaper";
import DocEditor from "../components/office/DocEditor";
import SheetEditor from "../components/office/SheetEditor";
import SlidesEditor from "../components/office/SlidesEditor";
import "../styles/OfficePage.css";

/* Office, the Chancery: Docs, Sheets and Slides, kept on your own house.
 * One page per kind (#/docs, #/sheets, #/slides); a paper opens in place. */

const KINDS = {
  doc: { word: "Docs", one: "doc", line: "Letters, reports and stories.", icon: "📄" },
  sheet: { word: "Sheets", one: "sheet", line: "Budgets, lists and numbers that add themselves up.", icon: "▦" },
  slides: { word: "Slides", one: "deck", line: "Talks and shows, presented full screen.", icon: "▭" },
};
const json = (method, body) => ({ method, headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });
const when = (s) => { const d = new Date(s * 1000); return d.toDateString() === new Date().toDateString() ? d.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" }) : d.toLocaleDateString(); };

function ShareBox({ paper, onDone }) {
  const [name, setName] = useState("");
  const [level, setLevel] = useState("edit");
  const [shared, setShared] = useState(paper.shared || {});
  const [note, setNote] = useState("");
  async function set(who, lvl) {
    setNote("");
    try {
      const r = await coreRequest(`/api/v1/office/${paper.id}/share`, json("POST", { with: who, level: lvl }));
      setShared(r.paper.shared || {});
      setName("");
    } catch (e) { setNote(String(e.message || e)); }
  }
  return (
    <div className="office-share" role="dialog" aria-label="Share">
      <h3>Share “{paper.title}”</h3>
      <p>Only the Kin you name here can open it. Take it back any time.</p>
      <form onSubmit={(e) => { e.preventDefault(); if (name.trim()) set(name.trim(), level); }}>
        <input value={name} placeholder="Member name" onChange={(e) => setName(e.target.value)} />
        <select value={level} onChange={(e) => setLevel(e.target.value)}><option value="edit">Can edit</option><option value="read">Can read</option></select>
        <button type="submit" className="primary">Share</button>
      </form>
      <ul>
        {Object.entries(shared).map(([who, lvl]) => (
          <li key={who}><b>{who}</b> <span>{lvl === "edit" ? "can edit" : "can read"}</span><button type="button" onClick={() => set(who, "none")}>Take back</button></li>
        ))}
        {Object.keys(shared).length === 0 ? <li className="office-quiet">Nobody else yet.</li> : null}
      </ul>
      {note ? <p className="office-note">{note}</p> : null}
      <button type="button" onClick={onDone}>Done</button>
    </div>
  );
}

function Editor({ id, onBack }) {
  const p = usePaper(id);
  const [sharing, setSharing] = useState(false);
  useEffect(() => { if (p.paper) document.title = `${p.paper.title} · Office · Macksie`; }, [p.paper]);
  if (p.state === "error" && !p.paper) return <main className="office-page"><button type="button" onClick={onBack}>← Back</button><p className="office-note">{p.note}</p></main>;
  if (!p.paper || p.body == null) return <main className="office-page"><p className="office-quiet">Opening...</p></main>;
  const Edit = p.paper.kind === "sheet" ? SheetEditor : p.paper.kind === "slides" ? SlidesEditor : DocEditor;
  return (
    <main className={`office-page office-open kind-${p.paper.kind}`}>
      <header className="office-bar">
        <button type="button" onClick={async () => { await p.flush(); onBack(); }} aria-label="Back to the list">←</button>
        <input className="office-title" value={p.paper.title} readOnly={p.readOnly} maxLength={200} onChange={(e) => p.rename(e.target.value)} aria-label="Title" />
        <span className={`office-state s-${p.state}`}>{STATE_WORDS[p.state]}</span>
        {p.state === "conflict" ? <button type="button" onClick={p.reload}>Load their changes</button> : null}
        {p.paper.access === "owner" ? <button type="button" onClick={() => setSharing(true)}>Share</button> : <span className="office-quiet">{p.paper.owner}'s</span>}
      </header>
      {sharing ? <ShareBox paper={p.paper} onDone={() => setSharing(false)} /> : null}
      <Edit paper={p.paper} body={p.body} readOnly={p.readOnly} onChange={p.change} />
    </main>
  );
}

export default function OfficePage({ kind = "doc" }) {
  const k = KINDS[kind] ? kind : "doc";
  const [papers, setPapers] = useState(null);
  const [open, setOpen] = useState(() => new URLSearchParams(window.location.hash.split("?")[1] || "").get("open"));
  const [query, setQuery] = useState("");
  const [note, setNote] = useState("");

  const load = useCallback(async () => {
    try { const r = await coreRequest(`/api/v1/office?kind=${k}`); setPapers(r.papers || []); setNote(""); }
    catch (e) { setPapers([]); setNote(/40[13]|Sign in/.test(String(e.message)) ? "Sign in to keep your papers." : String(e.message || e)); }
  }, [k]);
  useEffect(() => { document.title = `${KINDS[k].word} · Office · Macksie`; if (!open) load(); }, [k, open, load]);

  async function make() {
    try {
      const r = await coreRequest("/api/v1/office", json("POST", { kind: k, title: `Untitled ${KINDS[k].one}`, body: "" }));
      setOpen(r.paper.id);
    } catch (e) { setNote(String(e.message || e)); }
  }
  async function remove(p) {
    if (!window.confirm(`Remove “${p.title}” for good?`)) return;
    try { await coreRequest(`/api/v1/office/${p.id}`, { method: "DELETE" }); load(); }
    catch (e) { setNote(String(e.message || e)); }
  }

  if (open) return <Editor id={open} onBack={() => { setOpen(null); load(); }} />;
  const shown = (papers || []).filter((p) => !query || p.title.toLowerCase().includes(query.toLowerCase()));
  return (
    <main className="office-page">
      <header className="office-head">
        <span>OFFICE · THE CHANCERY</span>
        <h1>{KINDS[k].word}</h1>
        <p>{KINDS[k].line} Kept on your own house, shared only with the Kin you name.</p>
        <nav className="office-kinds">
          {Object.entries(KINDS).map(([key, v]) => <a key={key} href={`#/${key === "doc" ? "docs" : key === "sheet" ? "sheets" : "slides"}`} className={key === k ? "on" : ""}>{v.icon} {v.word}</a>)}
        </nav>
      </header>
      <div className="office-listbar">
        <button type="button" className="primary" onClick={make}>+ New {KINDS[k].one}</button>
        <input value={query} placeholder={`Search your ${KINDS[k].word.toLowerCase()}`} onChange={(e) => setQuery(e.target.value)} />
      </div>
      {note ? <p className="office-note">{note}</p> : null}
      {papers === null ? <p className="office-quiet">Looking...</p> : null}
      {papers && shown.length === 0 && !note ? <p className="office-quiet">No {KINDS[k].word.toLowerCase()} yet. Make your first one.</p> : null}
      <ul className="office-list">
        {shown.map((p) => (
          <li key={p.id}>
            <button type="button" className="office-item" onClick={() => setOpen(p.id)}>
              <span className="office-icon" aria-hidden="true">{KINDS[p.kind].icon}</span>
              <span><b>{p.title}</b><small>{p.access === "owner" ? (Object.keys(p.shared || {}).length ? `Shared with ${Object.keys(p.shared).length}` : "Only you") : `${p.owner}'s, you can ${p.access}`} · {when(p.updatedAt)}</small></span>
            </button>
            {p.access === "owner" ? <button type="button" className="office-remove" onClick={() => remove(p)} aria-label={`Remove ${p.title}`}>Remove</button> : null}
          </li>
        ))}
      </ul>
    </main>
  );
}
