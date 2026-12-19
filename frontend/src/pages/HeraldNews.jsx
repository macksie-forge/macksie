/* The Herald's news reader (founder 2026-12-16): "like google news that
 * automatically does shit", "the best most customizable news app ever
 * made that automatically has every single rss feed built in".
 *
 * Everything a reader chooses lives on this device (localStorage
 * "macksie.herald.v2"): followed feeds, followed topics, muted words,
 * text size. Nothing about what you read leaves your Core.
 */
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  FiArrowLeft, FiCheck, FiExternalLink, FiPlus, FiRefreshCw, FiSearch, FiShare2, FiSliders, FiX,
} from "react-icons/fi";
import { coreRequest } from "../api/coreClient";
import { shareToPlaza } from "../share";
import XuEmpty from "../components/XuEmpty";

const PREFS_KEY = "macksie.herald.v2";
const REFRESH_MS = 5 * 60 * 1000;

function loadPrefs() {
  try {
    const raw = JSON.parse(localStorage.getItem(PREFS_KEY) || "{}");
    return {
      feeds: Array.isArray(raw.feeds) ? raw.feeds : [],
      topics: Array.isArray(raw.topics) ? raw.topics : [],
      mute: Array.isArray(raw.mute) ? raw.mute : [],
      size: Number(raw.size) || 18,
    };
  } catch {
    return { feeds: [], topics: [], mute: [], size: 18 };
  }
}

function savePrefs(prefs) {
  try { localStorage.setItem(PREFS_KEY, JSON.stringify(prefs)); } catch { /* private mode */ }
}

export function timeAgo(unix, now = Date.now() / 1000) {
  if (!unix) return "";
  const s = Math.max(0, now - unix);
  if (s < 90) return "just now";
  if (s < 3600) return `${Math.round(s / 60)} min ago`;
  if (s < 86400) return `${Math.round(s / 3600)} h ago`;
  if (s < 7 * 86400) return `${Math.round(s / 86400)} d ago`;
  return new Date(unix * 1000).toLocaleDateString(undefined, { month: "short", day: "numeric" });
}

export function isMuted(story, mute) {
  if (!mute.length) return false;
  const hay = `${story.lead.title} ${story.lead.summary} ${story.lead.source}`.toLowerCase();
  return mute.some((word) => word && hay.includes(word.toLowerCase()));
}

function safeLink(link) {
  try {
    const url = new URL(link, window.location.href);
    return url.protocol === "https:" || url.protocol === "http:" ? url.href : "";
  } catch { return ""; }
}

function StoryCard({ story, onRead, big }) {
  const [open, setOpen] = useState(false);
  const { lead, also } = story;
  return (
    <article className={`news-card${big ? " news-card--big" : ""}${lead.image ? "" : " news-card--plain"}`}>
      <button type="button" className="news-card__main" onClick={() => onRead(lead)}>
        {lead.image && <img src={lead.image} alt="" loading="lazy" referrerPolicy="no-referrer" onError={(e) => { e.currentTarget.style.display = "none"; }} />}
        <div className="news-card__words">
          <small className="news-card__source">{lead.source}<span> · {timeAgo(lead.publishedUnix)}</span></small>
          <h3>{lead.title}</h3>
          {lead.summary && <p>{lead.summary}</p>}
        </div>
      </button>
      <button type="button" className="news-card__share" aria-label="Share to Plaza" title="Share to Plaza" onClick={() => shareToPlaza({ kind: "story", url: lead.link, title: lead.title, image: lead.image, note: lead.source })}><FiShare2 /></button>
      {also.length > 0 && (
        <div className="news-card__also">
          <button type="button" className="news-card__more" aria-expanded={open} onClick={() => setOpen(!open)}>
            {open ? "Hide other sources" : `${also.length} more ${also.length === 1 ? "source" : "sources"}`}
          </button>
          {open && (
            <ul>
              {also.map((item) => (
                <li key={item.link}>
                  <button type="button" onClick={() => onRead(item)}>
                    <strong>{item.source}</strong><span>{item.title}</span><small>{timeAgo(item.publishedUnix)}</small>
                  </button>
                </li>
              ))}
            </ul>
          )}
        </div>
      )}
    </article>
  );
}

function Reader({ item, size, setSize, onClose }) {
  const [article, setArticle] = useState(null);
  const [failed, setFailed] = useState("");
  const link = safeLink(item.link);
  const local = item.feedId === "soapbox";

  useEffect(() => {
    let live = true;
    setArticle(null);
    setFailed("");
    if (local) return undefined;
    coreRequest(`/api/v1/news/article?url=${encodeURIComponent(item.link)}`)
      .then((a) => { if (live) setArticle(a); })
      .catch((e) => { if (live) setFailed(e.message); });
    return () => { live = false; };
  }, [item.link, local]);

  useEffect(() => {
    const key = (e) => { if (e.key === "Escape") onClose(); };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [onClose]);

  const paragraphs = article?.paragraphs || [];
  return (
    <div className="news-reader" role="dialog" aria-modal="true" aria-label={item.title}>
      <div className="news-reader__bar">
        <button type="button" onClick={onClose}><FiArrowLeft />Back to the news</button>
        <span className="news-reader__size">
          <button type="button" aria-label="Smaller text" onClick={() => setSize(Math.max(14, size - 2))}>A−</button>
          <button type="button" aria-label="Bigger text" onClick={() => setSize(Math.min(30, size + 2))}>A+</button>
        </span>
        {link && <button type="button" onClick={() => shareToPlaza({ kind: "story", url: link, title: item.title, image: item.image, note: item.source })}><FiShare2 />Share to Plaza</button>}
        {link && <a href={link} target="_blank" rel="noopener noreferrer"><FiExternalLink />Open the original</a>}
      </div>
      <article className="news-reader__page" style={{ fontSize: `${size}px` }}>
        <small className="news-card__source">{article?.site || item.source} · {timeAgo(item.publishedUnix)}</small>
        <h1>{article?.title || item.title}</h1>
        {(article?.image || item.image) && <img src={article?.image || item.image} alt="" referrerPolicy="no-referrer" onError={(e) => { e.currentTarget.style.display = "none"; }} />}
        {local ? (
          <p>{item.summary} <a href={link}>Read it on the Soapbox</a></p>
        ) : !article && !failed ? (
          <p className="news-quiet">Opening the story…</p>
        ) : paragraphs.length ? (
          paragraphs.map((p, i) => <p key={i}>{p}</p>)
        ) : (
          <div className="news-quiet">
            <p>{item.summary || "This site keeps its story behind its own page."}</p>
            <p>{failed ? "The story could not be opened here." : "This story could not be shown here."} {link && <a href={link} target="_blank" rel="noopener noreferrer">Read it on {item.source}</a>}</p>
          </div>
        )}
      </article>
    </div>
  );
}

function Customize({ directory, prefs, setPrefs, onClose }) {
  const [q, setQ] = useState("");
  const [topic, setTopic] = useState("");
  const [country, setCountry] = useState("");
  const [address, setAddress] = useState("");
  const [adding, setAdding] = useState(false);
  const [note, setNote] = useState("");
  const [muteWord, setMuteWord] = useState("");
  const feeds = directory?.feeds || [];
  const followed = new Set(prefs.feeds);
  const shown = useMemo(() => {
    const needle = q.trim().toLowerCase();
    return feeds
      .filter((f) => !topic || f.topic === topic)
      .filter((f) => !country || f.country === country)
      .filter((f) => !needle || `${f.title} ${f.about} ${f.url}`.toLowerCase().includes(needle))
      .slice(0, 300);
  }, [feeds, q, topic, country]);

  function toggle(id) {
    const next = followed.has(id) ? prefs.feeds.filter((x) => x !== id) : [...prefs.feeds, id];
    setPrefs({ ...prefs, feeds: next });
  }

  async function add(event) {
    event.preventDefault();
    if (!address.trim()) return;
    setAdding(true);
    setNote("");
    try {
      const { feed } = await coreRequest("/api/v1/news/feeds", {
        method: "POST", headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ address: address.trim(), topic: topic || "" }),
      });
      directory.feeds.push(feed);
      setPrefs({ ...prefs, feeds: [...new Set([...prefs.feeds, feed.id])] });
      setNote(`Added ${feed.title}. Its stories are in your news now.`);
      setAddress("");
    } catch (e) {
      setNote(e.message);
    } finally { setAdding(false); }
  }

  function addMute(event) {
    event.preventDefault();
    const word = muteWord.trim();
    if (!word || prefs.mute.includes(word)) return;
    setPrefs({ ...prefs, mute: [...prefs.mute, word] });
    setMuteWord("");
  }

  const topics = Object.entries(directory?.topics || {}).sort((a, b) => b[1] - a[1]);
  const countries = Object.keys(directory?.countries || {}).sort();

  return (
    <div className="news-custom" role="dialog" aria-modal="true" aria-label="Make the news yours">
      <header>
        <div><h2>Make the news yours</h2><p>{feeds.length} sources built in. Follow any of them, add any site, hide words you never want to see.</p></div>
        <button type="button" className="news-icon" aria-label="Close" onClick={onClose}><FiX /></button>
      </header>

      <form className="news-add" onSubmit={add}>
        <input value={address} onChange={(e) => setAddress(e.target.value)} placeholder="Add any site or feed, like example.com" aria-label="Site or feed address" />
        <button type="submit" disabled={adding}><FiPlus />{adding ? "Looking…" : "Add"}</button>
      </form>
      {note && <p className="news-note">{note}</p>}

      <div className="news-custom__filters">
        <label className="news-search"><FiSearch /><input value={q} onChange={(e) => setQ(e.target.value)} placeholder="Find a source" aria-label="Find a source" /></label>
        <select value={topic} onChange={(e) => setTopic(e.target.value)} aria-label="Topic">
          <option value="">Every topic</option>
          {topics.map(([t, n]) => <option key={t} value={t}>{t} ({n})</option>)}
        </select>
        <select value={country} onChange={(e) => setCountry(e.target.value)} aria-label="Country">
          <option value="">Every country</option>
          {countries.map((c) => <option key={c} value={c}>{c}</option>)}
        </select>
      </div>

      <ul className="news-sources">
        {shown.map((f) => (
          <li key={f.id}>
            <div><strong>{f.title}</strong><small>{f.topic}{f.country ? ` · ${f.country}` : ""}{f.custom ? " · added by a member" : ""}</small>{f.about && <span>{f.about}</span>}</div>
            <button type="button" className={followed.has(f.id) ? "on" : ""} aria-pressed={followed.has(f.id)} onClick={() => toggle(f.id)}>
              {followed.has(f.id) ? <><FiCheck />Following</> : <><FiPlus />Follow</>}
            </button>
          </li>
        ))}
        {!shown.length && <li className="news-quiet">No source matches. Add the site above and it will be found.</li>}
      </ul>

      <section className="news-mute">
        <h3>Hide stories about</h3>
        <form onSubmit={addMute}>
          <input value={muteWord} onChange={(e) => setMuteWord(e.target.value)} placeholder="A word or name" aria-label="Word to hide" />
          <button type="submit">Hide</button>
        </form>
        <div className="chips">
          {prefs.mute.map((w) => <button type="button" key={w} className="chip" onClick={() => setPrefs({ ...prefs, mute: prefs.mute.filter((x) => x !== w) })}>{w} <FiX /></button>)}
        </div>
      </section>
    </div>
  );
}

export default function HeraldNews() {
  const [prefs, setPrefsState] = useState(loadPrefs);
  const [directory, setDirectory] = useState(null);
  const [tab, setTab] = useState("for-you");
  const [query, setQuery] = useState("");
  const [search, setSearch] = useState("");
  const [page, setPage] = useState(1);
  const [result, setResult] = useState(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [reading, setReading] = useState(null);
  const [customizing, setCustomizing] = useState(false);
  const ask = useRef(0);

  const setPrefs = useCallback((next) => { setPrefsState(next); savePrefs(next); }, []);

  useEffect(() => {
    coreRequest("/api/v1/news/directory").then(setDirectory).catch(() => setDirectory({ feeds: [], topics: {}, countries: {}, defaults: [] }));
  }, []);

  const load = useCallback(async (quiet = false) => {
    const mine = ++ask.current;
    if (!quiet) setBusy(true);
    setError("");
    const params = new URLSearchParams();
    if (tab === "for-you") {
      if (prefs.feeds.length) params.set("feeds", prefs.feeds.join(","));
    } else if (tab === "soapbox") {
      params.set("feeds", "soapbox");
    } else if (tab === "top") {
      params.set("soapbox", "0");
    } else {
      params.set("topic", tab);
      params.set("soapbox", "0");
    }
    if (search) params.set("q", search);
    params.set("page", String(page));
    try {
      const next = await coreRequest(`/api/v1/news?${params}`);
      if (mine === ask.current) setResult(next);
    } catch (e) {
      if (mine === ask.current) setError(e.message);
    } finally {
      if (mine === ask.current) setBusy(false);
    }
  }, [tab, search, page, prefs.feeds]);

  useEffect(() => { load(); }, [load]);
  useEffect(() => {
    const timer = setInterval(() => { if (!document.hidden) load(true); }, REFRESH_MS);
    return () => clearInterval(timer);
  }, [load]);

  const stories = (result?.stories || []).filter((s) => !isMuted(s, prefs.mute));
  const topicTabs = useMemo(() => {
    const all = Object.entries(directory?.topics || {}).sort((a, b) => b[1] - a[1]).map(([t]) => t);
    const followed = prefs.topics.filter((t) => all.includes(t));
    return [...new Set([...followed, ...["News", "Technology", "Science", "Sports", "Business", "Games", "Movies and TV", "Food"].filter((t) => all.includes(t))])];
  }, [directory, prefs.topics]);

  function go(next) { setTab(next); setPage(1); }

  return (
    <div className="news">
      <div className="news-top">
        <form className="news-search news-search--wide" onSubmit={(e) => { e.preventDefault(); setSearch(query.trim()); setPage(1); }}>
          <FiSearch />
          <input value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Search the news" aria-label="Search the news" />
          {search && <button type="button" className="news-icon" aria-label="Clear search" onClick={() => { setQuery(""); setSearch(""); }}><FiX /></button>}
        </form>
        <button type="button" className="news-btn" onClick={() => load()} disabled={busy}><FiRefreshCw className={busy ? "spin" : ""} />Refresh</button>
        <button type="button" className="news-btn news-btn--accent" onClick={() => setCustomizing(true)}><FiSliders />Make it yours</button>
      </div>

      <nav className="news-tabs" aria-label="Sections">
        <button type="button" className={tab === "for-you" ? "on" : ""} onClick={() => go("for-you")}>For you</button>
        <button type="button" className={tab === "top" ? "on" : ""} onClick={() => go("top")}>Top stories</button>
        <button type="button" className={tab === "soapbox" ? "on" : ""} onClick={() => go("soapbox")}>The Soapbox</button>
        {topicTabs.map((t) => <button type="button" key={t} className={tab === t ? "on" : ""} onClick={() => go(t)}>{t}</button>)}
      </nav>

      {tab === "for-you" && !prefs.feeds.length && (
        <p className="news-hint">These are a few big outlets to start. <button type="button" className="linkish" onClick={() => setCustomizing(true)}>Pick your own sources</button> from {directory?.feeds?.length || "hundreds of"} built in, or add any site.</p>
      )}
      {error && <p className="news-error">{error}</p>}
      {result?.feedsFailed?.length > 0 && <p className="news-quiet">Not answering right now: {result.feedsFailed.slice(0, 6).join(", ")}{result.feedsFailed.length > 6 ? ` and ${result.feedsFailed.length - 6} more` : ""}.</p>}

      {!result && busy ? (
        <div className="news-grid">{Array.from({ length: 6 }, (_, i) => <div key={i} className="news-card news-card--ghost" />)}</div>
      ) : stories.length ? (
        <div className="news-grid">
          {stories.map((s, i) => <StoryCard key={s.lead.link} story={s} big={i === 0 && page === 1} onRead={setReading} />)}
        </div>
      ) : (
        <XuEmpty className="news-empty" title={tab === "soapbox" ? "Nothing on the Soapbox yet." : "No stories here yet."} text={tab === "soapbox" ? "Write something and Proclaim it. It shows up here for everyone." : search ? "Try fewer words." : "Try Refresh in a moment, or follow more sources."} />
      )}

      {result && result.pages > 1 && (
        <div className="news-pager">
          <button type="button" disabled={page <= 1} onClick={() => setPage(page - 1)}>Newer</button>
          <span>{page} of {result.pages}</span>
          <button type="button" disabled={page >= result.pages} onClick={() => setPage(page + 1)}>Older</button>
        </div>
      )}

      {reading && <Reader item={reading} size={prefs.size} setSize={(size) => setPrefs({ ...prefs, size })} onClose={() => setReading(null)} />}
      {customizing && directory && <Customize directory={directory} prefs={prefs} setPrefs={setPrefs} onClose={() => { setCustomizing(false); load(); }} />}
    </div>
  );
}
