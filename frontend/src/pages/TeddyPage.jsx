import { useCallback, useEffect, useState } from "react";
import { coreBlobRequest, coreRequest } from "../api/coreClient";
import "../styles/TeddyPage.css";

/* Teddy Quest (Melee, for kids and everyone): photograph a real thing, give
 * it a name and a story, and it stands on your shelf. Gentle quests from
 * your family. No streaks, no timers, no scores of anyone else's. A photo
 * goes public only through the Round Table. */

const post = (body) => ({ method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });

function Picture({ path, alt }) {
  const [src, setSrc] = useState("");
  useEffect(() => {
    if (!path) return undefined;
    let url = "";
    coreBlobRequest(`/api/v1/library/bytes?shelf=pictures&path=${encodeURIComponent(path)}`)
      .then((blob) => { url = URL.createObjectURL(blob); setSrc(url); })
      .catch(() => setSrc(""));
    return () => { if (url) URL.revokeObjectURL(url); };
  }, [path]);
  return src ? <img src={src} alt={alt || ""} loading="lazy" /> : <div className="teddy-blank" aria-hidden="true">🧸</div>;
}

const photoOf = (s) => s.photo_path || (s.photos && s.photos[0] && s.photos[0].path) || "";

function Catalog({ onDone }) {
  const [photos, setPhotos] = useState(null);
  const [pick, setPick] = useState("");
  const [name, setName] = useState("");
  const [story, setStory] = useState("");
  const [note, setNote] = useState("");
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    coreRequest("/api/v1/library/photos?limit=120").then((r) => setPhotos(r.items || [])).catch(() => setPhotos([]));
  }, []);
  async function save(e) {
    e.preventDefault();
    setBusy(true); setNote("");
    try {
      await coreRequest("/api/v1/teddy/catalog", post({ photo_path: pick, name: name.trim(), story: story.trim() }));
      onDone();
    } catch (err) { setNote(String(err.message || err)); }
    finally { setBusy(false); }
  }
  return (
    <form className="teddy-card teddy-catalog" onSubmit={save}>
      <h2>Catalog a new thing</h2>
      <p>Pick its photo, give it a name, and tell its story.</p>
      <div className="teddy-picks">
        {photos === null ? <p>Looking for your photos...</p> : null}
        {photos && photos.length === 0 ? <p>No photos yet. <a href="#/photos" target="_top">Add a photo in Photos</a>, then come back.</p> : null}
        {(photos || []).map((p) => (
          <button key={p.path} type="button" className={pick === p.path ? "on" : ""} onClick={() => setPick(p.path)} aria-label={p.name || p.path}>
            <Picture path={p.path} alt={p.name} />
          </button>
        ))}
      </div>
      <label>Its name<input value={name} maxLength={80} placeholder="Sir Reginald the Teapot" onChange={(e) => setName(e.target.value)} /></label>
      <label>Its story<textarea rows={3} maxLength={2000} value={story} placeholder="Where did it come from? What has it seen?" onChange={(e) => setStory(e.target.value)} /></label>
      <div className="teddy-actions">
        <button type="button" onClick={onDone}>Cancel</button>
        <button type="submit" className="primary" disabled={busy || !pick || !name.trim()}>{busy ? "Shelving..." : "Put it on my shelf"}</button>
      </div>
      {note ? <p className="teddy-note">{note}</p> : null}
    </form>
  );
}

export default function TeddyPage() {
  const [shelf, setShelf] = useState(null);
  const [quests, setQuests] = useState([]);
  const [adding, setAdding] = useState(false);
  const [note, setNote] = useState("");
  const [offer, setOffer] = useState("");
  const [answering, setAnswering] = useState(null);

  const load = useCallback(async () => {
    try {
      const r = await coreRequest("/api/v1/teddy");
      setShelf(r.specimens || []);
      const q = await coreRequest("/api/v1/teddy/quests").catch(() => ({ quests: [] }));
      setQuests(q.quests || []);
      setNote("");
    } catch (e) {
      setShelf([]);
      setNote(/40[13]/.test(String(e.message)) ? "Sign in to start your shelf." : String(e.message || e));
    }
  }, []);
  useEffect(() => { document.title = "Teddy Quest · Macksie"; load(); }, [load]);

  async function offerQuest(e) {
    e.preventDefault();
    if (!offer.trim()) return;
    try { await coreRequest("/api/v1/teddy/quests/offer", post({ text: offer.trim() })); setOffer(""); load(); }
    catch (err) { setNote(String(err.message || err)); }
  }

  async function answer(quest, specimen) {
    try { await coreRequest("/api/v1/teddy/quests/answer", post({ quest_id: quest.id, specimen_id: specimen.id })); setAnswering(null); load(); }
    catch (err) { setNote(String(err.message || err)); }
  }

  async function askPublic(s) {
    if (!window.confirm("Ask the Round Table to put this photo on the public shelf? They look first; you can make it private again any time.")) return;
    try { await coreRequest("/api/v1/teddy/ask", post({ id: s.id, photo_path: photoOf(s) })); setNote("Asked. The Round Table will look."); load(); }
    catch (err) { setNote(String(err.message || err)); }
  }

  return (
    <main className="teddy-page">
      <header className="teddy-head">
        <span>MELEE · THE TILTYARD</span>
        <h1>Teddy Quest</h1>
        <p>The catalog of everything. Photograph a real thing, name it, tell its story, and it stands on your shelf. Only you and your family see it, unless the Round Table puts a photo on the public shelf.</p>
        <button type="button" className="primary" onClick={() => setAdding(true)}>+ Catalog a thing</button>
      </header>
      {note ? <p className="teddy-note" role="status">{note}</p> : null}
      {adding ? <Catalog onDone={() => { setAdding(false); load(); }} /> : null}

      <section className="teddy-quests">
        <h2>Quests</h2>
        {quests.length === 0 ? <p className="teddy-quiet">No quests yet. Offer one to your family below.</p> : null}
        {quests.map((q) => (
          <article key={q.id} className="teddy-quest">
            <p><b>{q.text}</b><small> from {q.offered_by}</small></p>
            {answering === q.id ? (
              <div className="teddy-answer">{(shelf || []).map((s) => <button key={s.id} type="button" onClick={() => answer(q, s)}>{s.name}</button>)}</div>
            ) : <button type="button" onClick={() => setAnswering(q.id)}>Answer with one of my things</button>}
          </article>
        ))}
        <form className="teddy-offer" onSubmit={offerQuest}>
          <input value={offer} maxLength={200} placeholder="Offer a quest: find something older than Grandpa" onChange={(e) => setOffer(e.target.value)} />
          <button type="submit">Offer</button>
        </form>
      </section>

      <section>
        <h2>My shelf</h2>
        {shelf && shelf.length === 0 ? <p className="teddy-quiet">Your shelf is empty. Catalog your first thing.</p> : null}
        <div className="teddy-grid">
          {(shelf || []).map((s) => (
            <article key={s.id} className="teddy-card teddy-specimen">
              <Picture path={photoOf(s)} alt={s.name} />
              <h3>{s.name}</h3>
              {s.story ? <p>{s.story}</p> : null}
              <footer>
                {s.kind_name ? <small>{s.kind_name}</small> : null}
                <button type="button" onClick={() => askPublic(s)}>Ask to show the world</button>
              </footer>
            </article>
          ))}
        </div>
      </section>
    </main>
  );
}
