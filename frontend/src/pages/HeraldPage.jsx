import { useCallback, useEffect, useState } from "react";
import { FiAlertTriangle, FiBookOpen, FiCheck, FiDownload, FiEdit3, FiPlus, FiRadio, FiSend } from "react-icons/fi";
import { coreBlobRequest, coreRequest } from "../api/coreClient";
import MacksieShell from "../components/MacksieShell";
import { useManorState } from "../hooks/useManorState";
import ThreadComments from "../components/ThreadComments";
import "../styles/HeraldPage.css";
import "../styles/HeraldNews.css";
import HeraldNews from "./HeraldNews";
import XuEmpty from "../components/XuEmpty";

const EMPTY_DRAFT = { kind: "article", title: "", summary: "", body: "" };

function saveDownload(blob, filename) {
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = filename;
  link.click();
  URL.revokeObjectURL(url);
}

function dateLabel(unix) {
  if (!unix) return "Not yet Proclaimed";
  return new Date(unix * 1000).toLocaleDateString(undefined, { year: "numeric", month: "short", day: "numeric" });
}

export default function HeraldPage() {
  const manor = useManorState();
  const [publications, setPublications] = useState(null);
  const [selectedId, setSelectedId] = useState(null);
  const [draft, setDraft] = useState(EMPTY_DRAFT);
  const [editing, setEditing] = useState(false);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState(null);
  const [view, setView] = useState(() => (window.location.hash.includes("soapbox") ? "soapbox" : "news"));

  const refresh = useCallback(async () => {
    try {
      const next = await coreRequest("/api/v1/herald/publications");
      const list = Array.isArray(next) ? next : next.publications || [];
      setPublications(list);
      setSelectedId((current) => list.some((item) => item.publication_id === current) ? current : list[0]?.publication_id || null);
    } catch (error) {
      setPublications(null);
      setNotice({ kind: "error", text: error.message });
    }
  }, []);

  useEffect(() => {
    document.title = "Herald · Macksie";
    refresh();
  }, [refresh]);

  const active = publications?.find((item) => item.publication_id === selectedId) || null;

  function startNewDraft() {
    setView("soapbox");
    setSelectedId(null);
    setDraft(EMPTY_DRAFT);
    setEditing(true);
    setNotice(null);
  }

  function openPublication(item) {
    setSelectedId(item.publication_id);
    setDraft({ kind: item.kind, title: item.title, summary: item.summary, body: item.body });
    setEditing(item.status === "draft");
    setNotice(null);
  }

  async function saveDraft(event) {
    event.preventDefault();
    setBusy(true);
    setNotice(null);
    try {
      const existing = selectedId && publications?.some((item) => item.publication_id === selectedId);
      const saved = await coreRequest(existing ? `/api/v1/herald/publications/${encodeURIComponent(selectedId)}` : "/api/v1/herald/publications", {
        method: existing ? "PUT" : "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(draft),
      });
      setSelectedId(saved.publication_id);
      setDraft({ kind: saved.kind, title: saved.title, summary: saved.summary, body: saved.body });
      setEditing(true);
      setNotice({ kind: "ok", text: `Draft saved locally and signed · revision ${saved.revision}.` });
      await refresh();
    } catch (error) {
      setNotice({ kind: "error", text: error.message });
    } finally {
      setBusy(false);
    }
  }

  async function changeVisibility(publish) {
    if (!active || busy) return;
    setBusy(true);
    setNotice(null);
    try {
      const action = publish ? "publish" : "unpublish";
      const updated = await coreRequest(`/api/v1/herald/publications/${encodeURIComponent(active.publication_id)}/${action}`, { method: "POST" });
      setDraft({ kind: updated.kind, title: updated.title, summary: updated.summary, body: updated.body });
      setEditing(!publish);
      setNotice({
        kind: "ok",
        text: publish
          ? "Proclaimed. It is on the Soapbox now, for everyone."
          : "Taken down. It is private to you again.",
      });
      await refresh();
    } catch (error) {
      setNotice({ kind: "error", text: error.message });
    } finally {
      setBusy(false);
    }
  }

  async function exportJson() {
    try {
      const records = await coreRequest("/api/v1/herald/export");
      saveDownload(new Blob([`${JSON.stringify(records, null, 2)}\n`], { type: "application/json" }), "herald-export.json");
      setNotice({ kind: "ok", text: "Exported drafts and publications from this Core." });
    } catch (error) {
      setNotice({ kind: "error", text: error.message });
    }
  }

  async function exportRss() {
    try {
      const feed = await coreBlobRequest("/api/v1/herald/feed.xml");
      saveDownload(feed, "herald-feed.xml");
      setNotice({ kind: "ok", text: "Exported your feed of Proclaimed work." });
    } catch (error) {
      setNotice({ kind: "error", text: error.message });
    }
  }

  const online = manor.data.health?.status === "ok";

  return (
    <MacksieShell activeWard="herald" className="herald-page" identity={manor.data.identity} nodeName={manor.data.identity?.node_name || manor.data.device?.device_name} online={online} peerCount={Array.isArray(manor.data.mesh) ? manor.data.mesh.length : 0} onRefresh={() => { manor.refresh(); refresh(); }} title="Herald">
      <header className="herald-heading">
        <div><h1>Herald</h1><p>{view === "news" ? "The news from every source you choose, read right here." : "Write it, sign it, Proclaim it. Your words stay yours."}</p></div>
        <div className="herald-heading__actions">
          <div className="herald-switch" role="tablist" aria-label="Herald">
            <button type="button" role="tab" aria-selected={view === "news"} className={view === "news" ? "on" : ""} onClick={() => setView("news")}>News</button>
            <button type="button" role="tab" aria-selected={view === "soapbox"} className={view === "soapbox" ? "on" : ""} onClick={() => setView("soapbox")}>Write for the Soapbox</button>
          </div>
          {view === "soapbox" && <><button type="button" onClick={exportRss}><FiRadio />Your feed</button><button type="button" onClick={exportJson}><FiDownload />Export</button></>}
          <button type="button" className="herald-primary" onClick={startNewDraft}><FiPlus />Write</button>
        </div>
      </header>

      {view === "news" ? <HeraldNews /> : <>
      {notice && <div className={`herald-notice ${notice.kind}`}>{notice.kind === "ok" ? <FiCheck /> : <FiAlertTriangle />}{notice.text}</div>}

      <div className="herald-layout">
        <aside className="herald-library">
          <header><strong><FiBookOpen />Your work</strong><small>{Array.isArray(publications) ? publications.length : "—"}</small></header>
          {publications?.length ? publications.map((item) => (
            <button type="button" key={item.publication_id} className={selectedId === item.publication_id ? "active" : ""} onClick={() => openPublication(item)}>
              <span className={`herald-state herald-state--${item.status}`}>{item.status === "published" ? "PROCLAIMED" : "DRAFT"}</span>
              <strong>{item.title}</strong>
              <small>{item.kind} · {dateLabel(item.published_at_unix || item.updated_at_unix)}</small>
            </button>
          )) : <XuEmpty className="herald-empty" title={Array.isArray(publications) ? "A blank page." : "Your work could not be opened."} text={Array.isArray(publications) ? "Start an article, a newsletter or a book." : "Try again in a moment."} />}
        </aside>

        <main className="herald-workspace">
          {editing ? (
            <form className="herald-editor" onSubmit={saveDraft}>
              <div className="herald-editor__top"><span>{selectedId ? "Draft · only you can see it" : "New · only you can see it"}</span>{selectedId && active && <small>Revision {active.revision}</small>}</div>
              <label>Format<select value={draft.kind} onChange={(event) => setDraft({ ...draft, kind: event.target.value })}><option value="article">Article</option><option value="newsletter">Newsletter issue</option><option value="book">Book</option></select></label>
              <label>Title<input required maxLength={256} value={draft.title} onChange={(event) => setDraft({ ...draft, title: event.target.value })} placeholder="Give it a name" /></label>
              <label>Short description<textarea rows={2} maxLength={8192} value={draft.summary} onChange={(event) => setDraft({ ...draft, summary: event.target.value })} placeholder="What will the reader find here?" /></label>
              <label>Your words<textarea className="herald-body" required maxLength={524288} value={draft.body} onChange={(event) => setDraft({ ...draft, body: event.target.value })} placeholder="Write in plain text or Markdown. Content is stored locally on this computer." /></label>
              <footer><span><FiEdit3 />Private until you Proclaim it</span><span className="herald-actions"><button type="submit" disabled={busy}>{busy ? "Signing…" : "Save draft"}</button>{selectedId && active?.status === "draft" && <button type="button" className="herald-primary" disabled={busy} onClick={() => changeVisibility(true)}><FiSend />Proclaim</button>}</span></footer>
            </form>
          ) : active ? (
            <article className="herald-reading">
              <div className="herald-reading__top"><span>{active.kind.toUpperCase()} · {active.status.toUpperCase()}</span><span>Revision {active.revision}</span></div>
              <h2>{active.title}</h2>
              {active.summary && <p className="herald-summary">{active.summary}</p>}
              <pre>{active.body}</pre>
              {active.status === "published" && <ThreadComments surface="herald" first={active.publication_id} />}
              <footer><span>Signed by {active.author_identity} · {dateLabel(active.published_at_unix)}</span>{active.status === "published" ? <button type="button" disabled={busy} onClick={() => changeVisibility(false)}>Take down</button> : <span className="herald-actions"><button type="button" onClick={() => setEditing(true)}><FiEdit3 />Edit draft</button><button type="button" className="herald-primary" disabled={busy} onClick={() => changeVisibility(true)}><FiSend />Proclaim</button></span>}</footer>
            </article>
          ) : (
            <div className="herald-welcome"><FiBookOpen /><span>YOUR WORDS, YOUR NAME</span><h2>Make something that lasts.</h2><p>Keep an idea private while you work. When you Proclaim it, Herald signs it with your name and puts it on the Soapbox.</p><div><button type="button" className="herald-primary" onClick={startNewDraft}><FiPlus />Write the first page</button></div></div>
          )}
        </main>
      </div>

      </>}
    </MacksieShell>
  );
}
