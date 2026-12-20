import { useEffect, useState } from "react";
import { FiCopy, FiExternalLink, FiGift, FiX, FiZap } from "react-icons/fi";
import { coreRequest } from "../api/coreClient";
import { svgPath } from "../api/qr";
import "../styles/TipJar.css";

/* Tip jars: tips go straight from the fan to the maker. Macksie only
 * shows the public strings a person chose; it never holds the money. */

/* One look-up per maker per few minutes, shared by every Tip button. */
const jars = new Map();
function jarOf(name) {
  const key = String(name).toLowerCase();
  const hit = jars.get(key);
  if (hit && Date.now() - hit.at < 300000) return hit.promise;
  const promise = coreRequest(`/api/v1/tips/${encodeURIComponent(key)}`).catch(() => null);
  jars.set(key, { at: Date.now(), promise });
  return promise;
}

function Qr({ text, label }) {
  let q = null;
  try { q = svgPath(text); } catch { q = null; }
  if (!q) return null;
  return <svg className="tip-qr" viewBox={`0 0 ${q.size + 8} ${q.size + 8}`} role="img" aria-label={label}><rect width={q.size + 8} height={q.size + 8} fill="#fff" /><g transform="translate(4 4)"><path d={q.path} fill="#1A1222" /></g></svg>;
}

function Way({ title, value, uri, onCopied }) {
  const [qr, setQr] = useState(false);
  return (
    <div className="tip-way">
      <div className="tip-way-head"><strong>{title}</strong><code>{value}</code></div>
      <div className="tip-way-acts">
        <a className="tip-btn primary" href={uri}><FiZap /> Open my wallet</a>
        <button type="button" className="tip-btn" onClick={async () => { try { await navigator.clipboard.writeText(value); onCopied("Copied."); } catch { onCopied("Select the address above and copy it."); } }}><FiCopy /> Copy</button>
        <button type="button" className="tip-btn" onClick={() => setQr((o) => !o)}>{qr ? "Hide code" : "Show code"}</button>
      </div>
      {qr && <Qr text={uri} label={`Code for ${title}`} />}
    </div>
  );
}

/** A Tip button for a maker; it opens their jar, or hides when it is empty. */
export function TipButton({ name, className = "", label = "Tip", icon = <FiGift /> }) {
  const [jar, setJar] = useState(null);
  const [open, setOpen] = useState(false);
  const [note, setNote] = useState("");
  useEffect(() => {
    let live = true;
    if (!name) return undefined;
    jarOf(name).then((j) => live && setJar(j));
    return () => { live = false; };
  }, [name]);
  if (!jar?.open) return null;
  return (
    <>
      <button type="button" className={`tip-open ${className}`} title={`Tip ${name}`} onClick={() => setOpen(true)}>{icon} {label}</button>
      {open && <div className="tip-veil" role="dialog" aria-modal="true" aria-label={`Tip ${name}`} onClick={(e) => { if (e.target === e.currentTarget) setOpen(false); }}>
        <section className="tip-card">
          <header><h2>Tip {name}</h2><button type="button" className="tip-x" aria-label="Close" onClick={() => setOpen(false)}><FiX /></button></header>
          {jar.note && <p className="tip-note">“{jar.note}”</p>}
          {jar.lightning && <Way title="Lightning" value={jar.lightning} uri={`lightning:${jar.lightning}`} onCopied={setNote} />}
          {jar.bitcoin && <Way title="Bitcoin" value={jar.bitcoin} uri={`bitcoin:${jar.bitcoin}`} onCopied={setNote} />}
          {jar.links?.length > 0 && <div className="tip-links">{jar.links.map((l) => <a key={l.url} className="tip-btn" href={l.url} target="_blank" rel="noopener noreferrer"><FiExternalLink /> {l.label}</a>)}</div>}
          {note && <p className="tip-quiet" role="status">{note}</p>}
          <p className="tip-quiet">{jar.words}</p>
        </section>
      </div>}
    </>
  );
}

/** Your own tip jar, for the Bank. */
export function TipJarEditor() {
  const [jar, setJar] = useState(null);
  const [note, setNote] = useState("");
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    coreRequest("/api/v1/tips/me").then((j) => setJar({ lightning: j.lightning || "", bitcoin: j.bitcoin || "", note: j.note || "", links: [...(j.links || []), { label: "", url: "" }].slice(0, 4) })).catch((e) => setNote(/40[13]/.test(String(e.message)) ? "Sign in to open a tip jar." : String(e.message || e)));
  }, []);
  if (!jar) return note ? <p className="tip-quiet">{note}</p> : null;
  const save = async (e) => {
    e.preventDefault(); setBusy(true); setNote("");
    try {
      const body = { ...jar, links: jar.links.filter((l) => l.url.trim()) };
      const j = await coreRequest("/api/v1/tips/me", { method: "PUT", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });
      jars.delete(String(j.name || "").toLowerCase());
      setNote(j.open ? "Saved. A Tip button now shows on your videos, shows and posts." : "Saved. Your tip jar is closed.");
    } catch (err) { setNote(String(err.message || err)); }
    setBusy(false);
  };
  const setLink = (i, k, v) => setJar({ ...jar, links: jar.links.map((l, j) => (j === i ? { ...l, [k]: v } : l)) });
  return (
    <form className="tip-editor" onSubmit={save}>
      <p className="tip-quiet">Fill in any you use. People tip you straight from their own wallet or page; Macksie never holds the money. Leave everything empty to close the jar.</p>
      <label>Lightning address<input placeholder="you@getalby.com" value={jar.lightning} maxLength={120} onChange={(e) => setJar({ ...jar, lightning: e.target.value })} /></label>
      <label>Bitcoin address<input placeholder="bc1q..." value={jar.bitcoin} maxLength={90} onChange={(e) => setJar({ ...jar, bitcoin: e.target.value })} /></label>
      <fieldset><legend>Pay links (your own pages, https only)</legend>
        {jar.links.map((l, i) => <div key={i} className="tip-link-row">
          <input placeholder="Name (Ko-fi, Patreon...)" value={l.label} maxLength={40} onChange={(e) => setLink(i, "label", e.target.value)} />
          <input placeholder="https://" value={l.url} maxLength={300} onChange={(e) => setLink(i, "url", e.target.value)} />
        </div>)}
        {jar.links.length < 4 && <button type="button" className="tip-btn" onClick={() => setJar({ ...jar, links: [...jar.links, { label: "", url: "" }] })}>Add a link</button>}
      </fieldset>
      <label>A word to your fans<input placeholder="Thank you for keeping the lights on" value={jar.note} maxLength={200} onChange={(e) => setJar({ ...jar, note: e.target.value })} /></label>
      <div><button type="submit" className="tip-btn primary" disabled={busy}>{busy ? "Saving" : "Save my tip jar"}</button></div>
      {note && <p className="tip-quiet" role="status">{note}</p>}
    </form>
  );
}
