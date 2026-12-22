import { useCallback, useEffect, useState } from "react";
import {
  FiAlertTriangle, FiCheck, FiChevronRight, FiEdit3, FiFlag,
  FiMessageCircle, FiPlus, FiShield, FiUsers,
} from "react-icons/fi";
import { coreRequest } from "../api/coreClient";
import MacksieShell from "../components/MacksieShell";
import { useManorState } from "../hooks/useManorState";
import "../styles/PlazaPage.css";
import XuEmpty from "../components/XuEmpty";
import { isEmbedded } from "../embedded";
import PlazaFeed from "./PlazaFeed";
import "../styles/HeraldNews.css";
import TavernRoom from "../components/TavernRoom";
import { hereWords, loadPrefs, lobbyView, savePrefs, tavernRoads } from "../api/tavern";
import "../styles/TavernPage.css";
import { PLAZA_OPEN_KEY, takePlazaHandoff } from "../api/commons";

const tavernStore = () => { try { return window.localStorage; } catch { return null; } };

function relativeTime(epochSeconds) {
  if (!epochSeconds) return "unknown";
  const elapsed = Math.max(0, Math.floor(Date.now() / 1000) - epochSeconds);
  if (elapsed < 60) return "now";
  if (elapsed < 3600) return `${Math.floor(elapsed / 60)}m`;
  if (elapsed < 86400) return `${Math.floor(elapsed / 3600)}h`;
  return `${Math.floor(elapsed / 86400)}d`;
}

function Empty({ title, text }) {
  return <XuEmpty className="plaza-empty" title={title} text={text} />;
}

export default function PlazaPage() {
  const manor = useManorState();
  const [topics, setTopics] = useState(null);
  const [posts, setPosts] = useState(null);
  const [comments, setComments] = useState(null);
  // Commons hands a board over to talk about (one same-origin key): the
  // Topics view opens on that board's topic.
  const [handed] = useState(() => takePlazaHandoff(tavernStore()));
  const [topicId, setTopicId] = useState(handed || null);
  const [postId, setPostId] = useState(null);
  const [composer, setComposer] = useState(null);
  const [draft, setDraft] = useState({ name: "", rules: "", body: "", language: "en", adult_content: false });
  const [revealedAdultPosts, setRevealedAdultPosts] = useState(() => new Set());
  const [notice, setNotice] = useState(null);
  const [busy, setBusy] = useState(false);
  const [view, setView] = useState(() => (handed || window.location.hash.includes("topics") ? "topics" : "feed"));
  // Tavern inside Plaza: a board whose room stands open gets a Room tab
  // beside its posts (the Core's rooms road, keyed by the board's topic).
  const [rooms, setRooms] = useState(null);
  const [boardTab, setBoardTab] = useState("posts");
  const [tavernPrefs, setTavernPrefs] = useState(() => loadPrefs(tavernStore()));

  const refreshTopics = useCallback(async () => {
    try {
      const next = await coreRequest("/api/v1/plaza/topics");
      setTopics(next);
      setTopicId((current) => current || next[0]?.topic_id || null);
    } catch (error) {
      setTopics(null);
      setNotice({ kind: "error", text: error.message });
    }
  }, []);

  const refreshPosts = useCallback(async (selectedTopic) => {
    if (!selectedTopic) { setPosts([]); setPostId(null); return; }
    try {
      const next = await coreRequest(`/api/v1/plaza/topics/${encodeURIComponent(selectedTopic)}/posts`);
      setPosts(next);
      setPostId((current) => next.some((post) => post.post_id === current) ? current : next[0]?.post_id || null);
    } catch (error) {
      setPosts(null);
      setNotice({ kind: "error", text: error.message });
    }
  }, []);

  const refreshComments = useCallback(async (selectedPost) => {
    if (!selectedPost) { setComments([]); return; }
    try { setComments(await coreRequest(`/api/v1/plaza/posts/${encodeURIComponent(selectedPost)}/comments`)); }
    catch (error) { setComments(null); setNotice({ kind: "error", text: error.message }); }
  }, []);

  useEffect(() => { document.title = "Plaza · Macksie"; refreshTopics(); }, [refreshTopics]);
  useEffect(() => {
    const handedNow = (event) => { if (event.key === PLAZA_OPEN_KEY && event.newValue) { const id = takePlazaHandoff(tavernStore()); if (id) { setView("topics"); setTopicId(id); } } };
    window.addEventListener("storage", handedNow);
    return () => window.removeEventListener("storage", handedNow);
  }, []);
  useEffect(() => { refreshPosts(topicId); }, [refreshPosts, topicId]);
  useEffect(() => {
    if (view !== "topics") return;
    setBoardTab("posts");
    tavernRoads.list().then((answer) => setRooms(lobbyView(answer))).catch(() => setRooms(null));
  }, [view, topicId]);
  useEffect(() => { refreshComments(postId); }, [refreshComments, postId]);

  async function submit(event) {
    event.preventDefault();
    setBusy(true);
    setNotice(null);
    try {
      if (composer === "topic") {
        const created = await coreRequest("/api/v1/plaza/topics", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ name: draft.name, rules: draft.rules }) });
        setTopicId(created.topic_id);
        await refreshTopics();
      } else if (composer === "post") {
        const created = await coreRequest(`/api/v1/plaza/topics/${encodeURIComponent(topicId)}/posts`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ body: draft.body, language: draft.language || null, adult_content: draft.adult_content }) });
        await refreshPosts(topicId);
        setPostId(created.post_id);
      } else if (composer === "comment") {
        await coreRequest(`/api/v1/plaza/posts/${encodeURIComponent(postId)}/comments`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ body: draft.body, parent_comment_id: null }) });
        await refreshComments(postId);
      }
      setDraft({ name: "", rules: "", body: "", language: "en", adult_content: false });
      setComposer(null);
      setNotice({ kind: "ok", text: "Signed by this Core and stored locally." });
    } catch (error) {
      setNotice({ kind: "error", text: error.message });
    } finally {
      setBusy(false);
    }
  }

  async function trollFlag(post) {
    setBusy(true);
    try {
      await coreRequest(`/api/v1/plaza/posts/${encodeURIComponent(post.post_id)}/troll-flag`, { method: "POST" });
      setNotice({ kind: "ok", text: "Troll signal signed. This is a public social signal, not a moderation action." });
    } catch (error) {
      setNotice({ kind: "error", text: error.message });
    } finally {
      setBusy(false);
    }
  }

  async function reportPost(post) {
    const reason = window.prompt("What should community stewards review? Include a specific concern, not just disagreement.");
    if (!reason?.trim()) return;
    const details = window.prompt("Optional context or evidence (links are okay):") || "";
    setBusy(true);
    try {
      await coreRequest("/api/v1/sentinel/reports", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          target_identity: post.author_identity,
          source: "plaza",
          source_reference: post.post_id,
          reason: reason.trim(),
          details: details.trim() || null,
        }),
      });
      setNotice({ kind: "ok", text: "Report sent to this Core’s private review queue. Reporting does not hide the post or establish a finding." });
    } catch (error) {
      setNotice({ kind: "error", text: error.message });
    } finally {
      setBusy(false);
    }
  }

  const activeTopic = topics?.find((topic) => topic.topic_id === topicId);
  const activePost = posts?.find((post) => post.post_id === postId);
  const boardRoom = rooms?.rooms.find((room) => room.topicId === topicId) || null;
  const roomTab = boardRoom && boardTab === "room";
  const openTalk = (member) => { try { if (window.top !== window && typeof window.top.macksieOpenTalk === "function") window.top.macksieOpenTalk(member); } catch { /* no Talk here */ } };
  const online = manor.data.health?.status === "ok";

  return (
    <MacksieShell activeWard="plaza" className="plaza-page" identity={manor.data.identity} nodeName={manor.data.identity?.node_name || manor.data.device?.device_name} online={online} peerCount={Array.isArray(manor.data.mesh) ? manor.data.mesh.length : 0} onRefresh={() => { manor.refresh(); refreshTopics(); }} title="Plaza">
      <header className="plaza-heading"><div><h1>Plaza</h1><p>{view === "feed" ? "Post, share and talk. You choose who sees each post." : "Open topics anyone can read and join."}</p></div>
        <div className="herald-heading__actions">
          <div className="herald-switch" role="tablist" aria-label="Plaza">
            <button type="button" role="tab" aria-selected={view === "feed"} className={view === "feed" ? "on" : ""} onClick={() => setView("feed")}>Feed</button>
            <button type="button" role="tab" aria-selected={view === "topics"} className={view === "topics" ? "on" : ""} onClick={() => setView("topics")}>Topics</button>
          </div>
          {view === "topics" && <button type="button" onClick={() => setComposer("topic")}><FiPlus />Start a topic</button>}
        </div></header>
      {view === "feed" ? <PlazaFeed /> : <>
      {notice && <div className={`plaza-notice ${notice.kind}`}>{notice.kind === "ok" ? <FiCheck /> : <FiAlertTriangle />}{notice.text}</div>}
      {composer && <form className="plaza-composer" onSubmit={submit}><header><strong>{composer === "topic" ? "Create a topic" : composer === "post" ? `Post in ${activeTopic?.name || "topic"}` : "Write a reply"}</strong><button type="button" onClick={() => setComposer(null)}>Cancel</button></header>{composer === "topic" ? <><label>Topic name<input required maxLength={128} value={draft.name} onChange={(event) => setDraft({ ...draft, name: event.target.value })} /></label><label>Community rules<textarea rows={4} maxLength={8192} value={draft.rules} onChange={(event) => setDraft({ ...draft, rules: event.target.value })} /></label></> : <><label>Your words<textarea required rows={5} maxLength={composer === "post" ? 16384 : 8192} value={draft.body} onChange={(event) => setDraft({ ...draft, body: event.target.value })} /></label>{composer === "post" && <div className="plaza-post-labels"><label>Post language<select value={draft.language} onChange={(event) => setDraft({ ...draft, language: event.target.value })}><option value="en">English</option><option value="es">Spanish</option><option value="fr">French</option><option value="de">German</option><option value="pt">Portuguese</option><option value="und">Other / not specified</option></select></label><label className="plaza-adult-choice"><input type="checkbox" checked={draft.adult_content} onChange={(event) => setDraft({ ...draft, adult_content: event.target.checked })} /><span>Label this post as adult (18+)<small>Plaza will show a content warning. This label is not age verification.</small></span></label></div>}</>}<footer><span><FiShield />Your post carries your name</span><button type="submit" disabled={busy}>{busy ? "Posting…" : composer === "topic" ? "Create topic" : "Post"}</button></footer></form>}
      <div className="plaza-layout">
        <aside className="plaza-topics"><header><strong><FiUsers />Topics</strong><small>{Array.isArray(topics) ? topics.length : "Unknown"}</small></header>{topics?.length ? topics.map((topic) => <button type="button" className={topicId === topic.topic_id ? "active" : ""} onClick={() => { setTopicId(topic.topic_id); setNotice(null); }} key={topic.topic_id}><span>#</span><div><strong>{topic.name}</strong><small>Founded by {topic.founder_identity}</small></div><FiChevronRight /></button>) : <Empty title={Array.isArray(topics) ? "No topics yet" : "Topics did not load"} text={Array.isArray(topics) ? "Start the first topic." : "Try again in a moment."} />}</aside>
        <main className="plaza-feed"><header><div><small>TOPIC</small><h2>{activeTopic?.name || "Choose a topic"}</h2><p>{activeTopic?.rules || "No topic is selected."}</p></div><button type="button" disabled={!activeTopic} onClick={() => setComposer("post")}><FiEdit3 />New post</button></header>{boardRoom && <div className="herald-switch plaza-room-tabs" role="tablist" aria-label="This board"><button type="button" role="tab" aria-selected={!roomTab} className={!roomTab ? "on" : ""} onClick={() => setBoardTab("posts")}>Posts</button><button type="button" role="tab" aria-selected={roomTab} className={roomTab ? "on" : ""} onClick={() => setBoardTab("room")}>Room · {hereWords(boardRoom.here)}</button></div>}{roomTab ? <TavernRoom topicId={boardRoom.topicId} me={rooms?.member || ""} screenName={tavernPrefs.screenName} prefs={tavernPrefs} onPrefs={(change) => setTavernPrefs((cur) => { const next = { ...cur, ...change }; savePrefs(tavernStore(), next); return next; })} onOpenTalk={openTalk} onClosed={() => { setBoardTab("posts"); setRooms(null); }} embedded /> : posts?.length ? posts.map((post) => { const revealed = revealedAdultPosts.has(post.post_id); return <article className={postId === post.post_id ? "active" : ""} key={post.post_id} onClick={() => setPostId(post.post_id)}><header><span className="plaza-avatar">{post.author_identity.slice(0, 1).toUpperCase()}</span><div><strong>{post.author_identity}</strong><small>{relativeTime(post.created_at_unix)}{post.language && post.language !== "und" ? ` · ${post.language}` : ""}</small></div><button type="button" disabled={busy} onClick={(event) => { event.stopPropagation(); reportPost(post); }} title="Send a private report to local stewards"><FiShield /></button><button type="button" disabled={busy} onClick={(event) => { event.stopPropagation(); trollFlag(post); }} title="Community signal, not a moderation decision"><FiFlag /></button></header>{post.adult_content && !revealed ? <div className="plaza-content-warning"><strong>Adult content · 18+</strong><span>This creator labeled the post as adult content.</span><button type="button" onClick={(event) => { event.stopPropagation(); setRevealedAdultPosts((current) => new Set(current).add(post.post_id)); }}>Show post</button></div> : <><p>{post.body}</p>{post.adult_content && <small className="plaza-adult-badge">18+ · adult content</small>}</>}<footer><span><FiMessageCircle />{post.post_id === postId && Array.isArray(comments) ? comments.length : "Open"} replies</span>{isEmbedded() && <a className="plaza-check-this" href={`../index.html#/proof/ask/${encodeURIComponent(post.post_id)}`} target="_top" onClick={(event) => event.stopPropagation()} title="Carry this post into Proof, to be checked">Check this</a>}<b>{post.signature.slice(0, 10)}…</b></footer></article>; }) : <Empty title={Array.isArray(posts) ? "No posts here" : "Posts unavailable"} text={Array.isArray(posts) ? "Write the first post in this topic." : "Core could not read this topic."} />}</main>
        <aside className="plaza-thread"><header><strong><FiMessageCircle />Thread</strong><button type="button" disabled={!activePost} onClick={() => setComposer("comment")}><FiPlus /></button></header>{activePost && <div className="plaza-thread-origin"><small>Replying to</small><p>{activePost.body}</p></div>}{comments?.length ? comments.map((comment) => <article key={comment.comment_id}><strong>{comment.author_identity}</strong><p>{comment.body}</p><small>{relativeTime(comment.created_at_unix)} · {comment.signature.slice(0, 8)}…</small></article>) : <Empty title={Array.isArray(comments) ? "No replies" : "Thread unavailable"} text={activePost ? "Write the first answer." : "Select a post to open its thread."} />}</aside>
      </div>
      </>}
    </MacksieShell>
  );
}
