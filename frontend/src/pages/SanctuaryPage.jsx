import { useCallback, useEffect, useState } from "react";
import { FiAlertTriangle, FiCheck, FiExternalLink, FiHeart, FiRefreshCw, FiSliders } from "react-icons/fi";
import { coreRequest } from "../api/coreClient";
import MacksieShell from "../components/MacksieShell";
import { useManorState } from "../hooks/useManorState";
import "../styles/SanctuaryPage.css";
import { XuMark } from "../components/XuEmpty";

const emptyPreferences = { included_topic_ids: [], included_languages: [], muted_authors: [], muted_phrases: [], hide_adult_content: true };

function lines(values) { return values.join("\n"); }
function parseLines(value) { return [...new Set(value.split("\n").map((line) => line.trim()).filter(Boolean))]; }
function postDate(unix) { const date = new Date(unix * 1000); return Number.isFinite(date.getTime()) ? date.toLocaleString() : "Time unknown"; }
function isoDate(unix) { const date = new Date(unix * 1000); return Number.isFinite(date.getTime()) ? date.toISOString() : undefined; }

export default function SanctuaryPage() {
  const manor = useManorState();
  const [snapshot, setSnapshot] = useState(null);
  const [mutedAuthorsText, setMutedAuthorsText] = useState("");
  const [mutedPhrasesText, setMutedPhrasesText] = useState("");
  const [includedLanguagesText, setIncludedLanguagesText] = useState("");
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState(null);

  const refresh = useCallback(async () => {
    try {
      const next = await coreRequest("/api/v1/sanctuary/feed");
      setSnapshot(next);
      setMutedAuthorsText(lines(next.preferences.muted_authors));
      setMutedPhrasesText(lines(next.preferences.muted_phrases));
      setIncludedLanguagesText(lines(next.preferences.included_languages || []));
    } catch (error) {
      setNotice({ kind: "error", text: error.message });
    }
  }, []);

  useEffect(() => {
    document.title = "Sanctuary — Macksie";
    refresh();
  }, [refresh]);

  const preferences = snapshot?.preferences || emptyPreferences;

  function toggleTopic(topicId) {
    setSnapshot((current) => {
      if (!current) return current;
      const selected = current.preferences.included_topic_ids;
      return { ...current, preferences: { ...current.preferences, included_topic_ids: selected.includes(topicId) ? selected.filter((id) => id !== topicId) : [...selected, topicId] } };
    });
  }

  async function savePreferences(event) {
    event.preventDefault();
    if (!snapshot || busy) return;
    setBusy(true);
    setNotice(null);
    try {
      const saved = await coreRequest("/api/v1/sanctuary/feed", {
        method: "PUT",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          ...snapshot.preferences,
          muted_authors: parseLines(mutedAuthorsText),
          muted_phrases: parseLines(mutedPhrasesText),
          included_languages: parseLines(includedLanguagesText).map((language) => language.toLowerCase()),
        }),
      });
      setSnapshot(saved);
      setMutedAuthorsText(lines(saved.preferences.muted_authors));
      setMutedPhrasesText(lines(saved.preferences.muted_phrases));
      setIncludedLanguagesText(lines(saved.preferences.included_languages || []));
      setNotice({ kind: "ok", text: "Your Sanctuary view is saved privately on this computer." });
    } catch (error) {
      setNotice({ kind: "error", text: error.message });
    } finally {
      setBusy(false);
    }
  }

  const online = manor.data.health?.status === "ok";

  return (
    <MacksieShell activeWard="sanctuary" className="sanctuary-page" identity={manor.data.identity} nodeName={manor.data.identity?.node_name || manor.data.device?.device_name} online={online} peerCount={Array.isArray(manor.data.mesh) ? manor.data.mesh.length : 0} onRefresh={() => { manor.refresh(); refresh(); }} title="Sanctuary">
      <header className="sanctuary-heading"><div><span>A PERSONAL VIEW · NOTHING HIDDEN FOR OTHERS</span><h1>Sanctuary</h1><p>Choose the corners of Plaza that feel good to you. Your choices only filter this private view.</p></div><button type="button" onClick={refresh}><FiRefreshCw />Refresh</button></header>
      {notice && <div className={`sanctuary-notice ${notice.kind}`}>{notice.kind === "ok" ? <FiCheck /> : <FiAlertTriangle />}{notice.text}</div>}
      <div className="sanctuary-layout">
        <form className="sanctuary-settings" onSubmit={savePreferences}>
          <header><FiSliders /><div><strong>Shape your view</strong><small>Private to this Core</small></div></header>
          <fieldset><legend>Topics to include</legend><p>Choose a few spaces that feel welcoming. With none selected, all Plaza topics are included.</p>
            {snapshot?.topics.length ? <div className="sanctuary-topic-list">{snapshot.topics.map((topic) => <label key={topic.topic_id}><input type="checkbox" checked={preferences.included_topic_ids.includes(topic.topic_id)} onChange={() => toggleTopic(topic.topic_id)} /><span><strong>{topic.name}</strong><small>{topic.rules || "No topic description"}</small></span></label>)}</div> : <div className="sanctuary-empty-topics">No Plaza topics yet. Create one in Plaza, then choose it here.</div>}
          </fieldset>
          <label className="sanctuary-field">Mute authors <small>One identity per line. Their posts remain in Plaza.</small><textarea rows={3} value={mutedAuthorsText} onChange={(event) => setMutedAuthorsText(event.target.value)} placeholder="person@example.net" /></label>
          <label className="sanctuary-field">Mute phrases <small>Posts containing these exact phrases leave your Sanctuary view.</small><textarea rows={3} value={mutedPhrasesText} onChange={(event) => setMutedPhrasesText(event.target.value)} placeholder="phrase to filter" /></label>
          <label className="sanctuary-field">Show selected languages <small>One author-selected language tag per line, such as en, es, or fr-CA. Leave blank to show all languages, including untagged posts.</small><textarea rows={3} value={includedLanguagesText} onChange={(event) => setIncludedLanguagesText(event.target.value)} placeholder="en&#10;es" /></label>
          <label className="sanctuary-adult-toggle"><input type="checkbox" checked={preferences.hide_adult_content ?? true} onChange={(event) => setSnapshot((current) => current ? { ...current, preferences: { ...current.preferences, hide_adult_content: event.target.checked } } : current)} /><span><strong>Hide posts labeled 18+</strong><small>On by default. This uses the author's content label, not an age check.</small></span></label>
          <button className="sanctuary-save" type="submit" disabled={!snapshot || busy}>{busy ? "Saving…" : "Save my view"}</button>
          <p className="sanctuary-private-note"><FiHeart />No source post is changed, deleted, downranked for others, or reported by these controls.</p>
        </form>
        <main className="sanctuary-feed">
          <header><div><span>YOUR GENTLER VIEW</span><h2>{snapshot?.posts.length ?? "Unknown"} posts</h2></div><small>Latest first · no recommendations</small></header>
          {snapshot?.posts.length ? snapshot.posts.map(({ post, topic_name }) => <article key={post.post_id}>
            <header><div><strong>{post.author_identity}</strong><span>{topic_name}</span></div><time dateTime={isoDate(post.created_at_unix)}>{postDate(post.created_at_unix)}</time></header>
            <p>{post.body}</p>
            <footer><span>Signed Plaza post · {post.signature.slice(0, 12)}…</span><a href="/plaza">Open Plaza <FiExternalLink /></a></footer>
          </article>) : <div className="sanctuary-empty"><XuMark /><strong>{snapshot ? "A little quiet, for now." : "Connecting to your Core…"}</strong><p>{snapshot ? "Choose more topics, or visit Plaza to find a space that feels like home." : "Your feed and private preferences live on your own Core."}</p>{snapshot && <a href="/plaza">Explore Plaza <FiExternalLink /></a>}</div>}
        </main>
      </div>
      <footer className="sanctuary-boundary">Sanctuary filters only what you see. The source stays in Plaza. Phrase filters are literal and case-insensitive; they do not classify tone or promise that every post is kind.</footer>
    </MacksieShell>
  );
}
