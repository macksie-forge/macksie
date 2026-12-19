// The Plaza feed (UI v2): post words, links, photos, stories, songs and
// lives to Everyone, your Kin, one circle, or only yourself. Cheers and
// answers follow the post's audience. Other apps share in by opening the
// Plaza with ?share_url=&share_title=&share_kind=&share_image=.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  FiBookOpen, FiFileText, FiFlag, FiGlobe, FiHeart, FiImage, FiLink, FiLock,
  FiMessageCircle, FiMusic, FiRadio, FiRefreshCw, FiSend, FiTrash2, FiUsers, FiVideo, FiX,
} from "react-icons/fi";
import { coreRequest } from "../api/coreClient";
import XuEmpty from "../components/XuEmpty";
import LivePicker from "../components/LivePicker";
import { takePendingShare } from "../share";
import "../styles/PlazaFeed.css";

/* The Ten Marks (the Round Table's language): Rise is the cheer, Flag is
 * the report. Counts are raw, never ranked. */
const TEN_MARKS = [
  ["rise", "Rise", "🦋", "Lift it up"],
  ["witness", "Witness", "👀", "I saw this; it matters"],
  ["protect", "Protect", "🛡️", "Stand by the person who posted"],
  ["validate", "Validate", "✅", "This is true"],
  ["dispute", "Dispute", "⚖️", "This is not right"],
  ["sink", "Sink", "👎", "Push it down"],
  ["appeal", "Appeal", "🔄", "Ask the Table to look again"],
  ["redeem", "Redeem", "♻️", "They made it right"],
  ["flag", "Flag", "🚩", "Report it to the Round Table"],
  ["quarantine", "Quarantine", "🔥", "Danger: hide it now and summon the Table"],
];

const KIND_ICON = { link: FiLink, photo: FiImage, story: FiFileText, book: FiBookOpen, track: FiMusic, video: FiVideo, live: FiRadio, place: FiGlobe, app: FiGlobe };
const KIND_WORD = { link: "Link", photo: "Photo", story: "Story", book: "Book", track: "Song", video: "Video", live: "Live", place: "Place", app: "App" };

function ago(unix) {
  const s = Math.max(0, Math.floor(Date.now() / 1000) - unix);
  if (s < 60) return "now";
  if (s < 3600) return `${Math.floor(s / 60)}m`;
  if (s < 86400) return `${Math.floor(s / 3600)}h`;
  if (s < 86400 * 7) return `${Math.floor(s / 86400)}d`;
  return new Date(unix * 1000).toLocaleDateString();
}

function audienceWord(a) {
  if (!a) return "";
  if (a.kind === "everyone") return "Everyone";
  if (a.kind === "kin") return "Kin";
  if (a.kind === "only_me") return "Only me";
  return a.name ? `Circle: ${a.name}` : "A circle";
}

function AudienceIcon({ a }) {
  if (a?.kind === "everyone") return <FiGlobe />;
  if (a?.kind === "only_me") return <FiLock />;
  return <FiUsers />;
}

function Avatar({ name }) {
  const letter = (name || "?").replace(/^troll:/, "").slice(0, 1).toUpperCase();
  let hue = 0;
  for (const ch of name || "") hue = (hue * 31 + ch.charCodeAt(0)) % 360;
  return <span className="sq-avatar" style={{ "--hue": hue }} aria-hidden="true">{letter}</span>;
}

function Attachment({ a }) {
  const Icon = KIND_ICON[a.kind] || FiLink;
  const external = /^https?:/i.test(a.url);
  if (a.kind === "photo" && a.image) {
    return <a className="sq-photo" href={a.url} target={external ? "_blank" : "_top"} rel="noreferrer"><img src={a.image} alt={a.title || "Photo"} loading="lazy" /></a>;
  }
  return (
    <a className="sq-card" href={a.url} target={external ? "_blank" : "_top"} rel="noreferrer">
      {a.image ? <img src={a.image} alt="" loading="lazy" /> : <span className="sq-card-icon"><Icon /></span>}
      <span className="sq-card-text">
        <small><Icon /> {KIND_WORD[a.kind] || "Link"}{a.kind === "live" ? " now" : ""}</small>
        <strong>{a.title || a.url}</strong>
        {a.note && <em>{a.note}</em>}
      </span>
    </a>
  );
}

function Composer({ me, circles, onPosted, shared, clearShared }) {
  const [body, setBody] = useState("");
  const [audience, setAudience] = useState("everyone");
  const [attachments, setAttachments] = useState(() => (shared ? [shared] : []));
  const [linkOpen, setLinkOpen] = useState(false);
  const [link, setLink] = useState({ kind: "link", url: "", title: "", image: "" });
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState(null);
  const box = useRef(null);

  useEffect(() => { if (shared) { setAttachments([shared]); box.current?.focus(); } }, [shared]);

  if (!me) {
    return <div className="sq-compose sq-compose--guest"><p>Anyone can read the Plaza. <a href="#/" target="_top">Sign in or start an account</a> to post, cheer and answer.</p></div>;
  }

  const addLink = () => {
    const url = link.url.trim();
    if (!/^https?:\/\//i.test(url)) { setError("A link starts with https://"); return; }
    setAttachments((list) => [...list, { ...link, url, kind: link.image && link.kind === "link" ? "photo" : link.kind }].slice(0, 8));
    setLink({ kind: "link", url: "", title: "", image: "" });
    setLinkOpen(false);
    setError(null);
  };

  const send = async (event) => {
    event.preventDefault();
    if (!body.trim() && !attachments.length) return;
    setBusy(true); setError(null);
    const [kind, circle] = audience.startsWith("circle:") ? ["circle", audience.slice(7)] : [audience, null];
    try {
      const r = await coreRequest("/api/v1/square/posts", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ body, attachments, audience: kind, circle }) });
      setBody(""); setAttachments([]); clearShared?.();
      onPosted(r.post);
    } catch (e) { setError(String(e.message || e)); }
    setBusy(false);
  };

  return (
    <form className="sq-compose" onSubmit={send}>
      <div className="sq-compose-row">
        <Avatar name={me} />
        <textarea ref={box} rows={body.length > 120 ? 5 : 2} maxLength={5000} placeholder="Say something, or share a link" value={body}
          onChange={(e) => setBody(e.target.value)}
          onKeyDown={(e) => { if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) send(e); }} />
      </div>
      {attachments.length > 0 && <div className="sq-attached">{attachments.map((a, i) => (
        <span key={i} className="sq-chip">{(KIND_WORD[a.kind] || "Link")}: {a.title || a.url}<button type="button" aria-label="Remove" onClick={() => setAttachments((l) => l.filter((_, j) => j !== i))}><FiX /></button></span>
      ))}</div>}
      {linkOpen && <div className="sq-linkform">
        <select value={link.kind} onChange={(e) => setLink({ ...link, kind: e.target.value })} aria-label="What it is">
          {["link", "photo", "video", "track", "book", "story", "live"].map((k) => <option key={k} value={k}>{KIND_WORD[k]}</option>)}
        </select>
        <input placeholder="https://" value={link.url} onChange={(e) => setLink({ ...link, url: e.target.value })} aria-label="Address" />
        <input placeholder="Title (optional)" value={link.title} onChange={(e) => setLink({ ...link, title: e.target.value })} aria-label="Title" />
        <input placeholder="Picture address (optional)" value={link.image} onChange={(e) => setLink({ ...link, image: e.target.value })} aria-label="Picture" />
        <button type="button" className="sq-btn" onClick={addLink}>Add</button>
      </div>}
      {error && <p className="sq-error">{error}</p>}
      <div className="sq-compose-bar">
        <button type="button" className="sq-icon" title="Add a link, photo, video or song" onClick={() => setLinkOpen((o) => !o)}><FiLink /></button>
        <label className="sq-audience">
          <AudienceIcon a={{ kind: audience.startsWith("circle:") ? "circle" : audience }} />
          <select value={audience} onChange={(e) => setAudience(e.target.value)} aria-label="Who sees it">
            <option value="everyone">Everyone</option>
            <option value="kin">Kin</option>
            {circles.map((c) => <option key={c.id} value={`circle:${c.id}`}>Circle: {c.name}</option>)}
            <option value="only_me">Only me</option>
          </select>
        </label>
        <span className="sq-grow" />
        <button type="submit" className="sq-btn sq-btn--accent" disabled={busy || (!body.trim() && !attachments.length)}><FiSend />{busy ? "Posting" : "Post"}</button>
      </div>
    </form>
  );
}

function Post({ post, me, onChange, onRemove }) {
  const [open, setOpen] = useState(false);
  const [answer, setAnswer] = useState("");
  const [note, setNote] = useState(null);
  const [marksOpen, setMarksOpen] = useState(false);
  const [unfold, setUnfold] = useState(false);
  const marks = post.marks || {};
  const markTotal = Object.entries(marks).filter(([w]) => w !== "rise").reduce((n, [, v]) => n + (v || 0), 0);
  const folded = post.collapsed && !unfold && !post.mine;
  const act = async (path, opts) => {
    try { const r = await coreRequest(path, opts); if (r.post) onChange(r.post); return r; }
    catch (e) { setNote(String(e.message || e)); return null; }
  };
  const json = (body) => ({ method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });
  const id = encodeURIComponent(post.id);
  return (
    <article className={`sq-post${post.held ? " sq-post--held" : ""}`}>
      <header>
        <Avatar name={post.author} />
        <div className="sq-who">
          <strong>{post.author.replace(/^troll:/, "")}</strong>
          <small>{ago(post.createdAtUnix)} · <AudienceIcon a={post.audience} /> {audienceWord(post.audience)}</small>
        </div>
        {post.mayRemove && <button type="button" className="sq-icon" title="Take it down" onClick={async () => { if (window.confirm("Take this post down?")) { const r = await act(`/api/v1/square/posts/${id}`, { method: "DELETE" }); if (r) onRemove(post.id); } }}><FiTrash2 /></button>}
        {me && !post.mine && <button type="button" className="sq-icon" title="Report to the Round Table" onClick={async () => { if (!window.confirm("Report this to the Round Table?")) return; const r = await act(`/api/v1/square/posts/${id}/mark`, json({ mark: "flag" })); if (r) setNote("Thank you. The Round Table will look at it."); }}><FiFlag /></button>}
      </header>
      {post.held && <p className="sq-held">Only you can see this until the Table looks at it.</p>}
      {folded ? <p className="sq-folded">The crowd folded this post ({marks.sink || 0} sinks). <button type="button" className="sq-link" onClick={() => setUnfold(true)}>Show anyway</button></p> : <>
      {post.body && <p className="sq-body">{post.body}</p>}
      {post.attachments?.length > 0 && <div className="sq-attachments">{post.attachments.map((a, i) => <Attachment key={i} a={a} />)}</div>}
      </>}
      <footer>
        <button type="button" className={`sq-act${post.cheered ? " on" : ""}`} disabled={!me} title="Rise: lift it up" onClick={() => act(`/api/v1/square/posts/${id}/mark`, json({ mark: "rise" }))}><FiHeart />{post.cheers || ""}<span>Rise</span></button>
        <button type="button" className={`sq-act${marksOpen ? " on" : ""}`} title="The Ten Marks" onClick={() => setMarksOpen((o) => !o)}><span aria-hidden="true">✦</span>{markTotal || ""}<span>Marks</span></button>
        <button type="button" className="sq-act" onClick={() => setOpen((o) => !o)}><FiMessageCircle />{post.comments.length || ""}<span>Answer</span></button>
        {post.reports != null && post.reports > 0 && <small className="sq-reports">{post.reports} report{post.reports === 1 ? "" : "s"}</small>}
      </footer>
      {marksOpen && <div className="sq-marks" role="group" aria-label="The Ten Marks">
        {TEN_MARKS.map(([word, label, glyph, hint]) => {
          const mine = (post.myMarks || []).includes(word);
          const own = post.mine && ["sink", "flag", "quarantine"].includes(word);
          return <button key={word} type="button" className={`sq-mark${mine ? " on" : ""} sq-mark--${word}`} disabled={!me || own} title={hint}
            onClick={async () => {
              if ((word === "flag" || word === "quarantine") && !mine && !window.confirm(word === "flag" ? "Report this to the Round Table?" : "Quarantine summons the Round Table now. Use it only for real danger. Go ahead?")) return;
              const r = await act(`/api/v1/square/posts/${id}/mark`, json({ mark: word }));
              if (r && word === "flag" && !mine) setNote("Thank you. The Round Table will look at it.");
            }}>
            <span aria-hidden="true">{glyph}</span>{label}<b>{marks[word] || ""}</b>
          </button>;
        })}
      </div>}
      {note && <p className="sq-note">{note}</p>}
      {open && <div className="sq-thread">
        {post.comments.map((c) => <div key={c.id} className="sq-comment">
          <Avatar name={c.author} />
          <div><strong>{c.author.replace(/^troll:/, "")}</strong> <small>{ago(c.createdAtUnix)}</small><p>{c.body}</p></div>
          {c.mayRemove && <button type="button" className="sq-icon" title="Remove" onClick={() => act(`/api/v1/square/posts/${id}/comments/${encodeURIComponent(c.id)}`, { method: "DELETE" })}><FiX /></button>}
        </div>)}
        {me ? <form className="sq-answer" onSubmit={async (e) => { e.preventDefault(); if (!answer.trim()) return; const r = await act(`/api/v1/square/posts/${id}/comments`, json({ body: answer })); if (r) setAnswer(""); }}>
          <input placeholder="Write an answer" maxLength={2000} value={answer} onChange={(e) => setAnswer(e.target.value)} />
          <button type="submit" className="sq-icon" aria-label="Send"><FiSend /></button>
        </form> : <p className="sq-quiet">Sign in to answer.</p>}
      </div>}
    </article>
  );
}

function Circles({ circles, onSaved, onClose }) {
  const [editing, setEditing] = useState(null);
  const [error, setError] = useState(null);
  const save = async (e) => {
    e.preventDefault();
    const members = editing.members.split(/[\s,]+/).map((m) => m.trim()).filter(Boolean);
    try {
      await coreRequest("/api/v1/square/circles", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ id: editing.id || null, name: editing.name, members }) });
      setEditing(null); setError(null); onSaved();
    } catch (err) { setError(String(err.message || err)); }
  };
  const remove = async (c) => {
    if (!window.confirm(`Remove the circle ${c.name}? Posts shared with it become private to you.`)) return;
    try { await coreRequest(`/api/v1/square/circles/${encodeURIComponent(c.id)}`, { method: "DELETE" }); onSaved(); }
    catch (err) { setError(String(err.message || err)); }
  };
  const openEdit = async (c) => {
    try {
      const r = await coreRequest("/api/v1/square/circles");
      const full = (r.circles || []).find((x) => x.id === c.id);
      setEditing({ id: c.id, name: c.name, members: (full?.members || []).join(", ") });
    } catch { setEditing({ id: c.id, name: c.name, members: "" }); }
  };
  return (
    <section className="sq-circles" aria-label="Your circles">
      <header><strong><FiUsers /> Your circles</strong><button type="button" className="sq-icon" aria-label="Close" onClick={onClose}><FiX /></button></header>
      <p className="sq-quiet">Circles are your own lists of Kin. Nobody is told which circles they are in.</p>
      <ul>{circles.map((c) => <li key={c.id}><button type="button" className="linkish" onClick={() => openEdit(c)}>{c.name}</button><small>{c.count} {c.count === 1 ? "person" : "people"}</small><button type="button" className="sq-icon" aria-label={`Remove ${c.name}`} onClick={() => remove(c)}><FiTrash2 /></button></li>)}</ul>
      {editing ? <form onSubmit={save} className="sq-circle-form">
        <input required maxLength={60} placeholder="Circle name (Family, Work...)" value={editing.name} onChange={(e) => setEditing({ ...editing, name: e.target.value })} />
        <textarea rows={3} placeholder="Member names, separated by commas" value={editing.members} onChange={(e) => setEditing({ ...editing, members: e.target.value })} />
        <div><button type="submit" className="sq-btn sq-btn--accent">Save circle</button> <button type="button" className="sq-btn" onClick={() => setEditing(null)}>Cancel</button></div>
      </form> : <button type="button" className="sq-btn" onClick={() => setEditing({ name: "", members: "" })}>New circle</button>}
      {error && <p className="sq-error">{error}</p>}
    </section>
  );
}

export default function PlazaFeed() {
  const [view, setView] = useState("everyone");
  const [data, setData] = useState(null);
  const [posts, setPosts] = useState([]);
  const [error, setError] = useState(null);
  const [loading, setLoading] = useState(false);
  const [circlesOpen, setCirclesOpen] = useState(false);
  const [shared, setShared] = useState(() => takePendingShare());

  const load = useCallback(async (before) => {
    if (view === "live") return;
    setLoading(true);
    try {
      const q = new URLSearchParams({ view });
      if (before) q.set("before", String(before));
      const r = await coreRequest(`/api/v1/square?${q}`);
      setData(r);
      setPosts((old) => (before ? [...old, ...r.posts] : r.posts));
      setError(null);
    } catch (e) { setError(String(e.message || e)); }
    setLoading(false);
  }, [view]);

  useEffect(() => { load(); }, [load]);
  useEffect(() => {
    const t = setInterval(() => { if (document.visibilityState === "visible") load(); }, 60000);
    return () => clearInterval(t);
  }, [load]);

  const me = data?.me || null;
  const circles = data?.circles || [];
  const tabs = useMemo(() => [
    ["everyone", "Everyone"],
    ...(me ? [["kin", "Kin"], ...circles.map((c) => [`circle:${c.id}`, c.name]), ["mine", "Mine"]] : []),
    ["live", "● Live"],
  ], [me, circles]);

  const replace = (p) => setPosts((list) => list.map((x) => (x.id === p.id ? p : x)));
  const remove = (id) => setPosts((list) => list.filter((x) => x.id !== id));

  return (
    <div className="sq">
      <div className="sq-main">
        <Composer me={me} circles={circles} shared={shared} clearShared={() => setShared(null)} onPosted={(p) => setPosts((list) => [p, ...list])} />
        <nav className="sq-tabs" aria-label="Whose posts">
          {tabs.map(([id, word]) => <button key={id} type="button" className={view === id ? "on" : ""} onClick={() => setView(id)}>{word}</button>)}
          <span className="sq-grow" />
          {me && <button type="button" className="sq-tabtool" onClick={() => setCirclesOpen((o) => !o)}><FiUsers /> Circles</button>}
          <button type="button" className="sq-tabtool" aria-label="Refresh" onClick={() => load()}><FiRefreshCw className={loading ? "spin" : ""} /></button>
        </nav>
        {circlesOpen && <Circles circles={circles} onSaved={() => load()} onClose={() => setCirclesOpen(false)} />}
        {view === "live" ? <LivePicker app="plaza" /> : <>
        {error && <p className="sq-error">{error}</p>}
        {posts.map((p) => <Post key={p.id} post={p} me={me} onChange={replace} onRemove={remove} />)}
        {!posts.length && !loading && !error && <XuEmpty className="sq-empty" title={view === "everyone" ? "Nothing posted yet" : "Nothing here yet"} text={view === "kin" ? "Posts from the people in your circles land here." : "Be the first to post."} />}
        {data?.next && <button type="button" className="sq-btn sq-more" disabled={loading} onClick={() => load(data.next)}>Show older posts</button>}
        </>}
      </div>
    </div>
  );
}
