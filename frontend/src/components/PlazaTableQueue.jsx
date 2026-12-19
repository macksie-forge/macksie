import { useCallback, useEffect, useState } from "react";
import { coreRequest } from "../api/coreClient";

/* The Round Table's queues beyond Ivy: Plaza posts people flagged (three
 * Flags hold a post), and lives on air that viewers reported. Only the
 * seated see these; the Core refuses everyone else. */
const json = (body) => ({ method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });

export default function PlazaTableQueue() {
  const [posts, setPosts] = useState(null);
  const [lives, setLives] = useState([]);
  const [note, setNote] = useState(null);
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    try {
      const plaza = await coreRequest("/api/v1/square/table/queue");
      setPosts(plaza.items || []);
      const live = await coreRequest("/api/v1/lives/table/queue").catch(() => ({ items: [] }));
      setLives(live.items || []);
      setNote(null);
    } catch (failure) {
      setPosts(null);
      setNote(/40[13]/.test(String(failure.message)) ? "seat" : String(failure.message || failure));
    }
  }, []);
  useEffect(() => { load(); }, [load]);

  async function run(path, body) {
    setBusy(true);
    try { await coreRequest(path, json(body)); await load(); }
    catch (failure) { setNote(String(failure.message || failure)); }
    finally { setBusy(false); }
  }

  if (note === "seat") return null;
  return (
    <section className="court-appeals ivy-queue">
      <header>
        <div>
          <span>The Round Table</span>
          <h2>Plaza and live reports</h2>
          <p>Posts people flagged, and lives on air that viewers reported. Let a post stand or keep it held. End a live if it must stop; the reason is shown to everyone.</p>
        </div>
        <button type="button" onClick={load}>Refresh</button>
      </header>
      {note ? <p className="court-notice error">{note}</p> : null}
      {lives.length ? <h3>On air now</h3> : null}
      {lives.map((live) => (
        <article key={live.id}>
          <div className="court-appeal-notice">
            <strong>{live.title}</strong>
            <p>{live.host} · {live.app === "harp" ? "Harp" : "Ivy"} · {live.marks?.flag || 0} reports · {live.watchers ?? "?"} watching</p>
          </div>
          <div className="ivy-queue-acts">
            <a href={`#/${live.app === "harp" ? "harp" : "ivy"}?live`}>Watch</a>
            <button type="button" disabled={busy} onClick={() => {
              const reason = window.prompt("Why end this live? Everyone will read this.");
              if (reason && reason.trim()) run(`/api/v1/lives/${encodeURIComponent(live.id)}/table`, { action: "end", reason });
            }}>End it</button>
          </div>
        </article>
      ))}
      {posts && posts.length === 0 && lives.length === 0 ? <p>Nothing waiting. The Plaza is quiet.</p> : null}
      {(posts || []).map((post) => (
        <article key={post.id}>
          <div className="court-appeal-notice">
            <strong>{post.author.replace(/^troll:/, "")}</strong>
            <p>{post.body ? post.body.slice(0, 280) : "(attachments only)"}</p>
            <p>{post.reports || 0} reports · {post.marks?.quarantine || 0} quarantine · {post.held ? "held" : "showing"}</p>
          </div>
          <div className="ivy-queue-acts">
            <button type="button" disabled={busy} onClick={() => run(`/api/v1/square/posts/${encodeURIComponent(post.id)}/place`, { place: "stand" })}>Let it stand</button>
            <button type="button" disabled={busy} onClick={() => run(`/api/v1/square/posts/${encodeURIComponent(post.id)}/place`, { place: "hold" })}>Keep it held</button>
          </div>
        </article>
      ))}
    </section>
  );
}
