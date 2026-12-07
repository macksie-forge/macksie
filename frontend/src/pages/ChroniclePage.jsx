import { useCallback, useEffect, useState } from "react";
import { FiAlertTriangle, FiBookOpen, FiCheck, FiDownload, FiPlus, FiTrash2 } from "react-icons/fi";
import { coreRequest } from "../api/coreClient";
import MacksieShell from "../components/MacksieShell";
import { useManorState } from "../hooks/useManorState";
import "../styles/ChroniclePage.css";
import { XuMark } from "../components/XuEmpty";

const EMPTY_MEMORY = { title: "", description: "", tags: "", occurred_at: "" };

function downloadJson(data, filename) {
  const blob = new Blob([`${JSON.stringify(data, null, 2)}\n`], { type: "application/json" });
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = filename;
  link.click();
  URL.revokeObjectURL(url);
}

function eventDate(unix) {
  const date = new Date(unix * 1000);
  return Number.isFinite(date.getTime()) ? date.toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" }) : "Time unknown";
}

function isoDate(unix) {
  const date = new Date(unix * 1000);
  return Number.isFinite(date.getTime()) ? date.toISOString() : undefined;
}

export default function ChroniclePage() {
  const manor = useManorState();
  const [events, setEvents] = useState(null);
  const [draft, setDraft] = useState(EMPTY_MEMORY);
  const [composing, setComposing] = useState(false);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState(null);

  const refresh = useCallback(async () => {
    try { setEvents(await coreRequest("/api/v1/chronicle/events")); }
    catch (error) { setNotice({ kind: "error", text: error.message }); }
  }, []);

  useEffect(() => { document.title = "Chronicle — Macksie"; refresh(); }, [refresh]);

  async function saveMemory(event) {
    event.preventDefault();
    setBusy(true);
    setNotice(null);
    try {
      await coreRequest("/api/v1/chronicle/events", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          title: draft.title,
          description: draft.description || null,
          tags: draft.tags.split(",").map((tag) => tag.trim()).filter(Boolean),
          participants: [],
          occurred_at_unix: draft.occurred_at ? Math.floor(new Date(draft.occurred_at).getTime() / 1000) : null,
        }),
      });
      setDraft(EMPTY_MEMORY);
      setComposing(false);
      setNotice({ kind: "ok", text: "Private memory signed and saved to this Core." });
      await refresh();
    } catch (error) { setNotice({ kind: "error", text: error.message }); }
    finally { setBusy(false); }
  }

  async function deleteEvent(item) {
    if (busy || !window.confirm(`Permanently delete “${item.title}” from this Core? A deletion record will prevent the same event ID from being restored.`)) return;
    setBusy(true);
    setNotice(null);
    try {
      await coreRequest(`/api/v1/chronicle/events/${encodeURIComponent(item.event_id)}`, { method: "DELETE" });
      setEvents((current) => current?.filter((event) => event.event_id !== item.event_id) ?? current);
      setNotice({ kind: "ok", text: "Memory deleted from this Core." });
    } catch (error) { setNotice({ kind: "error", text: error.message }); }
    finally { setBusy(false); }
  }

  async function exportTimeline() {
    try {
      const data = await coreRequest("/api/v1/chronicle/export");
      downloadJson(data, "macksie-chronicle.json");
      setNotice({ kind: "ok", text: "Exported your timeline and deletion records." });
    } catch (error) { setNotice({ kind: "error", text: error.message }); }
  }

  const online = manor.data.health?.status === "ok";

  return (
    <MacksieShell activeWard="chronicle" className="chronicle-page" identity={manor.data.identity} nodeName={manor.data.identity?.node_name || manor.data.device?.device_name} online={online} peerCount={Array.isArray(manor.data.mesh) ? manor.data.mesh.length : 0} onRefresh={() => { manor.refresh(); refresh(); }} title="Chronicle">
      <header className="chronicle-heading"><div><span>YOUR HISTORY · PRIVATE BY DEFAULT</span><h1>Chronicle</h1><p>A portable timeline of memories and events, kept on your own Core.</p></div><div><button type="button" onClick={exportTimeline}><FiDownload />Export</button><button className="chronicle-primary" type="button" onClick={() => setComposing((value) => !value)}><FiPlus />Add a memory</button></div></header>
      {notice && <div className={`chronicle-notice ${notice.kind}`}>{notice.kind === "ok" ? <FiCheck /> : <FiAlertTriangle />}{notice.text}</div>}
      {composing && <form className="chronicle-composer" onSubmit={saveMemory}>
        <header><strong>Record a memory</strong><button type="button" onClick={() => setComposing(false)}>Cancel</button></header>
        <label>Title<input required maxLength={128} value={draft.title} onChange={(event) => setDraft({ ...draft, title: event.target.value })} /></label>
        <label>What happened?<textarea rows={4} maxLength={4096} value={draft.description} onChange={(event) => setDraft({ ...draft, description: event.target.value })} /></label>
        <div className="chronicle-composer__row"><label>Tags, separated by commas<input value={draft.tags} onChange={(event) => setDraft({ ...draft, tags: event.target.value })} placeholder="family, firsts, travel" /></label><label>When<input type="datetime-local" value={draft.occurred_at} onChange={(event) => setDraft({ ...draft, occurred_at: event.target.value })} /></label></div>
        <footer><span>Private · signed by this Core · stored locally</span><button className="chronicle-primary" type="submit" disabled={busy}>{busy ? "Saving…" : "Save memory"}</button></footer>
      </form>}
      <main className="chronicle-timeline">
        <header><div><FiBookOpen /><span>PERSONAL TIMELINE</span></div><small>{events?.length ?? "Unknown"} records · newest first</small></header>
        {events?.length ? <ol>{events.map((item) => <li key={item.event_id}><div className="chronicle-marker" /><article>
          <header><div><span className="chronicle-type">{item.event_type}</span><time dateTime={isoDate(item.occurred_at_unix)}>{eventDate(item.occurred_at_unix)}</time></div><button type="button" disabled={busy} onClick={() => deleteEvent(item)} aria-label={`Delete ${item.title}`} title="Delete this memory"><FiTrash2 /></button></header>
          <h2>{item.title}</h2>{item.description && <p>{item.description}</p>}
          {item.tags?.length > 0 && <div className="chronicle-tags">{item.tags.map((tag) => <span key={tag}>{tag}</span>)}</div>}
          <footer><span>{item.visibility} · {item.publisher_identity}</span><code>{item.keep_signature.slice(0, 12)}…</code></footer>
        </article></li>)}</ol> : <div className="chronicle-empty"><XuMark /><strong>{events ? "A blank page in your history." : notice?.kind === "error" ? "Timeline unavailable." : "Connecting to your Core…"}</strong><p>{events ? "Add a memory, or events from Macksie apps will appear here as they are recorded." : notice?.kind === "error" ? notice.text : "Your timeline is private to this Core."}</p></div>}
      </main>
      <footer className="chronicle-boundary">Deleting an entry removes it from this Core and records a tombstone. Other devices do not yet synchronize Chronicle records. JSON export includes the tombstones; this app does not currently support importing an archive.</footer>
    </MacksieShell>
  );
}
