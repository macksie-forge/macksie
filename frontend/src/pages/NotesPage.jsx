import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { coreRequest } from "../api/coreClient";
import "../styles/NotesPage.css";

/* Notes (Office · The Chancery): quick notes and checklists, kept on your
 * own home server. Pin, colour, label, archive, search. Saves as you type. */

const COLOURS = [
  ["plain", "Plain"], ["violet", "Violet"], ["rose", "Rose"], ["amber", "Amber"],
  ["moss", "Moss"], ["sky", "Sky"], ["slate", "Slate"], ["gold", "Gold"],
];

const send = (method, body) => ({ method, headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });

function draftOf(note) {
  return {
    title: note.title || "", body: note.body || "", items: note.items || [], colour: note.colour || "plain",
    labels: note.labels || [], pinned: Boolean(note.pinned), archived: Boolean(note.archived),
  };
}

function Editor({ note, onSaved, onRemoved, onClose }) {
  const [d, setD] = useState(() => draftOf(note));
  const [state, setState] = useState("Saved");
  const [labelText, setLabelText] = useState("");
  const timer = useRef(null);
  const first = useRef(true);

  useEffect(() => {
    if (first.current) { first.current = false; return undefined; }
    setState("Saving...");
    clearTimeout(timer.current);
    timer.current = setTimeout(async () => {
      try {
        const r = await coreRequest(`/api/v1/notes/${encodeURIComponent(note.id)}`, send("PUT", d));
        onSaved(r.note);
        setState("Saved");
      } catch (e) { setState(String(e.message || e)); }
    }, 600);
    return () => clearTimeout(timer.current);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [d]);

  const setItem = (i, patch) => setD({ ...d, items: d.items.map((it, j) => (j === i ? { ...it, ...patch } : it)) });
  const addLabel = () => {
    const l = labelText.trim().toLowercase();
    if (l && !d.labels.includes(l)) setD({ ...d, labels: [...d.labels, l] });
    setLabelText("");
  };

  return (
    <div className="notes-editor-wrap" role="dialog" aria-label="Edit note" onClick={(e) => { if (e.target === e.currentTarget) onClose(); }}>
      <article className={`notes-editor colour-${d.colour}`}>
        <input className="notes-title" value={d.title} placeholder="Title" maxLength={200} onChange={(e) => setD({ ...d, title: e.target.value })} autoFocus />
        <textarea className="notes-body" value={d.body} placeholder="Write here" onChange={(e) => setD({ ...d, body: e.target.value })} />
        <div className="notes-items">
          {d.items.map((it, i) => (
            <label key={i} className={it.done ? "done" : ""}>
              <input type="checkbox" checked={it.done} onChange={(e) => setItem(i, { done: e.target.checked })} />
              <input value={it.text} maxLength={500} onChange={(e) => setItem(i, { text: e.target.value })}
                onKeyDown={(e) => { if (e.key === "Enter") { e.preventDefault(); setD({ ...d, items: [...d.items.slice(0, i + 1), { text: "", done: false }, ...d.items.slice(i + 1)] }); } }} />
              <button type="button" aria-label="Remove line" onClick={() => setD({ ...d, items: d.items.filter((_, j) => j !== i) })}>×</button>
            </label>
          ))}
          <button type="button" className="notes-add-line" onClick={() => setD({ ...d, items: [...d.items, { text: "", done: false }] })}>+ Checklist line</button>
        </div>
        <div className="notes-labels">
          {d.labels.map((l) => <span key={l}>{l}<button type="button" aria-label={`Remove ${l}`} onClick={() => setD({ ...d, labels: d.labels.filter((x) => x !== l) })}>×</button></span>)}
          <input value={labelText} placeholder="Add a label" maxLength={40} onChange={(e) => setLabelText(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") { e.preventDefault(); addLabel(); } }} onBlur={addLabel} />
        </div>
        <footer>
          <div className="notes-colours" role="radiogroup" aria-label="Colour">
            {COLOURS.map(([key, name]) => <button key={key} type="button" title={name} aria-label={name} className={`swatch colour-${key}${d.colour === key ? " on" : ""}`} onClick={() => setD({ ...d, colour: key })} />)}
          </div>
          <button type="button" onClick={() => setD({ ...d, pinned: !d.pinned })}>{d.pinned ? "Unpin" : "Pin"}</button>
          <button type="button" onClick={() => setD({ ...d, archived: !d.archived })}>{d.archived ? "Bring back" : "Archive"}</button>
          <button type="button" onClick={async () => { if (!window.confirm("Remove this note for good?")) return; await coreRequest(`/api/v1/notes/${encodeURIComponent(note.id)}`, { method: "DELETE" }); onRemoved(note.id); }}>Remove</button>
          <span className="notes-state">{state}</span>
          <button type="button" className="primary" onClick={onClose}>Done</button>
        </footer>
      </article>
    </div>
  );
}

export default function NotesPage() {
  const [notes, setNotes] = useState(null);
  const [query, setQuery] = useState("");
  const [archived, setArchived] = useState(false);
  const [label, setLabel] = useState("");
  const [open, setOpen] = useState(null);
  const [note, setNote] = useState("");
  const [quick, setQuick] = useState("");

  const load = useCallback(async () => {
    try {
      const r = await coreRequest(`/api/v1/notes?q=${encodeURIComponent(query)}&archived=${archived}`);
      setNotes(r.notes || []);
      setNote("");
    } catch (e) {
      setNotes([]);
      setNote(/40[13]/.test(String(e.message)) ? "Sign in to keep notes." : String(e.message || e));
    }
  }, [query, archived]);

  useEffect(() => { document.title = "Notes · Macksie"; }, []);
  useEffect(() => { const t = setTimeout(load, 200); return () => clearTimeout(t); }, [load]);

  const labels = useMemo(() => [...new Set((notes || []).flatMap((n) => n.labels || []))].sort(), [notes]);
  const shown = (notes || []).filter((n) => !label || (n.labels || []).includes(label));

  async function make(kind) {
    const body = kind === "list"
      ? { title: quick.trim(), items: [{ text: "", done: false }] }
      : { title: "", body: quick.trim() || " " };
    if (kind === "list" && !body.title) body.title = "List";
    try {
      const r = await coreRequest("/api/v1/notes", send("POST", body));
      setQuick("");
      setNotes((all) => [r.note, ...(all || [])]);
      setOpen(r.note);
    } catch (e) { setNote(String(e.message || e)); }
  }

  const saved = (n) => setNotes((all) => (all || []).map((x) => (x.id === n.id ? n : x)));

  return (
    <main className="notes-page">
      <header className="notes-head">
        <div>
          <span>OFFICE · THE CHANCERY</span>
          <h1>Notes</h1>
          <p>Quick notes and checklists. Kept on your home server, seen by nobody else.</p>
        </div>
        <input className="notes-search" type="search" value={query} placeholder="Search notes" onChange={(e) => setQuery(e.target.value)} />
      </header>
      <div className="notes-quick">
        <input value={quick} placeholder="Take a note..." onChange={(e) => setQuick(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") make("note"); }} />
        <button type="button" onClick={() => make("note")}>Note</button>
        <button type="button" onClick={() => make("list")}>Checklist</button>
      </div>
      <nav className="notes-filters" aria-label="Show">
        <button type="button" className={!archived && !label ? "on" : ""} onClick={() => { setArchived(false); setLabel(""); }}>All notes</button>
        {labels.map((l) => <button key={l} type="button" className={label === l ? "on" : ""} onClick={() => setLabel(label === l ? "" : l)}>{l}</button>)}
        <button type="button" className={archived ? "on" : ""} onClick={() => setArchived(!archived)}>Archive</button>
      </nav>
      {note ? <p className="notes-note" role="status">{note}</p> : null}
      {notes && shown.length === 0 && !note ? <p className="notes-empty">{archived ? "Nothing archived." : query ? "No note matches." : "No notes yet. Write one above."}</p> : null}
      <div className="notes-grid">
        {shown.map((n) => (
          <button key={n.id} type="button" className={`notes-card colour-${n.colour}`} onClick={() => setOpen(n)}>
            {n.pinned ? <span className="notes-pin" aria-label="Pinned">●</span> : null}
            {n.title ? <h3>{n.title}</h3> : null}
            {n.body && n.body.trim() ? <p>{n.body.slice(0, 400)}</p> : null}
            {(n.items || []).length ? (
              <ul>{n.items.slice(0, 8).map((it, i) => <li key={i} className={it.done ? "done" : ""}>{it.done ? "☑" : "☐"} {it.text}</li>)}</ul>
            ) : null}
            {(n.labels || []).length ? <div className="notes-card-labels">{n.labels.map((l) => <span key={l}>{l}</span>)}</div> : null}
          </button>
        ))}
      </div>
      {open ? (
        <Editor
          key={open.id}
          note={open}
          onSaved={saved}
          onRemoved={(id) => { setNotes((all) => (all || []).filter((x) => x.id !== id)); setOpen(null); }}
          onClose={() => { setOpen(null); load(); }}
        />
      ) : null}
    </main>
  );
}
