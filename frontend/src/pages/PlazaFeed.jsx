// The Plaza feed (UI v2): post words, links, photos, stories, songs and
// lives to Everyone, your Kin, one circle, or only yourself. Cheers and
// answers follow the post's audience. Other apps share in by opening the
// Plaza with ?share_url=&share_title=&share_kind=&share_image=.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  FiBarChart2, FiBookOpen, FiEdit2, FiFileText, FiFlag, FiGlobe, FiHash, FiHeart, FiImage, FiLink, FiLock,
  FiMapPin, FiMessageCircle, FiMusic, FiRadio, FiRefreshCw, FiRepeat, FiSearch, FiSend, FiTrash2,
  FiUserCheck, FiUserPlus, FiUsers, FiVideo, FiX,
} from "react-icons/fi";
import { coreRequest } from "../api/coreClient";
import XuEmpty from "../components/XuEmpty";
import LivePicker from "../components/LivePicker";
import { TipButton } from "../components/TipJar";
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

/* Words with their #tags and @names made into doors. */
function RichText({ text, go }) {
  const parts = String(text || "").split(/(#[\p{L}\p{N}_]{1,40}|@[a-z0-9_.-]{2,40})/giu);
  return parts.map((part, i) => {
    if (/^#[\p{L}\p{N}_]+$/u.test(part) && !/^#\d+$/.test(part)) return <button key={i} type="button" className="sq-tag" onClick={() => go(`tag:${part.slice(1).toLowerCase()}`)}>{part}</button>;
    if (/^@[a-z0-9_.-]+$/i.test(part)) return <button key={i} type="button" className="sq-tag" onClick={() => go(`author:${part.slice(1).toLowerCase()}`)}>{part}</button>;
    return <span key={i}>{part}</span>;
  });
}

function Poll({ post, me, act, json }) {
  const poll = post.poll;
  const voted = poll.myVote != null;
  const show = voted || poll.closed || post.mine;
  const left = poll.closesAtUnix - Math.floor(Date.now() / 1000);
  const id = encodeURIComponent(post.id);
  return (
    <div className="sq-poll" role="group" aria-label="Poll">
      {poll.options.map((o, i) => {
        const n = poll.counts[i] || 0;
        const pct = poll.total ? Math.round((n * 100) / poll.total) : 0;
        return <button key={i} type="button" className={`sq-poll-opt${poll.myVote === i ? " on" : ""}`} disabled={!me || poll.closed}
          onClick={() => act(`/api/v1/square/posts/${id}/vote`, json({ option: i }))}>
          {show && <span className="sq-poll-bar" style={{ width: `${pct}%` }} />}
          <span className="sq-poll-word">{o}</span>{show && <b>{pct}%</b>}
        </button>;
      })}
      <small>{poll.total} vote{poll.total === 1 ? "" : "s"} · {poll.closed ? "closed" : left > 86400 ? `${Math.ceil(left / 86400)} days left` : `${Math.max(1, Math.ceil(left / 3600))} hours left`}{!me ? " · sign in to vote" : ""}</small>
    </div>
  );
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
  const [poll, setPoll] = useState(null);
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
    const pollBody = poll ? { options: poll.options.map((o) => o.trim()).filter(Boolean), days: poll.days } : undefined;
    try {
      const r = await coreRequest("/api/v1/square/posts", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ body, attachments: poll ? [] : attachments, audience: kind, circle, poll: pollBody }) });
      setBody(""); setAttachments([]); setPoll(null); clearShared?.();
      onPosted(r.post);
    } catch (e) { setError(String(e.message || e)); }
    setBusy(false);
  };

  return (
    <form className="sq-compose" onSubmit={send}>
      <div className="sq-compose-row">
        <Avatar name={me} />
        <textarea ref={box} rows={body.length > 120 ? 5 : 2} maxLength={5000} placeholder={poll ? "Ask your question" : "Say something, share a link, add a #tag"} value={body}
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
      {poll && <div className="sq-pollform">
        {poll.options.map((o, i) => <div key={i} className="sq-pollform-row">
          <input maxLength={80} placeholder={`Answer ${i + 1}`} value={o} onChange={(e) => setPoll({ ...poll, options: poll.options.map((x, j) => (j === i ? e.target.value : x)) })} />
          {poll.options.length > 2 && <button type="button" className="sq-icon" aria-label="Remove answer" onClick={() => setPoll({ ...poll, options: poll.options.filter((_, j) => j !== i) })}><FiX /></button>}
        </div>)}
        <div className="sq-pollform-row">
          {poll.options.length < 6 && <button type="button" className="sq-btn" onClick={() => setPoll({ ...poll, options: [...poll.options, ""] })}>Add an answer</button>}
          <label>Open for <select value={poll.days} onChange={(e) => setPoll({ ...poll, days: Number(e.target.value) })}>{[1, 3, 7, 14].map((d) => <option key={d} value={d}>{d} day{d === 1 ? "" : "s"}</option>)}</select></label>
        </div>
      </div>}
      {error && <p className="sq-error">{error}</p>}
      <div className="sq-compose-bar">
        <button type="button" className="sq-icon" title="Add a link, photo, video or song" onClick={() => setLinkOpen((o) => !o)}><FiLink /></button>
        <button type="button" className={`sq-icon${poll ? " on" : ""}`} title="Ask a poll" onClick={() => setPoll((p) => (p ? null : { options: ["", ""], days: 3 }))}><FiBarChart2 /></button>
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

function Post({ post, me, onChange, onRemove, onPosted, go }) {
  const [open, setOpen] = useState(false);
  const [editing, setEditing] = useState(null);
  const [passing, setPassing] = useState(null);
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
          <button type="button" className="sq-name" onClick={() => go(`author:${post.author}`)}>{post.author.replace(/^troll:/, "")}</button>
          <small>{post.pinned && <span className="sq-pinned"><FiMapPin /> Pinned · </span>}{post.repostOf && <span><FiRepeat /> passed along · </span>}{ago(post.createdAtUnix)}{post.editedAtUnix ? " · edited" : ""} · <AudienceIcon a={post.audience} /> {audienceWord(post.audience)}</small>
        </div>
        {post.mine && <button type="button" className="sq-icon" title="Change the words" onClick={() => setEditing(editing == null ? post.body : null)}><FiEdit2 /></button>}
        {post.mine && post.audience?.kind === "everyone" && <button type="button" className={`sq-icon${post.pinned ? " on" : ""}`} title={post.pinned ? "Unpin from your page" : "Pin to the top of your page"} onClick={() => act(`/api/v1/square/posts/${id}/pin`, json({ on: !post.pinned }))}><FiMapPin /></button>}
        {post.mayRemove && <button type="button" className="sq-icon" title="Take it down" onClick={async () => { if (window.confirm("Take this post down?")) { const r = await act(`/api/v1/square/posts/${id}`, { method: "DELETE" }); if (r) onRemove(post.id); } }}><FiTrash2 /></button>}
        {me && !post.mine && <button type="button" className="sq-icon" title="Report to the Round Table" onClick={async () => { if (!window.confirm("Report this to the Round Table?")) return; const r = await act(`/api/v1/square/posts/${id}/mark`, json({ mark: "flag" })); if (r) setNote("Thank you. The Round Table will look at it."); }}><FiFlag /></button>}
      </header>
      {post.held && <p className="sq-held">Only you can see this until the Table looks at it.</p>}
      {folded ? <p className="sq-folded">The crowd folded this post ({marks.sink || 0} sinks). <button type="button" className="sq-link" onClick={() => setUnfold(true)}>Show anyway</button></p> : <>
      {editing != null ? <form className="sq-edit" onSubmit={async (e) => { e.preventDefault(); const r = await act(`/api/v1/square/posts/${id}`, { method: "PUT", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ body: editing }) }); if (r) setEditing(null); }}>
        <textarea rows={3} maxLength={5000} value={editing} onChange={(e) => setEditing(e.target.value)} />
        <div><button type="submit" className="sq-btn sq-btn--accent">Save</button> <button type="button" className="sq-btn" onClick={() => setEditing(null)}>Cancel</button></div>
      </form> : post.body && <p className="sq-body"><RichText text={post.body} go={go} /></p>}
      {post.poll && <Poll post={post} me={me} act={act} json={json} />}
      {post.attachments?.length > 0 && <div className="sq-attachments">{post.attachments.map((a, i) => <Attachment key={i} a={a} />)}</div>}
      {post.repostOf && (post.repostOf.gone ? <p className="sq-quiet sq-passed">The first post was taken down or is no longer shared with you.</p> : <div className="sq-passed">
        <header><Avatar name={post.repostOf.author} /><button type="button" className="sq-name" onClick={() => go(`author:${post.repostOf.author}`)}>{post.repostOf.author}</button><small>{ago(post.repostOf.createdAtUnix)}</small></header>
        {post.repostOf.body && <p className="sq-body"><RichText text={post.repostOf.body} go={go} /></p>}
        {post.repostOf.attachments?.length > 0 && <div className="sq-attachments">{post.repostOf.attachments.map((a, i) => <Attachment key={i} a={a} />)}</div>}
      </div>)}
      </>}
      <footer>
        <button type="button" className={`sq-act${post.cheered ? " on" : ""}`} disabled={!me} title="Rise: lift it up" onClick={() => act(`/api/v1/square/posts/${id}/mark`, json({ mark: "rise" }))}><FiHeart />{post.cheers || ""}<span>Rise</span></button>
        <button type="button" className={`sq-act${marksOpen ? " on" : ""}`} title="The Ten Marks" onClick={() => setMarksOpen((o) => !o)}><span aria-hidden="true">✦</span>{markTotal || ""}<span>Marks</span></button>
        <button type="button" className="sq-act" onClick={() => setOpen((o) => !o)}><FiMessageCircle />{post.comments.length || ""}<span>Answer</span></button>
        {me && post.audience?.kind === "everyone" && !post.held && <button type="button" className={`sq-act${passing != null ? " on" : ""}`} title="Pass it along to your followers" onClick={() => setPassing(passing == null ? "" : null)}><FiRepeat /><span>Pass along</span></button>}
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
      {passing != null && <form className="sq-answer" onSubmit={async (e) => { e.preventDefault(); const r = await act(`/api/v1/square/posts/${id}/repost`, json({ body: passing, audience: "everyone" })); if (r) { setPassing(null); setNote("Passed along to everyone."); onPosted?.(r.post); } }}>
        <input placeholder="Add your own words (optional)" maxLength={5000} value={passing} onChange={(e) => setPassing(e.target.value)} />
        <button type="submit" className="sq-btn sq-btn--accent"><FiRepeat /> Pass along</button>
      </form>}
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

function PersonHeader({ name, me, go }) {
  const [p, setP] = useState(null);
  const [error, setError] = useState(null);
  useEffect(() => {
    let live = true;
    coreRequest(`/api/v1/square/people/${encodeURIComponent(name)}`).then((r) => live && setP(r)).catch((e) => live && setError(String(e.message || e)));
    return () => { live = false; };
  }, [name]);
  if (error) return <p className="sq-error">{error}</p>;
  if (!p) return null;
  const toggle = async () => {
    try {
      const r = await coreRequest("/api/v1/square/follow", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ name, on: !p.followed }) });
      setP({ ...p, followed: r.following, followers: p.followers + (r.following ? 1 : -1) });
    } catch (e) { setError(String(e.message || e)); }
  };
  return (
    <section className="sq-person">
      <Avatar name={p.name} />
      <div className="sq-person-text">
        <h2>{p.name}</h2>
        <small>{p.posts} post{p.posts === 1 ? "" : "s"} · {p.followers} follower{p.followers === 1 ? "" : "s"} · following {p.following}</small>
        {p.mine && p.follows?.length > 0 && <div className="sq-follows">{p.follows.map((f) => <button key={f} type="button" className="sq-tag" onClick={() => go(`author:${f}`)}>@{f}</button>)}</div>}
      </div>
      {!p.mine && <TipButton name={p.name} />}
      {me && !p.mine && <button type="button" className={`sq-btn${p.followed ? "" : " sq-btn--accent"}`} onClick={toggle}>{p.followed ? <><FiUserCheck /> Following</> : <><FiUserPlus /> Follow</>}</button>}
      <button type="button" className="sq-icon" aria-label="Back to everyone" onClick={() => go("everyone")}><FiX /></button>
    </section>
  );
}

function Trending({ go, view }) {
  const [tags, setTags] = useState([]);
  useEffect(() => { coreRequest("/api/v1/square/tags").then((r) => setTags(r.tags || [])).catch(() => {}); }, []);
  if (!tags.length) return null;
  return (
    <div className="sq-trending" aria-label="Talked about this week">
      <FiHash aria-hidden="true" />
      {tags.map((t) => <button key={t.tag} type="button" className={`sq-tag${view === `tag:${t.tag}` ? " on" : ""}`} title={`${t.people} ${t.people === 1 ? "person" : "people"} this week`} onClick={() => go(`tag:${t.tag}`)}>#{t.tag}</button>)}
    </div>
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
  const [query, setQuery] = useState("");
  const go = useCallback((v) => { setView(v); if (!v.startsWith("search:")) setQuery(""); window.scrollTo?.({ top: 0, behavior: "smooth" }); }, []);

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
    ...(me ? [["following", "Following"], ["kin", "Kin"], ...circles.map((c) => [`circle:${c.id}`, c.name]), ["mine", "Mine"]] : []),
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
          <form className="sq-search" role="search" onSubmit={(e) => { e.preventDefault(); const q = query.trim(); if (q) go(q.startsWith("#") ? `tag:${q.slice(1).toLowerCase()}` : q.startsWith("@") ? `author:${q.slice(1).toLowerCase()}` : `search:${q.slice(0, 70)}`); }}>
            <FiSearch aria-hidden="true" /><input placeholder="Search, #tag or @name" value={query} maxLength={70} onChange={(e) => setQuery(e.target.value)} aria-label="Search the Plaza" />
          </form>
          {me && <button type="button" className="sq-tabtool" onClick={() => setCirclesOpen((o) => !o)}><FiUsers /> Circles</button>}
          <button type="button" className="sq-tabtool" aria-label="Refresh" onClick={() => load()}><FiRefreshCw className={loading ? "spin" : ""} /></button>
        </nav>
        {circlesOpen && <Circles circles={circles} onSaved={() => load()} onClose={() => setCirclesOpen(false)} />}
        <Trending go={go} view={view} />
        {view.startsWith("author:") && <PersonHeader key={view} name={view.slice(7)} me={me} go={go} />}
        {(view.startsWith("tag:") || view.startsWith("search:")) && <p className="sq-viewing">{view.startsWith("tag:") ? <>Posts tagged <b>#{view.slice(4)}</b></> : <>Posts with <b>{view.slice(7)}</b></>} <button type="button" className="sq-link" onClick={() => go("everyone")}>Back to everyone</button></p>}
        {view === "live" ? <LivePicker app="plaza" /> : <>
        {error && <p className="sq-error">{error}</p>}
        {posts.map((p) => <Post key={p.id} post={p} me={me} onChange={replace} onRemove={remove} onPosted={(np) => setPosts((list) => [np, ...list])} go={go} />)}
        {!posts.length && !loading && !error && <XuEmpty className="sq-empty" title={view === "everyone" ? "Nothing posted yet" : "Nothing here yet"} text={view === "kin" ? "Posts from the people in your circles land here." : view === "following" ? "Follow people from their page, and their posts land here." : view.startsWith("search:") || view.startsWith("tag:") ? "No posts match that yet." : "Be the first to post."} />}
        {data?.next && <button type="button" className="sq-btn sq-more" disabled={loading} onClick={() => load(data.next)}>Show older posts</button>}
        </>}
      </div>
    </div>
  );
}
