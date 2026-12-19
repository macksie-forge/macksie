import { useCallback, useEffect, useState } from "react";
import { coreRequest } from "../api/coreClient";

/* The Round Table's Ivy queue (founder 2026-12-18: "you can get punished by
 * the roundtable if your content is fucked up"). Reported and held videos,
 * most reported first. Only the seated see it; the Core refuses everyone else. */
export default function IvyTableQueue() {
  const [items, setItems] = useState(null);
  const [note, setNote] = useState(null);
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    try {
      const json = await coreRequest("/api/v1/ivy/table/queue");
      setItems(json.items || []);
      setNote(null);
    } catch (failure) {
      setItems(null);
      setNote(/40[13]/.test(String(failure.message)) ? "seat" : String(failure.message || failure));
    }
  }, []);
  useEffect(() => { load(); }, [load]);

  async function decide(clip, place) {
    setBusy(true);
    try {
      await coreRequest(`/api/v1/ivy/videos/${encodeURIComponent(clip.video_id)}/place`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ place }),
      });
      await load();
    } catch (failure) {
      setNote(String(failure.message || failure));
    } finally {
      setBusy(false);
    }
  }

  if (note === "seat") return null; // not seated: the queue is not theirs to see
  return (
    <section className="court-appeals ivy-queue">
      <header>
        <div>
          <span>The Round Table</span>
          <h2>Ivy reports</h2>
          <p>Videos people reported. Three reports hold a video until the Table looks. Let it stand, or keep it held; the maker sees which, and why.</p>
        </div>
        <button type="button" onClick={load}>Refresh</button>
      </header>
      {note && <p className="court-notice error">{note}</p>}
      {items && items.length === 0 && <p>No reports. All quiet in the Pageant.</p>}
      {(items || []).map((clip) => (
        <article key={clip.video_id}>
          <div className="court-appeal-notice">
            <strong>{clip.title} · by {clip.author_identity}</strong>
            <p>{clip.mark_counts?.flag || 0} {clip.mark_counts?.flag === 1 ? "report" : "reports"} · {clip.held ? "Held" : "Showing"}{clip.refused_by ? ` · kept held by ${clip.refused_by}` : ""}{clip.placed_by ? ` · let stand by ${clip.placed_by}` : ""}</p>
            <small>{clip.format} · {clip.duration_seconds}s · posted {new Date(clip.created_at_unix * 1000).toLocaleString()}</small>
          </div>
          <div className="ivy-queue-acts">
            <button type="button" disabled={busy} onClick={() => decide(clip, true)}>Let it stand</button>
            <button type="button" disabled={busy} onClick={() => decide(clip, false)}>Keep it held</button>
          </div>
        </article>
      ))}
    </section>
  );
}
