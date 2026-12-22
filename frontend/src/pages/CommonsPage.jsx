// Commons: where you read, learn and share what you know.
//   Home     one search across what the Core can search, and a door to
//            each part: the forums, the free books, the Herald's writing
//   Forums   the boards members founded, and their posts; the talk
//            itself happens in Plaza, so Commons hands the board over
//   Archive  free books to read right here (Project Gutenberg, through
//            the Core), the Herald's published writing, and the shelves
//            that are not built yet, said plainly
//   Wiki     not built yet: an honest empty page, no made-up articles
// A Home button is always in reach, and every inner screen has Back.
// Every list is filled from the Core's own roads (src/api/commons.js).
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  FiArrowLeft, FiBookOpen, FiEdit3, FiFileText, FiHome, FiLock, FiMapPin, FiMessageSquare,
  FiMinus, FiPlus, FiRefreshCw, FiSearch,
} from "react-icons/fi";
import MacksieShell from "../components/MacksieShell";
import { useManorState } from "../hooks/useManorState";
import { isEmbedded } from "../embedded";
import {
  BOOK_TOPICS, SEARCH_BOARD_READS, SHADES, SHELVES_NOT_YET, WIKI_WORDS,
  ago, boardView, boardsView, booksView, commonsRoads, commonsWords, handBoardToPlaza, isHeading,
  loadPlace, loadShade, loadSize, matchForums, matchWorks, paragraphs, plainWords, postsWords,
  recentBooks, rememberBook, savePlace, saveShade, saveSize, snippet, worksView,
} from "../api/commons";
import "../styles/CommonsPage.css";

const TABS = [
  ["home", "Home", FiHome],
  ["forums", "Forums", FiMessageSquare],
  ["archive", "Archive", FiBookOpen],
  ["wiki", "Wiki", FiEdit3],
];

const store = () => { try { return window.localStorage; } catch { return null; } };

/** Open another part of Macksie. Inside the shell that is the shell's own
 *  address; in a browser, the page's own path where one exists. */
function openElsewhere(route, browserPath, say) {
  if (isEmbedded()) {
    try { window.top.location.hash = route; return; } catch { /* fall through */ }
  }
  if (browserPath) { window.location.href = browserPath; return; }
  say("That opens in the Macksie app.");
}

function goHome() {
  if (isEmbedded()) {
    try { window.top.location.hash = "#/"; return; } catch { /* fall through */ }
  }
  window.location.href = "/";
}

export default function CommonsPage() {
  const manor = useManorState();
  const [tab, setTab] = useState("home");
  const [notice, setNotice] = useState("");
  const [boards, setBoards] = useState(null);
  const [boardsProblem, setBoardsProblem] = useState("");
  const [works, setWorks] = useState(null);
  const [worksProblem, setWorksProblem] = useState("");
  const [inside, setInside] = useState(null); // { kind: "board"|"book"|"work"|"search", ... }
  const reads = useRef(new Map());

  const loadBoards = useCallback(async () => {
    try { setBoards(boardsView(await commonsRoads.boards())); setBoardsProblem(""); }
    catch (error) { setBoardsProblem(plainWords(error)); }
  }, []);
  const loadWorks = useCallback(async () => {
    try { setWorks(worksView(await commonsRoads.works())); setWorksProblem(""); }
    catch (error) { setWorksProblem(plainWords(error)); }
  }, []);

  useEffect(() => { document.title = "Commons · Macksie"; loadBoards(); loadWorks(); }, [loadBoards, loadWorks]);

  const say = (words) => setNotice(words);
  const toPlaza = (topicId) => { handBoardToPlaza(store(), topicId); openElsewhere("#/ward/plaza", "/plaza", say); };
  const open = (next) => { setInside(next); window.scrollTo?.(0, 0); };
  const back = () => setInside(null);
  const search = (words) => { const w = String(words || "").trim(); if (w) open({ kind: "search", words: w }); };

  let body;
  if (inside?.kind === "board") {
    body = <BoardRead topicId={inside.topicId} reads={reads.current} onBack={back} onPlaza={toPlaza} />;
  } else if (inside?.kind === "book") {
    body = <Reader book={inside.book} onBack={back} />;
  } else if (inside?.kind === "work") {
    body = <WorkRead work={inside.work} onBack={back} onHerald={() => openElsewhere("#/ward/herald", "/herald", say)} />;
  } else if (inside?.kind === "search") {
    body = <SearchResults words={inside.words} boards={boards} works={works} reads={reads.current} onBack={back} onSearch={search}
      onBoard={(topicId) => open({ kind: "board", topicId })} onBook={(book) => open({ kind: "book", book })} onWork={(work) => open({ kind: "work", work })} />;
  } else if (tab === "forums") {
    body = <Forums boards={boards} problem={boardsProblem} onRefresh={loadBoards} onBoard={(topicId) => open({ kind: "board", topicId })} />;
  } else if (tab === "archive") {
    body = <Archive works={works} worksProblem={worksProblem} onBook={(book) => open({ kind: "book", book })} onWork={(work) => open({ kind: "work", work })}
      onGo={(route) => openElsewhere(route, "", say)} />;
  } else if (tab === "wiki") {
    body = <Wiki onTab={setTab} />;
  } else {
    body = <Home boards={boards} boardsProblem={boardsProblem} works={works} onTab={setTab} onSearch={search}
      onBoard={(topicId) => open({ kind: "board", topicId })} onBook={(book) => open({ kind: "book", book })} onWork={(work) => open({ kind: "work", work })}
      onPlaces={() => openElsewhere("#/commons", "", say)} />;
  }

  const online = manor.data.health?.status === "ok";
  return <MacksieShell activeWard="commons" className="cm-page" identity={manor.data.identity} nodeName={manor.data.identity?.node_name || manor.data.device?.device_name} online={online} peerCount={Array.isArray(manor.data.mesh) ? manor.data.mesh.length : 0} onRefresh={() => { manor.refresh(); loadBoards(); loadWorks(); }} title="Commons">
    <header className="cm-heading">
      <div><h1>{commonsWords.title}</h1><p>{commonsWords.line}</p></div>
      <button type="button" className="cm-ghost" onClick={goHome}><FiHome aria-hidden="true" /> Home</button>
    </header>
    {!inside && <nav className="cm-tabs" role="tablist" aria-label="Commons">
      {TABS.map(([id, words, Icon]) => <button key={id} type="button" role="tab" aria-selected={tab === id} className={tab === id ? "on" : ""} onClick={() => setTab(id)}><Icon aria-hidden="true" /> {words}</button>)}
    </nav>}
    {notice && <div className="cm-notice" role="status"><span>{notice}</span><button type="button" className="cm-ghost" onClick={() => setNotice("")}>OK</button></div>}
    {body}
  </MacksieShell>;
}

/* ---------------- shared bits ---------------- */

function SearchBox({ initial = "", onSearch, big }) {
  const [words, setWords] = useState(initial);
  useEffect(() => setWords(initial), [initial]);
  return <form className={`cm-search${big ? " cm-search--big" : ""}`} role="search" onSubmit={(event) => { event.preventDefault(); onSearch(words); }}>
    <FiSearch aria-hidden="true" />
    <input className="cm-search__input" type="search" aria-label={commonsWords.searchHint} placeholder={commonsWords.searchHint} value={words} maxLength={120} onChange={(event) => setWords(event.target.value)} />
    <button type="submit" className="cm-solid" disabled={!words.trim()}>Search</button>
  </form>;
}

function Back({ onBack, words = "Back" }) {
  return <button type="button" className="cm-back" onClick={onBack}><FiArrowLeft aria-hidden="true" /> {words}</button>;
}

function Problem({ words, onRetry }) {
  return <div className="cm-empty" role="alert"><p>{words}</p>{onRetry && <button type="button" className="cm-ghost" onClick={onRetry}><FiRefreshCw aria-hidden="true" /> Try again</button>}</div>;
}

function Cover({ book }) {
  const [url, setUrl] = useState("");
  useEffect(() => {
    if (!book.cover) return undefined;
    let live = true; let made = "";
    commonsRoads.bookCover(book.id).then((blob) => { if (!live) return; made = URL.createObjectURL(blob); setUrl(made); }).catch(() => { /* the title card stays */ });
    return () => { live = false; if (made) URL.revokeObjectURL(made); };
  }, [book.id, book.cover]);
  return <span className="cm-cover" aria-hidden="true">{url ? <img src={url} alt="" /> : <span className="cm-cover__words"><b>{book.title.slice(0, 80)}</b><small>{book.by}</small></span>}</span>;
}

function BookCard({ book, onBook }) {
  return <button type="button" className="cm-book" onClick={() => onBook(book)} title={book.title}>
    <Cover book={book} />
    <span className="cm-book__title">{book.title}</span>
    <span className="cm-book__by">{book.by}</span>
  </button>;
}

function BoardRow({ board, onBoard, line }) {
  return <button type="button" className="cm-row" onClick={() => onBoard(board.topicId)}>
    <span className="cm-tile" aria-hidden="true"><FiMessageSquare /></span>
    <span className="cm-row__meta"><span className="cm-row__name">{board.name}{board.gift && <span className="cm-tag">{board.gift}</span>}</span>
      <span className="cm-row__line">{line || (board.host ? `Founded by ${board.host}${board.guest ? ` and ${board.guest}` : ""}` : "A founded board")}</span></span>
  </button>;
}

function WorkRow({ work, onWork, line }) {
  return <button type="button" className="cm-row" onClick={() => onWork(work)}>
    <span className="cm-tile" aria-hidden="true"><FiFileText /></span>
    <span className="cm-row__meta"><span className="cm-row__name">{work.title}<span className="cm-tag">{work.kind}</span></span>
      <span className="cm-row__line">{line || work.summary || `By ${work.author}`}</span></span>
  </button>;
}

function useBooks(words, topic, page) {
  const [state, setState] = useState({ result: null, problem: "" });
  const [tries, setTries] = useState(0);
  useEffect(() => {
    let live = true;
    setState({ result: null, problem: "" });
    commonsRoads.books({ words, topic, page }).then((answer) => live && setState({ result: booksView(answer), problem: "" }))
      .catch((error) => live && setState({ result: null, problem: plainWords(error) }));
    return () => { live = false; };
  }, [words, topic, page, tries]);
  return { ...state, retry: () => setTries((n) => n + 1) };
}

/* ---------------- Home ---------------- */

function Home({ boards, boardsProblem, works, onTab, onSearch, onBoard, onBook, onWork, onPlaces }) {
  const most = useBooks("", "", 1);
  const recent = useMemo(() => recentBooks(store()).map((b) => ({ id: b.id, title: b.title || "A book", by: (b.authors || []).join(", ") || "Unknown author", authors: b.authors || [], cover: true })), []);
  return <div className="cm-home">
    <section className="cm-hero">
      <h2>Free knowledge, for everyone here</h2>
      <p>Talk in the forums, read free books, and find what people have written. One search looks through all of it.</p>
      <SearchBox onSearch={onSearch} big />
      <p className="cm-hero__note">{commonsWords.searchSays}</p>
    </section>

    {recent.length > 0 && <>
      <h3 className="cm-sec">Keep reading</h3>
      <div className="cm-rail">{recent.slice(0, 8).map((b) => <BookCard key={b.id} book={b} onBook={onBook} />)}</div>
    </>}

    <h3 className="cm-sec">Forums<button type="button" className="cm-more" onClick={() => onTab("forums")}>All forums</button></h3>
    {boardsProblem && !boards ? <Problem words={boardsProblem} />
      : !boards ? <p className="cm-quiet">Looking for the forums...</p>
      : boards.boards.length ? <div className="cm-list">{boards.boards.slice(0, 4).map((b) => <BoardRow key={b.topicId} board={b} onBoard={onBoard} />)}</div>
      : <p className="cm-quiet">No forums have been founded yet. A board is founded when a new member answers their inviter's seed.</p>}

    <h3 className="cm-sec">Most read free books<button type="button" className="cm-more" onClick={() => onTab("archive")}>The Archive</button></h3>
    {most.problem ? <Problem words={most.problem} onRetry={most.retry} />
      : !most.result ? <p className="cm-quiet">Finding books...</p>
      : <div className="cm-rail">{most.result.books.slice(0, 10).map((b) => <BookCard key={b.id} book={b} onBook={onBook} />)}</div>}

    {works?.length > 0 && <>
      <h3 className="cm-sec">New writing from the Herald</h3>
      <div className="cm-list">{works.slice(0, 3).map((w) => <WorkRow key={w.id} work={w} onWork={onWork} />)}</div>
    </>}

    <div className="cm-card">
      <h3><FiMapPin aria-hidden="true" /> Places near you</h3>
      <p>Local places, their boards and the business directory have their own page.</p>
      <button type="button" className="cm-ghost" onClick={onPlaces}>Open places</button>
    </div>
  </div>;
}

/* ---------------- Forums ---------------- */

function Forums({ boards, problem, onRefresh, onBoard }) {
  return <div>
    <div className="cm-screen-head"><p className="cm-quiet">{commonsWords.forumsLine}</p>
      <button type="button" className="cm-ghost" onClick={onRefresh}><FiRefreshCw aria-hidden="true" /> Look again</button></div>
    {problem && !boards ? <Problem words={problem} onRetry={onRefresh} />
      : !boards ? <p className="cm-quiet">Looking for the forums...</p>
      : boards.boards.length ? <div className="cm-list">{boards.boards.map((b) => <BoardRow key={b.topicId} board={b} onBoard={onBoard} />)}</div>
      : <div className="cm-empty"><h3>No forums yet</h3><p>A board is founded when a new member answers their inviter's seed. When one is, it shows here.</p></div>}
    <p className="cm-foot">Starting a new forum, posting and flagging all happen in Plaza, under the Round Table's rules. Only a Round Table ruling removes a post.</p>
  </div>;
}

function BoardRead({ topicId, reads, onBack, onPlaza }) {
  const [view, setView] = useState(null);
  const [problem, setProblem] = useState("");
  const load = useCallback(async () => {
    try { const v = boardView(await commonsRoads.board(topicId)); reads.set(topicId, v); setView(v); setProblem(""); }
    catch (error) { setProblem(plainWords(error)); }
  }, [topicId, reads]);
  useEffect(() => { load(); }, [load]);
  return <div className="cm-board">
    <Back onBack={onBack} />
    {problem && !view ? <Problem words={problem} onRetry={load} /> : !view ? <p className="cm-quiet">Opening the board...</p> : <>
      <div className="cm-screen-head">
        <div><h2 className="cm-title">{view.name}</h2><p className="cm-quiet">{postsWords(view.count)}{view.host ? ` · hosted by ${view.host}` : ""}</p></div>
        <button type="button" className="cm-solid" onClick={() => onPlaza(view.topicId)}><FiMessageSquare aria-hidden="true" /> Talk about it in Plaza</button>
      </div>
      {view.rules && <div className="cm-rules"><b>The board's rules</b><p>{view.rules}</p></div>}
      {view.posts.length ? <ol className="cm-posts">{view.posts.map((p) => <li key={p.id} className={`cm-post${p.held ? " cm-post--held" : ""}`} style={{ "--depth": p.depth }}>
        <div className="cm-post__head"><span className="cm-av" aria-hidden="true">{(p.author || "?").replace(/^troll:/, "").slice(0, 1).toUpperCase()}</span>
          <b>{p.author}</b><span className="cm-quiet-inline">{ago(p.at)}</span>
          {p.depth > 0 && <span className="cm-tag">Reply</span>}
          {p.held && <span className="cm-tag cm-tag--held" title="Only you can see this until a seated Round Table member places it">Held for the Round Table</span>}</div>
        <p className="cm-post__body">{p.body}</p>
      </li>)}</ol> : <div className="cm-empty"><p>No posts on this board yet. Be the first, in Plaza.</p></div>}
      <p className="cm-foot">To reply or flag a post, open the board in Plaza. Commons only reads it.</p>
    </>}
  </div>;
}

/* ---------------- Archive ---------------- */

function Archive({ works, worksProblem, onBook, onWork, onGo }) {
  const [shelf, setShelf] = useState("books");
  const [topic, setTopic] = useState("");
  const [words, setWords] = useState("");
  const [page, setPage] = useState(1);
  const shelves = [["books", "Books"], ["writing", "Writing"], ...SHELVES_NOT_YET.map((s) => [s.id, s.name])];
  const notYet = SHELVES_NOT_YET.find((s) => s.id === shelf);
  return <div>
    <p className="cm-quiet">{commonsWords.archiveLine}</p>
    <div className="cm-chips" role="tablist" aria-label="Shelves">
      {shelves.map(([id, name]) => <button key={id} type="button" role="tab" aria-selected={shelf === id} className={`cm-chip${shelf === id ? " on" : ""}${SHELVES_NOT_YET.some((s) => s.id === id) ? " cm-chip--off" : ""}`} onClick={() => setShelf(id)}>{name}</button>)}
    </div>
    {shelf === "books" && <BookShelf topic={topic} setTopic={(t) => { setTopic(t); setWords(""); setPage(1); }} words={words} setWords={(w) => { setWords(w); setPage(1); }} page={page} setPage={setPage} onBook={onBook} />}
    {shelf === "writing" && (worksProblem && !works ? <Problem words={worksProblem} />
      : !works ? <p className="cm-quiet">Looking for writing...</p>
      : works.length ? <div className="cm-list">{works.map((w) => <WorkRow key={w.id} work={w} onWork={onWork} line={`${w.author}${w.at ? ` · ${ago(w.at)}` : ""}${w.summary ? ` · ${w.summary}` : ""}`} />)}</div>
      : <div className="cm-empty"><p>Nothing has been published on this Herald yet. Articles, newsletters and books show here once they are published.</p></div>)}
    {notYet && <div className="cm-empty cm-empty--off"><FiLock aria-hidden="true" /><h3>{notYet.name}</h3><p>{notYet.words}</p>{notYet.go && <button type="button" className="cm-ghost" onClick={() => onGo(notYet.go.route)}>{notYet.go.label}</button>}</div>}
  </div>;
}

function BookShelf({ topic, setTopic, words, setWords, page, setPage, onBook }) {
  const { result, problem, retry } = useBooks(words, words ? "" : topic, page);
  const [draft, setDraft] = useState(words);
  return <div>
    <form className="cm-search" role="search" onSubmit={(event) => { event.preventDefault(); setWords(draft.trim()); }}>
      <FiSearch aria-hidden="true" />
      <input className="cm-search__input" type="search" aria-label="Search books" placeholder="Search books by title or author" value={draft} maxLength={120} onChange={(event) => setDraft(event.target.value)} />
      <button type="submit" className="cm-solid">Search</button>
    </form>
    {!words && <div className="cm-chips cm-chips--small">{BOOK_TOPICS.map(([t, label]) => <button key={t || "top"} type="button" className={`cm-chip${topic === t ? " on" : ""}`} onClick={() => setTopic(t)}>{label}</button>)}</div>}
    {words && <p className="cm-quiet">Books matching "{words}". <button type="button" className="cm-link" onClick={() => { setDraft(""); setWords(""); }}>Clear</button></p>}
    {problem ? <Problem words={problem} onRetry={retry} />
      : !result ? <p className="cm-quiet">Finding books...</p>
      : result.books.length ? <>
        <div className="cm-grid">{result.books.map((b) => <BookCard key={b.id} book={b} onBook={onBook} />)}</div>
        <div className="cm-pager"><span className="cm-quiet-inline">{result.count.toLocaleString()} books</span>
          {page > 1 && <button type="button" className="cm-ghost" onClick={() => setPage(page - 1)}>Earlier</button>}
          {result.hasNext && <button type="button" className="cm-ghost" onClick={() => setPage(page + 1)}>More books</button>}</div>
      </> : <div className="cm-empty"><p>No books matched. Try fewer words, or an author's last name.</p></div>}
    <p className="cm-foot">Books from Project Gutenberg, every one in the public domain. The Core fetches them for you, so nothing about your reading leaves this computer.</p>
  </div>;
}

const CHUNK = 300;

function Reader({ book, onBack }) {
  const [paras, setParas] = useState(null);
  const [problem, setProblem] = useState("");
  const [shown, setShown] = useState(0);
  const [shade, setShade] = useState(() => loadShade(store()));
  const [size, setSize] = useState(() => loadSize(store()));
  const [at, setAt] = useState(0);
  const textRef = useRef(null);
  const jumpTo = useRef(0);

  useEffect(() => {
    let live = true;
    rememberBook(store(), book);
    commonsRoads.bookText(book.id).then((text) => {
      if (!live) return;
      const all = paragraphs(text);
      const place = Math.min(loadPlace(store(), book.id), Math.max(0, all.length - 1));
      jumpTo.current = place;
      setParas(all); setShown(Math.min(all.length, place + CHUNK));
    }).catch((error) => live && setProblem(plainWords(error)));
    return () => { live = false; };
  }, [book]);

  useEffect(() => {
    if (!paras || !textRef.current) return;
    if (jumpTo.current) { textRef.current.querySelector(`[data-p="${jumpTo.current}"]`)?.scrollIntoView({ block: "start" }); jumpTo.current = 0; }
  }, [paras]);

  useEffect(() => {
    if (!paras) return undefined;
    let ticking = false;
    const onScroll = () => {
      if (ticking) return; ticking = true;
      requestAnimationFrame(() => {
        ticking = false;
        const el = textRef.current; if (!el) return;
        const first = Array.from(el.querySelectorAll("[data-p]")).find((p) => p.getBoundingClientRect().bottom > 90);
        if (first) { const i = Number(first.getAttribute("data-p")); savePlace(store(), book.id, i); setAt(i); }
        const rect = el.getBoundingClientRect();
        if (rect.bottom < window.innerHeight + 1200) setShown((n) => Math.min(paras.length, n < paras.length ? n + CHUNK : n));
      });
    };
    window.addEventListener("scroll", onScroll, true);
    return () => window.removeEventListener("scroll", onScroll, true);
  }, [paras, book.id]);

  const pickShade = (s) => { setShade(s); saveShade(store(), s); };
  const resize = (step) => setSize((cur) => saveSize(store(), cur + step));
  const pct = paras?.length ? Math.max(1, Math.round((at / paras.length) * 100)) : 0;

  return <section className={`cm-reader cm-reader--${shade}`}>
    <header className="cm-reader__bar">
      <Back onBack={onBack} words="Back to Commons" />
      <div className="cm-reader__title"><b>{book.title}</b><small>{book.by}</small></div>
      <div className="cm-reader__tools">
        {paras && <span className="cm-quiet-inline" aria-label="How far you have read">{pct}%</span>}
        <div className="cm-seg" role="group" aria-label="Page">{SHADES.map(([k, label]) => <button key={k} type="button" aria-pressed={shade === k} className={shade === k ? "on" : ""} onClick={() => pickShade(k)}>{label}</button>)}</div>
        <button type="button" className="cm-icon" aria-label="Smaller text" onClick={() => resize(-1)}><FiMinus /></button>
        <button type="button" className="cm-icon" aria-label="Bigger text" onClick={() => resize(1)}><FiPlus /></button>
      </div>
    </header>
    {problem ? <Problem words={problem} /> : !paras ? <p className="cm-quiet">Opening the book...</p>
      : <article className="cm-text" ref={textRef} tabIndex={0} style={{ fontSize: `${size}px` }}>
        {paras.slice(0, shown).map((p, i) => isHeading(p) ? <h2 key={i} data-p={i}>{p}</h2> : <p key={i} data-p={i}>{p}</p>)}
        {shown < paras.length ? <button type="button" className="cm-ghost cm-more-text" onClick={() => setShown((n) => Math.min(paras.length, n + CHUNK))}>Keep reading</button> : <p className="cm-end">The end.</p>}
      </article>}
    <p className="cm-foot">Your page, text size and place in the book are kept on this computer only, and the Library opens this book at the same place.</p>
  </section>;
}

function WorkRead({ work, onBack, onHerald }) {
  return <article className="cm-work">
    <Back onBack={onBack} />
    <span className="cm-tag">{work.kind}</span>
    <h2 className="cm-title">{work.title}</h2>
    <p className="cm-quiet">By {work.author}{work.at ? ` · ${ago(work.at)}` : ""}</p>
    {work.summary && <p className="cm-lede">{work.summary}</p>}
    <div className="cm-work__body">{work.body.split(/\n\s*\n/).map((p, i) => <p key={i}>{p}</p>)}</div>
    <div className="cm-card"><p>Comments and the rest of this Herald are in the Herald.</p><button type="button" className="cm-ghost" onClick={onHerald}>Open the Herald</button></div>
  </article>;
}

/* ---------------- Wiki ---------------- */

function Wiki({ onTab }) {
  return <div className="cm-empty cm-empty--off cm-wiki">
    <FiEdit3 aria-hidden="true" />
    <h2>{WIKI_WORDS.title}</h2>
    <p>{WIKI_WORDS.line}</p>
    <p>{WIKI_WORDS.meanwhile}</p>
    <div className="cm-row-btns">
      <button type="button" className="cm-ghost" onClick={() => onTab("forums")}>Go to the forums</button>
      <button type="button" className="cm-ghost" onClick={() => onTab("archive")}>Go to the Archive</button>
    </div>
  </div>;
}

/* ---------------- one search ---------------- */

function SearchResults({ words, boards, works, reads, onBack, onSearch, onBoard, onBook, onWork }) {
  const books = useBooks(words, "", 1);
  const [forumHits, setForumHits] = useState(null);
  useEffect(() => {
    let live = true;
    setForumHits(null);
    (async () => {
      const list = boards?.boards || [];
      // Read the boards this search has not read yet (a few at most), so
      // posts are searched as well as names.
      const unread = list.filter((b) => !reads.has(b.topicId)).slice(0, SEARCH_BOARD_READS);
      await Promise.all(unread.map((b) => commonsRoads.board(b.topicId).then((a) => reads.set(b.topicId, boardView(a))).catch(() => { /* that board is left out */ })));
      if (live) setForumHits(matchForums(list, reads, words));
    })();
    return () => { live = false; };
  }, [words, boards, reads]);
  const workHits = useMemo(() => matchWorks(works || [], words), [works, words]);

  return <div className="cm-results">
    <Back onBack={onBack} />
    <SearchBox initial={words} onSearch={onSearch} />
    <p className="cm-foot">{commonsWords.searchSays}</p>

    <h3 className="cm-sec">Books</h3>
    {books.problem ? <Problem words={books.problem} onRetry={books.retry} />
      : !books.result ? <p className="cm-quiet">Searching the books...</p>
      : books.result.books.length ? <div className="cm-rail">{books.result.books.slice(0, 12).map((b) => <BookCard key={b.id} book={b} onBook={onBook} />)}</div>
      : <p className="cm-quiet">No books matched.</p>}

    <h3 className="cm-sec">Forums</h3>
    {!boards ? <p className="cm-quiet">The forums could not be searched just now.</p>
      : !forumHits ? <p className="cm-quiet">Searching the forums...</p>
      : forumHits.length ? <div className="cm-list">{forumHits.map((h, i) => <BoardRow key={`${h.board.topicId}-${h.post?.id || "name"}-${i}`} board={h.board} onBoard={onBoard}
        line={h.post ? `${h.post.author}: ${snippet(h.post.body, words)}` : "This board's name matches"} />)}</div>
      : <p className="cm-quiet">Nothing in the forums matched.</p>}

    <h3 className="cm-sec">Writing</h3>
    {!works ? <p className="cm-quiet">The Herald's writing could not be searched just now.</p>
      : workHits.length ? <div className="cm-list">{workHits.map((w) => <WorkRow key={w.id} work={w} onWork={onWork} line={snippet(w.summary || w.body, words)} />)}</div>
      : <p className="cm-quiet">No published writing matched.</p>}
  </div>;
}
