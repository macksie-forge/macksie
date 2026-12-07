import { useCallback, useEffect, useState } from "react";
import { FiAlertTriangle, FiBookOpen, FiCheck, FiDownload, FiEdit3, FiFileText, FiPlus, FiRadio, FiSend } from "react-icons/fi";
import { coreBlobRequest, coreRequest } from "../api/coreClient";
import MacksieShell from "../components/MacksieShell";
import { useManorState } from "../hooks/useManorState";
import ThreadComments from "../components/ThreadComments";
import "../styles/HeraldPage.css";
import XuEmpty from "../components/XuEmpty";

const EMPTY_DRAFT = { kind: "article", title: "", summary: "", body: "" };
const STARTER_FEEDS = [
  { id: "bbc-world", name: "BBC News · World", url: "https://feeds.bbci.co.uk/news/world/rss.xml", home: "https://www.bbc.com/news" },
  { id: "bbc-top", name: "BBC News · Top stories", url: "https://feeds.bbci.co.uk/news/rss.xml", home: "https://www.bbc.com/news" },
  { id: "guardian-world", name: "The Guardian · World", url: "https://www.theguardian.com/world/rss", home: "https://www.theguardian.com/world" },
  { id: "guardian-tech", name: "The Guardian · Technology", url: "https://www.theguardian.com/technology/rss", home: "https://www.theguardian.com/technology" },
];

function saveDownload(blob, filename) {
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = filename;
  link.click();
  URL.revokeObjectURL(url);
}

function dateLabel(unix) {
  if (!unix) return "Not published";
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
  const [feedItems, setFeedItems] = useState([]);
  const [activeFeed, setActiveFeed] = useState(null);
  const [feedBusy, setFeedBusy] = useState(false);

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
    document.title = "Herald — Macksie";
    refresh();
  }, [refresh]);

  const active = publications?.find((item) => item.publication_id === selectedId) || null;

  function startNewDraft() {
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
          ? "Published on this node. LAN readers and the RSS feed can now see it; internet hosting is not connected."
          : "Unpublished. It is private to this Core again.",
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
      setNotice({ kind: "ok", text: "Exported the RSS feed of published work." });
    } catch (error) {
      setNotice({ kind: "error", text: error.message });
    }
  }

  async function openStarterFeed(feed) {
    setActiveFeed(feed);
    setFeedItems([]);
    setFeedBusy(true);
    setNotice(null);
    try {
      const blob = await coreBlobRequest(`/api/v1/herald/feeds/${encodeURIComponent(feed.id)}`);
      const xml = new DOMParser().parseFromString(await blob.text(), "application/xml");
      if (xml.querySelector("parsererror")) throw new Error("The publisher returned invalid RSS XML.");
      const items = [...xml.querySelectorAll("channel > item")].slice(0, 40).map((item) => {
        const rawLink = item.querySelector("link")?.textContent?.trim() || "";
        let link = "";
        try { const candidate = new URL(rawLink); if (candidate.protocol === "https:") link = candidate.href; } catch { /* Ignore malformed publisher links. */ }
        const descriptionMarkup = item.querySelector("description")?.textContent || "";
        const description = new DOMParser().parseFromString(descriptionMarkup, "text/html").body.textContent.replace(/\s+/g, " ").trim();
        const date = Date.parse(item.querySelector("pubDate")?.textContent || "");
        return { title: item.querySelector("title")?.textContent?.trim() || "Untitled story", link, description: description.slice(0, 600), date: Number.isFinite(date) ? new Date(date).toLocaleString() : "" };
      });
      setFeedItems(items);
    } catch (error) { setNotice({ kind: "error", text: `${feed.name}: ${error.message}` }); }
    finally { setFeedBusy(false); }
  }

  function exportStarterFeeds() {
    const outlines = STARTER_FEEDS.map((feed) => `    <outline text="${feed.name}" title="${feed.name}" type="rss" xmlUrl="${feed.url}" htmlUrl="${feed.home}"/>`).join("\n");
    const opml = `<?xml version="1.0" encoding="UTF-8"?>\n<opml version="2.0"><head><title>Macksie Herald starter news feeds</title></head><body>\n${outlines}\n</body></opml>\n`;
    saveDownload(new Blob([opml], { type: "text/xml" }), "macksie-news-starter-feeds.opml");
    setNotice({ kind: "ok", text: "Downloaded the built-in BBC and Guardian RSS starter bundle for import into a feed reader." });
  }

  const online = manor.data.health?.status === "ok";

  return (
    <MacksieShell activeWard="herald" className="herald-page" identity={manor.data.identity} nodeName={manor.data.identity?.node_name || manor.data.device?.device_name} online={online} peerCount={Array.isArray(manor.data.mesh) ? manor.data.mesh.length : 0} onRefresh={() => { manor.refresh(); refresh(); }} title="Herald">
      <header className="herald-heading">
        <div><span>WRITE · PUBLISH · CARRY YOUR WORK</span><h1>Herald</h1><p>Articles, newsletters, and books belong to the person who writes them.</p></div>
        <div className="herald-heading__actions"><button type="button" onClick={exportRss}><FiRadio />RSS feed</button><button type="button" onClick={exportJson}><FiDownload />Export</button><button type="button" className="herald-primary" onClick={startNewDraft}><FiPlus />New draft</button></div>
      </header>

      {notice && <div className={`herald-notice ${notice.kind}`}>{notice.kind === "ok" ? <FiCheck /> : <FiAlertTriangle />}{notice.text}</div>}

      <div className="herald-layout">
        <aside className="herald-library">
          <header><strong><FiBookOpen />Your work</strong><small>{Array.isArray(publications) ? publications.length : "—"}</small></header>
          {publications?.length ? publications.map((item) => (
            <button type="button" key={item.publication_id} className={selectedId === item.publication_id ? "active" : ""} onClick={() => openPublication(item)}>
              <span className={`herald-state herald-state--${item.status}`}>{item.status === "published" ? "PUBLISHED" : "DRAFT"}</span>
              <strong>{item.title}</strong>
              <small>{item.kind} · {dateLabel(item.published_at_unix || item.updated_at_unix)}</small>
            </button>
          )) : <XuEmpty className="herald-empty" title={Array.isArray(publications) ? "A blank page." : "Herald is offline."} text={Array.isArray(publications) ? "Start an article, newsletter, or book draft." : "Reconnect to this Core to read your work."} />}
        </aside>

        <main className="herald-workspace">
          {editing ? (
            <form className="herald-editor" onSubmit={saveDraft}>
              <div className="herald-editor__top"><span>{selectedId ? "SIGNED DRAFT · PRIVATE TO THIS CORE" : "NEW WORK · PRIVATE DRAFT"}</span>{selectedId && active && <small>Revision {active.revision}</small>}</div>
              <label>Format<select value={draft.kind} onChange={(event) => setDraft({ ...draft, kind: event.target.value })}><option value="article">Article</option><option value="newsletter">Newsletter issue</option><option value="book">Book</option></select></label>
              <label>Title<input required maxLength={256} value={draft.title} onChange={(event) => setDraft({ ...draft, title: event.target.value })} placeholder="Give it a name" /></label>
              <label>Short description<textarea rows={2} maxLength={8192} value={draft.summary} onChange={(event) => setDraft({ ...draft, summary: event.target.value })} placeholder="What will the reader find here?" /></label>
              <label>Your words<textarea className="herald-body" required maxLength={524288} value={draft.body} onChange={(event) => setDraft({ ...draft, body: event.target.value })} placeholder="Write in plain text or Markdown. Content is stored locally on this computer." /></label>
              <footer><span><FiEdit3 />Private until you publish</span><button type="submit" disabled={busy}>{busy ? "Signing…" : "Save signed draft"}</button></footer>
            </form>
          ) : active ? (
            <article className="herald-reading">
              <div className="herald-reading__top"><span>{active.kind.toUpperCase()} · {active.status.toUpperCase()}</span><span>Revision {active.revision}</span></div>
              <h2>{active.title}</h2>
              {active.summary && <p className="herald-summary">{active.summary}</p>}
              <pre>{active.body}</pre>
              {active.status === "published" && <ThreadComments surface="herald" first={active.publication_id} />}
              <footer><span>Signed by {active.author_identity} · {dateLabel(active.published_at_unix)}</span>{active.status === "published" ? <button type="button" disabled={busy} onClick={() => changeVisibility(false)}>Unpublish</button> : <button type="button" onClick={() => setEditing(true)}><FiEdit3 />Edit draft</button>}</footer>
            </article>
          ) : (
            <div className="herald-welcome"><FiBookOpen /><span>YOUR WORDS, YOUR NAME</span><h2>Make something that lasts.</h2><p>Keep an idea private while you work. When you choose to publish, Herald signs the new version and makes it available on this node.</p><div><button type="button" className="herald-primary" onClick={startNewDraft}><FiPlus />Write the first page</button></div></div>
          )}
        </main>
      </div>

      <section className="herald-rss-desk">
        <div><span>YOUR NEWS, YOUR CHOICE</span><h2>RSS desk</h2><p>Start with a few established news feeds, then curate your own mix. Feed items belong to their publishers; Herald links out instead of republishing their work.</p></div>
        <div className="herald-rss-list">{STARTER_FEEDS.map((feed) => <button type="button" key={feed.id} className={activeFeed?.id === feed.id ? "active" : ""} disabled={feedBusy} onClick={() => openStarterFeed(feed)}><strong>{feed.name}</strong><small>{activeFeed?.id === feed.id && feedBusy ? "Loading…" : "Read latest stories"}</small></button>)}</div>
        {activeFeed && <div className="herald-feed-reader"><header><strong>{activeFeed.name}</strong><small>{feedBusy ? "Refreshing from publisher…" : `${feedItems.length} recent stories`}</small></header>{feedItems.length ? feedItems.map((item, index) => <article key={`${activeFeed.id}-${index}`}><div><h3>{item.title}</h3>{item.date && <small>{item.date}</small>}{item.description && <p>{item.description}</p>}</div>{item.link && <a href={item.link} target="_blank" rel="noopener noreferrer">Read at publisher ↗</a>}</article>) : !feedBusy && <XuEmpty className="herald-empty herald-empty--quiet" text="No stories are available right now. The source may be temporarily offline." />}</div>}
        <button type="button" onClick={exportStarterFeeds}><FiDownload />Download starter bundle (.opml)</button>
      </section>

      <footer className="herald-boundary"><FiSend /><p><strong>Publishing boundary.</strong> Drafts stay in the owner-only Core API. Published work is readable on this node's LAN and in its RSS feed. Herald now fetches its fixed starter sources through Core and links to publishers; custom feeds, public hosting, newsletter delivery, subscriptions, paid books, and cross-node author discovery remain unconnected.</p></footer>
    </MacksieShell>
  );
}
