// Harp: where you listen to music and podcasts.
//   Listen    what you were playing, what is up next, new episodes from the
//             shows you follow, your playlists, and the newest songs in
//             your music folder.
//   Podcasts  search every open show (Podcast Index, asked by this Core),
//             follow shows, play with resume, save episodes onto this
//             computer, queue them up.
//   Radio     live shows started from Harp.
//   Mine      songs on this computer, playlists, your tracks, saved
//             episodes, and the shows you make.
// One player stays at the bottom wherever you go, and a Home button is
// always in reach. Every list is filled from the Core's own roads
// (src/api/harp.js); an empty answer is shown as empty, never made up.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  FiArrowLeft, FiCheck, FiChevronRight, FiClock, FiCopy, FiDisc, FiDownload, FiFolder, FiHeadphones,
  FiHome, FiList, FiMic, FiMoon, FiMusic, FiPause, FiPlay, FiPlus, FiRadio, FiRepeat,
  FiRotateCcw, FiRotateCw, FiSearch, FiShare2, FiShuffle, FiSkipBack, FiSkipForward, FiTrash2, FiX,
} from "react-icons/fi";
import { coreRequest } from "../api/coreClient";
import { fetchBank, tipLineView } from "../api/bank";
import {
  REPEAT_WORDS, SKIP_BACK, SKIP_FORWARD, SLEEP_CHOICES, SPEEDS,
  audioFiles, clock, createShowBody, dateWords, downloadView, downloadsMoving, episodeView,
  feedAddress, harpLives, harpRoads, harpWords, imageFiles, jumpBackIn, minutes, musicView,
  newEpisodes, nextIndex, nextRepeat, playbackMap, playbackRecord, resumeView, savedCopy,
  showView, shuffled, songItem, trackItem,
} from "../api/harp";
import { isEmbedded } from "../embedded";
import MacksieShell from "../components/MacksieShell";
import { useManorState } from "../hooks/useManorState";
import ThreadComments from "../components/ThreadComments";
import { shareToPlaza } from "../share";
import XuEmpty from "../components/XuEmpty";
import LivePicker from "../components/LivePicker";
import "../styles/HarpPage.css";

const TABS = [
  ["listen", "Listen", FiHeadphones],
  ["podcasts", "Podcasts", FiMic],
  ["radio", "Radio", FiRadio],
  ["mine", "Mine", FiMusic],
];

function firstTab() {
  const hash = typeof window !== "undefined" ? window.location.hash : "";
  if (/podcasts/.test(hash)) return "podcasts";
  if (/radio|live/.test(hash)) return "radio";
  if (/mine|make/.test(hash)) return "mine";
  return "listen";
}

/** The way out: the desktop's Home when Harp stands in its frame. */
function goHome() {
  if (isEmbedded()) {
    try { window.top.location.hash = "#/"; return; } catch { /* fall through */ }
  }
  window.location.href = "/";
}

function openInShell(event, hash) {
  if (!isEmbedded()) return;
  event.preventDefault();
  try { window.top.location.hash = hash; } catch { /* stay */ }
}

const plural = (n, one, many) => `${n} ${n === 1 ? one : many}`;

/* ---------------- small pieces ---------------- */

function Art({ src, kind = "music", size = "" }) {
  const [broken, setBroken] = useState(false);
  const Icon = kind === "podcast" ? FiMic : kind === "folder" ? FiFolder : kind === "list" ? FiList : FiMusic;
  return <span className={`hp-art ${size}`.trim()} aria-hidden="true">
    {src && !broken ? <img src={src} alt="" loading="lazy" onError={() => setBroken(true)} /> : <Icon />}
  </span>;
}

function Back({ onClick, words = "Back" }) {
  return <button type="button" className="hp-back" onClick={onClick}><FiArrowLeft aria-hidden="true" /> {words}</button>;
}

function Section({ title, action, children }) {
  return <section className="hp-section">
    <header className="hp-section__head"><h2>{title}</h2>{action}</header>
    {children}
  </section>;
}

function Bar({ percent }) {
  if (!percent) return null;
  return <span className="hp-progress" aria-hidden="true"><i style={{ width: `${percent}%` }} /></span>;
}

/** "+ Playlist" beside a song: pick a playlist, or make one with it. */
function AddToList({ item, shelf }) {
  const [name, setName] = useState("");
  const open = shelf.adding === item.key;
  return <span className="hp-add">
    <button type="button" className="hp-chip" aria-expanded={open} onClick={() => shelf.setAdding(open ? null : item.key)} aria-label={`Add ${item.title} to a playlist`}><FiPlus aria-hidden="true" /> Playlist</button>
    {open ? <span className="hp-add__menu">
      {(shelf.lists || []).map((l) => <button type="button" className="hp-menu-item" key={l.id} onClick={() => shelf.addToList(l, item)}>{l.name}</button>)}
      <form onSubmit={(e) => { e.preventDefault(); shelf.newListWith(name, item); }}>
        <input value={name} onChange={(e) => setName(e.target.value)} maxLength={120} placeholder="New playlist name" aria-label="New playlist name" />
        <button type="submit" className="hp-solid">Make</button>
      </form>
    </span> : null}
  </span>;
}

/* ---------------- screens that keep their own state ---------------- */

function ListsScreen({ lists, shelf, shuffle, setShuffle, playRun, saveList, removeList, onBack }) {
  const [name, setName] = useState("");
  const [openId, setOpenId] = useState(null);
  const [rename, setRename] = useState("");
  const [confirm, setConfirm] = useState(false);
  const list = openId ? (lists || []).find((l) => l.id === openId) || null : null;
  if (list) {
    return <>
      <Back onClick={() => { setOpenId(null); setConfirm(false); }} words="Playlists" />
      <header className="hp-screen-head"><h2>{list.name}</h2><small className="hp-count">{plural(list.items.length, "song", "songs")}</small></header>
      <div className="hp-runbar">
        <button type="button" className="hp-solid" disabled={!list.items.length} onClick={() => playRun(list.items)}><FiPlay aria-hidden="true" /> Play</button>
        <button type="button" className="hp-ghost" aria-pressed={shuffle} onClick={() => setShuffle(!shuffle)}><FiShuffle aria-hidden="true" /> {shuffle ? "Shuffle on" : "Shuffle off"}</button>
        <form className="hp-inline" onSubmit={async (e) => { e.preventDefault(); if (rename.trim() && await saveList({ ...list, name: rename.trim() })) setRename(""); }}>
          <input value={rename} onChange={(e) => setRename(e.target.value)} maxLength={120} placeholder="New name" aria-label="Rename the playlist" />
          <button type="submit" className="hp-ghost" disabled={!rename.trim()}>Rename</button>
        </form>
        {confirm
          ? <><button type="button" className="hp-danger" onClick={async () => { if (await removeList(list)) { setOpenId(null); setConfirm(false); } }}>Yes, remove it</button><button type="button" className="hp-ghost" onClick={() => setConfirm(false)}>Keep it</button></>
          : <button type="button" className="hp-ghost" onClick={() => setConfirm(true)}><FiTrash2 aria-hidden="true" /> Remove playlist</button>}
      </div>
      {confirm ? <p className="hp-quiet">Removing the playlist leaves the songs where they are.</p> : null}
      {list.items.length === 0 ? <XuEmpty className="hp-empty" text="This playlist is empty. Add songs with the Playlist button beside any song." />
        : <ol className="hp-rows">{list.items.map((it, i) => <li key={`${it.key}-${i}`} className="hp-row">
          <button type="button" className="hp-play" onClick={() => playRun(list.items, i)} aria-label={`Play ${it.title}`}><FiPlay aria-hidden="true" /></button>
          <span className="hp-row__words"><strong>{it.title}</strong><small>{it.source === "music" ? "Your music" : it.source === "vault" ? "From your files" : "Episode"}</small></span>
          <button type="button" className="hp-icon" onClick={() => saveList({ ...list, items: list.items.filter((_, n) => n !== i) })} aria-label={`Take ${it.title} off the playlist`} title="Take off"><FiX aria-hidden="true" /></button>
        </li>)}</ol>}
    </>;
  }
  return <>
    <Back onClick={onBack} words="Mine" />
    <header className="hp-screen-head"><h2>Playlists</h2></header>
    <form className="hp-inline" onSubmit={async (e) => { e.preventDefault(); const made = await shelf.newListWith(name, null); if (made) { setName(""); setOpenId(made.id); } }}>
      <input value={name} onChange={(e) => setName(e.target.value)} maxLength={120} placeholder="New playlist name" aria-label="New playlist name" />
      <button type="submit" className="hp-solid" disabled={!name.trim()}><FiPlus aria-hidden="true" /> Make</button>
    </form>
    {lists === null ? <p className="hp-quiet">Getting your playlists&hellip;</p>
      : lists.length === 0 ? <XuEmpty className="hp-empty" text="No playlists yet. Make one here, or press Playlist beside a song." />
      : <ul className="hp-rows">{lists.map((l) => <li key={l.id} className="hp-row">
        <button type="button" className="hp-play" disabled={!l.items.length} onClick={() => playRun(l.items)} aria-label={`Play ${l.name}`}><FiPlay aria-hidden="true" /></button>
        <button type="button" className="hp-row__words hp-linkish" onClick={() => setOpenId(l.id)}><strong>{l.name}</strong><small>{plural(l.items.length, "song", "songs")}</small></button>
        <FiChevronRight aria-hidden="true" className="hp-chev" />
      </li>)}</ul>}
    <p className="hp-foot">Playlists are kept on this computer, for you alone.</p>
  </>;
}

function TracksScreen({ files, valueBlocks, tracks, onTrackMade, shelf, playingKey, loadingKey, playRun, enqueueTrack, say, onBack }) {
  const library = audioFiles(files);
  const [chosen, setChosen] = useState("");
  const [title, setTitle] = useState("");
  const [length, setLength] = useState("3");
  const [block, setBlock] = useState("");
  const [busy, setBusy] = useState(false);
  const blocks = valueBlocks.filter((b) => b.content_id === `vault/${chosen}`);
  const items = tracks.map(trackItem);
  const playable = items.filter(Boolean);
  async function add(event) {
    event.preventDefault();
    const file = library.find((f) => f.file_id === chosen);
    if (!file) return;
    setBusy(true);
    try {
      const made = await harpRoads.createTrack({ title: title.trim() || file.file_name, audio_ref: `vault/${file.file_id}`, kind: "music", duration_seconds: Math.max(1, Math.round(Number(length) * 60)), value_block_id: block || null });
      onTrackMade(made); setTitle(""); setChosen(""); setBlock("");
    } catch (error) { say(error); }
    finally { setBusy(false); }
  }
  return <>
    <Back onClick={onBack} words="Mine" />
    <header className="hp-screen-head"><h2>Your tracks</h2></header>
    <p className="hp-quiet">Songs from your files, signed as yours on this computer. Harp adds track details and a queue on top.</p>
    {tracks.length ? <ul className="hp-rows">{tracks.map((track, i) => {
      const item = items[i];
      return <li key={track.track_id} className={`hp-row${playingKey === track.track_id ? " is-playing" : ""}`}>
        <button type="button" className="hp-play" disabled={!item || loadingKey === track.track_id} onClick={() => playRun(playable, Math.max(0, playable.indexOf(item)))} aria-label={`Play ${track.title}`}><FiPlay aria-hidden="true" /></button>
        <span className="hp-row__words"><strong>{track.title}</strong><small>{item ? minutes(track.duration_seconds) : "Plays from somewhere outside Harp"}</small></span>
        <span className="hp-row__end">
          {item ? <AddToList item={item} shelf={shelf} /> : null}
          <button type="button" className="hp-icon" onClick={() => enqueueTrack(track)} aria-label={`Add ${track.title} to up next`} title="Up next"><FiList aria-hidden="true" /></button>
        </span>
      </li>;
    })}</ul> : <XuEmpty className="hp-empty" text="No tracks yet. Add one from your files below." />}
    <Section title="Add a track from your files">
      {library.length ? <form className="hp-form" onSubmit={add}>
        <label>Audio file<select value={chosen} onChange={(e) => { setChosen(e.target.value); setBlock(""); }}><option value="">Choose an audio file</option>{library.map((f) => <option key={f.file_id} value={f.file_id}>{f.file_name}</option>)}</select></label>
        <label>Title<input value={title} onChange={(e) => setTitle(e.target.value)} maxLength={256} placeholder="The file's name if left empty" /></label>
        <label>Length in minutes<input type="number" min="0.1" max="1440" step="0.1" value={length} onChange={(e) => setLength(e.target.value)} /></label>
        {blocks.length ? <label>Who gets paid<select value={block} onChange={(e) => setBlock(e.target.value)}><option value="">Nobody named</option>{blocks.map((b) => <option key={b.block_id} value={b.block_id}>{b.visibility} {b.block_id.slice(0, 8)}</option>)}</select></label> : null}
        <button type="submit" className="hp-solid" disabled={!chosen || busy}>Add track</button>
      </form> : <p className="hp-quiet">No audio in your files yet. Add an audio file in Files, then come back.</p>}
    </Section>
  </>;
}

const EMPTY_SHOW = { title: "", description: "", author: "", language: "en", categories: "", artwork_file_id: "" };
const EMPTY_EPISODE = { show_id: "", title: "", description: "", audio_file_id: "", minutes: "" };

function MakeScreen({ files, myShows, onShowMade, bank, setNotice, say, onBack }) {
  const library = audioFiles(files);
  const images = imageFiles(files);
  const [form, setForm] = useState(EMPTY_SHOW);
  const [ep, setEp] = useState(EMPTY_EPISODE);
  const [busy, setBusy] = useState(false);
  const [episodes, setEpisodes] = useState({});
  const [submitting, setSubmitting] = useState("");
  const origin = typeof window !== "undefined" ? window.location.origin : "";
  useEffect(() => {
    for (const show of myShows || []) {
      if (episodes[show.show_id]) continue;
      harpRoads.myEpisodes(show.show_id)
        .then((list) => setEpisodes((cur) => ({ ...cur, [show.show_id]: Array.isArray(list) ? list : [] })))
        .catch(() => setEpisodes((cur) => ({ ...cur, [show.show_id]: [] })));
    }
  }, [myShows]); // eslint-disable-line react-hooks/exhaustive-deps
  async function makeShow(event) {
    event.preventDefault();
    setBusy(true);
    try {
      const made = await harpRoads.createShow(createShowBody(form));
      onShowMade(made);
      setEp((cur) => ({ ...cur, show_id: made.show_id }));
      setForm(EMPTY_SHOW);
      setNotice("Your show is made. Add its first episode below.");
    } catch (error) { say(error); }
    finally { setBusy(false); }
  }
  async function addEpisode(event) {
    event.preventDefault();
    if (!ep.show_id || !ep.audio_file_id) return;
    setBusy(true);
    try {
      const made = await harpRoads.addEpisode(ep.show_id, { title: ep.title.trim(), description: ep.description.trim(), audio_file_id: ep.audio_file_id, duration_seconds: Math.round((Number(ep.minutes) || 0) * 60) });
      setEpisodes((cur) => ({ ...cur, [ep.show_id]: [...(cur[ep.show_id] || []), made] }));
      setEp((cur) => ({ ...EMPTY_EPISODE, show_id: cur.show_id }));
      setNotice("Episode added. Anyone following your show's feed gets it.");
    } catch (error) { say(error); }
    finally { setBusy(false); }
  }
  async function copy(text) {
    try { await navigator.clipboard.writeText(text); setNotice("Feed address copied."); } catch { setNotice(text); }
  }
  async function submit(show) {
    try { await harpRoads.submitShow(show.show_id); setNotice(`${show.title} is sent to Podcast Index. Podcast apps can find it once Podcast Index reads the feed.`); }
    catch (error) { say(error); }
    finally { setSubmitting(""); }
  }
  return <>
    <Back onClick={onBack} words="Mine" />
    <header className="hp-screen-head"><h2>Shows you make</h2></header>
    <p className="hp-quiet">Make a podcast or an album here. Harp gives it a public feed that any podcast app can follow, and you can share it to the Plaza.</p>
    {myShows === null ? <p className="hp-quiet">Getting your shows&hellip;</p> : myShows.length ? <ul className="hp-rows">{myShows.map((show) => {
      const list = episodes[show.show_id];
      return <li key={show.show_id} className="hp-row hp-row--tall hp-row--card">
        <Art kind="podcast" size="hp-art--sm" />
        <span className="hp-row__words">
          <strong>{show.title}</strong><small>{[show.author, list ? plural(list.length, "episode", "episodes") : ""].filter(Boolean).join(" · ")}</small>
          {list && list.length ? <ol className="hp-mini-list">{list.map((e) => <li key={e.episode_id}>{e.title}{e.duration_seconds ? ` · ${minutes(e.duration_seconds)}` : ""}</li>)}</ol> : null}
          <span className="hp-actions">
            <button type="button" className="hp-ghost" onClick={() => copy(feedAddress(show, origin))}><FiCopy aria-hidden="true" /> Copy feed address</button>
            <button type="button" className="hp-ghost" onClick={() => shareToPlaza({ kind: "track", url: feedAddress(show, origin), title: show.title, note: show.author || "" })}><FiShare2 aria-hidden="true" /> Share to Plaza</button>
            {submitting === show.show_id
              ? <><button type="button" className="hp-solid" onClick={() => submit(show)}>Yes, list it</button><button type="button" className="hp-ghost" onClick={() => setSubmitting("")}>Not now</button></>
              : <button type="button" className="hp-ghost" onClick={() => setSubmitting(show.show_id)}>List it on Podcast Index</button>}
          </span>
          {submitting === show.show_id ? <small className="hp-warn">This tells Podcast Index about your show's public feed, so anyone can find it in podcast apps.</small> : null}
          <ThreadComments surface="harp" first={show.show_id} />
        </span>
      </li>;
    })}</ul> : null}
    <Section title="Make a new show">
      <form className="hp-form" onSubmit={makeShow}>
        <label>Show name<input value={form.title} onChange={(e) => setForm({ ...form, title: e.target.value })} maxLength={256} required /></label>
        <label>Your name as the maker<input value={form.author} onChange={(e) => setForm({ ...form, author: e.target.value })} maxLength={256} required /></label>
        <label className="hp-wide">What is it about?<textarea value={form.description} onChange={(e) => setForm({ ...form, description: e.target.value })} maxLength={4000} rows={3} required /></label>
        <label>Kinds, with commas<input value={form.categories} onChange={(e) => setForm({ ...form, categories: e.target.value })} placeholder="Music, Stories" /></label>
        <label>Language<input value={form.language} onChange={(e) => setForm({ ...form, language: e.target.value })} maxLength={35} /></label>
        {images.length ? <label>Cover picture<select value={form.artwork_file_id} onChange={(e) => setForm({ ...form, artwork_file_id: e.target.value })}><option value="">None</option>{images.map((f) => <option key={f.file_id} value={f.file_id}>{f.file_name}</option>)}</select></label> : null}
        <button type="submit" className="hp-solid" disabled={busy}>Make the show</button>
      </form>
    </Section>
    {myShows && myShows.length ? <Section title="Add an episode or a song">
      {library.length ? <form className="hp-form" onSubmit={addEpisode}>
        <label>Which show<select value={ep.show_id} onChange={(e) => setEp({ ...ep, show_id: e.target.value })}><option value="">Choose a show</option>{myShows.map((s) => <option key={s.show_id} value={s.show_id}>{s.title}</option>)}</select></label>
        <label>Audio from your files<select value={ep.audio_file_id} onChange={(e) => setEp({ ...ep, audio_file_id: e.target.value })}><option value="">Choose the audio</option>{library.map((f) => <option key={f.file_id} value={f.file_id}>{f.file_name}</option>)}</select></label>
        <label>Title<input value={ep.title} onChange={(e) => setEp({ ...ep, title: e.target.value })} maxLength={256} required /></label>
        <label>Length in minutes<input type="number" min="0" max="1440" step="0.1" value={ep.minutes} onChange={(e) => setEp({ ...ep, minutes: e.target.value })} /></label>
        <label className="hp-wide">Notes<textarea value={ep.description} onChange={(e) => setEp({ ...ep, description: e.target.value })} maxLength={4000} rows={2} /></label>
        <button type="submit" className="hp-solid" disabled={!ep.show_id || !ep.audio_file_id || busy}>Add it</button>
      </form> : <p className="hp-quiet">No audio in your files yet. Add an audio file in Files, then come back.</p>}
    </Section> : null}
    {bank ? <p className="hp-foot">{bank.state === "set" ? tipLineView(bank.address).text : <a href="#/ward/treasury" onClick={(e) => openInShell(e, "#/ward/treasury")}>{tipLineView(null).text}</a>}</p> : null}
  </>;
}

/* ---------------- the room ---------------- */

export default function HarpPage() {
  const manor = useManorState();
  const [tab, setTabState] = useState(firstTab);
  const [view, setView] = useState(null); // a screen opened inside the tab
  const [notice, setNotice] = useState("");

  // What the Core holds for this member.
  const [shows, setShows] = useState([]);
  const [records, setRecords] = useState([]);
  const [downloads, setDownloads] = useState([]);
  const [tracks, setTracks] = useState([]);
  const [musicQueue, setMusicQueue] = useState([]);
  const [epQueue, setEpQueue] = useState([]);
  const [lists, setLists] = useState(null);
  const [files, setFiles] = useState([]);
  const [valueBlocks, setValueBlocks] = useState([]);
  const [myShows, setMyShows] = useState(null);
  const [lives, setLives] = useState([]);
  const [bank, setBank] = useState(null);
  const [rootSongs, setRootSongs] = useState(null);
  const [musicNote, setMusicNote] = useState("");

  // Podcasts: search, a show's episodes, the new episodes of followed shows.
  const [term, setTerm] = useState("");
  const [found, setFound] = useState(null);
  const [searching, setSearching] = useState(false);
  const [showEps, setShowEps] = useState(null);
  const [showNote, setShowNote] = useState("");
  const [fresh, setFresh] = useState(null);
  const [freshNote, setFreshNote] = useState("");
  const episodeCache = useRef(new Map());
  const [, setCacheTick] = useState(0);

  // The folder being browsed in Mine.
  const [folder, setFolder] = useState({ path: "", folders: [], songs: null, note: "" });
  const [adding, setAdding] = useState(null);

  // The player.
  const audioRef = useRef(null);
  const blobUrl = useRef("");
  const keyRef = useRef("");
  const resumeAt = useRef(0);
  const shownSecond = useRef(-1);
  const stepRef = useRef(() => {});
  const [now, setNow] = useState(null);
  const [loadingKey, setLoadingKey] = useState("");
  const [paused, setPaused] = useState(true);
  const [time, setTime] = useState({ at: 0, length: 0 });
  const [speed, setSpeed] = useState(1);
  const speedRef = useRef(1);
  const [run, setRun] = useState({ items: [], at: -1 });
  const [shuffle, setShuffle] = useState(false);
  const [repeat, setRepeat] = useState("off");
  const [sleep, setSleep] = useState({ minutes: 0, until: 0 });

  const setTab = (id) => { setTabState(id); setView(null); setNotice(""); };
  const say = useCallback((error) => setNotice(harpWords(error)), []);
  const cacheEpisodes = useCallback((eps) => { for (const ep of eps) episodeCache.current.set(ep.key, ep); setCacheTick((n) => n + 1); }, []);

  /* ---------------- loading ---------------- */

  const loadRecords = useCallback(() => harpRoads.playback().then((r) => setRecords(Array.isArray(r) ? r : [])).catch(() => setRecords([])), []);
  const loadDownloads = useCallback(() => harpRoads.downloads().then((r) => setDownloads(Array.isArray(r) ? r : [])).catch(() => setDownloads([])), []);
  const loadLists = useCallback(() => harpRoads.lists().then((r) => setLists((r && r.lists) || [])).catch(() => setLists([])), []);
  const loadQueue = useCallback(() => harpRoads.queue().then((r) => setMusicQueue((r && r.tracks) || [])).catch(() => setMusicQueue([])), []);
  const loadMyShows = useCallback(() => harpRoads.myShows().then((r) => setMyShows(Array.isArray(r) ? r : [])).catch(() => setMyShows([])), []);

  useEffect(() => {
    document.title = "Harp · Macksie";
    harpRoads.savedShows().then((r) => setShows((Array.isArray(r) ? r : []).map(showView))).catch(() => setShows([]));
    harpRoads.tracks().then((r) => setTracks(Array.isArray(r) ? r : [])).catch(() => setTracks([]));
    harpRoads.files().then((r) => setFiles(Array.isArray(r) ? r : [])).catch(() => setFiles([]));
    harpRoads.episodeQueue().then((r) => setEpQueue((r && r.episode_keys) || [])).catch(() => setEpQueue([]));
    harpRoads.lives().then((r) => setLives(harpLives(r))).catch(() => setLives([]));
    harpRoads.music("").then((r) => { setRootSongs(musicView(r).songs); setMusicNote(""); }).catch((e) => { setRootSongs([]); setMusicNote(harpWords(e)); });
    coreRequest("/api/v1/treasury/blocks").then((r) => setValueBlocks(Array.isArray(r) ? r : [])).catch(() => setValueBlocks([]));
    fetchBank().then(setBank).catch(() => setBank(null));
    loadRecords(); loadDownloads(); loadLists(); loadQueue(); loadMyShows();
    return () => { if (blobUrl.current) URL.revokeObjectURL(blobUrl.current); };
  }, [loadRecords, loadDownloads, loadLists, loadQueue, loadMyShows]);

  // A saving episode reports its progress; ask again while one moves.
  useEffect(() => {
    if (!downloadsMoving(downloads)) return undefined;
    const timer = setTimeout(loadDownloads, 3000);
    return () => clearTimeout(timer);
  }, [downloads, loadDownloads]);

  // New episodes from followed shows, asked when Harp first opens to them.
  const loadFresh = useCallback(async (list) => {
    if (!list.length) { setFresh([]); return; }
    setFreshNote("");
    const answers = await Promise.allSettled(list.slice(0, 8).map((show) => harpRoads.episodes(show.id).then((episodes) => ({ show, episodes }))));
    const ok = answers.filter((a) => a.status === "fulfilled").map((a) => a.value);
    for (const { show, episodes } of ok) cacheEpisodes((episodes || []).map((raw) => episodeView(raw, show)));
    const failed = answers.find((a) => a.status === "rejected");
    if (!ok.length && failed) setFreshNote(harpWords(failed.reason));
    setFresh(ok);
  }, [cacheEpisodes]);
  useEffect(() => {
    if (fresh === null && shows.length && (tab === "listen" || tab === "podcasts")) loadFresh(shows);
  }, [fresh, shows, tab, loadFresh]);

  const recordMap = useMemo(() => playbackMap(records), [records]);
  const freshEpisodes = useMemo(() => (fresh ? newEpisodes(fresh, recordMap) : []), [fresh, recordMap]);
  const jump = useMemo(() => jumpBackIn(records, { shows, tracks }), [records, shows, tracks]);

  /* ---------------- the player ---------------- */

  const savePlace = useCallback(async () => {
    const element = audioRef.current;
    const key = keyRef.current;
    if (!element || !key || !element.currentSrc) return;
    try {
      const saved = await harpRoads.setPlayback(playbackRecord(key, element, speedRef.current));
      setRecords((current) => [saved, ...current.filter((r) => r.episode_key !== saved.episode_key)]);
    } catch { /* keeping the place is a help; failing to keep it never stops the music */ }
  }, []);

  // Keep the place every 15 seconds while something plays.
  useEffect(() => {
    if (paused || !now) return undefined;
    const timer = setInterval(savePlace, 15000);
    return () => clearInterval(timer);
  }, [paused, now, savePlace]);

  // The sleep timer pauses at its time.
  useEffect(() => {
    if (!sleep.until) return undefined;
    const timer = setTimeout(() => { audioRef.current?.pause(); setSleep({ minutes: 0, until: 0 }); setNotice("Sleep timer: paused."); }, Math.max(0, sleep.until - Date.now()));
    return () => clearTimeout(timer);
  }, [sleep]);

  async function start(entry) {
    if (!entry) return;
    await savePlace();
    setLoadingKey(entry.key); setNotice("");
    try {
      let saved = null;
      try { saved = await harpRoads.playbackFor(entry.key); } catch { /* nothing kept: start at the top */ }
      resumeAt.current = saved && !saved.finished && Number(saved.position_seconds) > 5 ? Number(saved.position_seconds) : 0;
      if (saved && saved.speed_milli) { speedRef.current = saved.speed_milli / 1000; setSpeed(speedRef.current); }
      const source = await entry.source();
      const old = blobUrl.current;
      blobUrl.current = source.blob ? source.url : "";
      if (old) setTimeout(() => URL.revokeObjectURL(old), 2000);
      keyRef.current = entry.key;
      shownSecond.current = -1;
      setTime({ at: resumeAt.current, length: entry.length || 0 });
      setNow({ ...entry, src: source.url });
    } catch (error) { say(error); }
    finally { setLoadingKey(""); }
  }

  function itemEntry(item) {
    if (!item) return null;
    if (item.source === "music") {
      return { key: `music:${item.key}`, title: item.title, sub: "Your music", kind: "music", source: async () => ({ url: URL.createObjectURL(await harpRoads.musicAudio(item.key)), blob: true }) };
    }
    if (item.source === "vault") {
      return { key: item.trackId || `vault:${item.key}`, title: item.title, sub: item.trackId ? "Your track" : "From your files", kind: "music", source: async () => ({ url: URL.createObjectURL(await harpRoads.vaultAudio(item.key)), blob: true }) };
    }
    return null;
  }

  function episodeEntry(ep) {
    const copy = savedCopy(downloads, ep.key);
    if (!copy && !ep.audio) return null;
    return {
      key: ep.key, title: ep.title, sub: ep.showTitle || "Podcast", art: ep.art, kind: "podcast", length: ep.duration, fromCore: !!copy,
      source: async () => (copy
        ? { url: URL.createObjectURL(await harpRoads.downloadAudio(copy.download_id)), blob: true }
        : { url: ep.audio, blob: false }),
    };
  }

  function playEpisode(ep) {
    const entry = episodeEntry(ep);
    if (!entry) { setNotice("This episode has no audio Harp can play."); return; }
    setRun({ items: [], at: -1 });
    start(entry);
  }

  function playSaved(record) {
    const ep = episodeCache.current.get(record.episode_key);
    setRun({ items: [], at: -1 });
    start({
      key: record.episode_key, title: (ep && ep.title) || record.title, sub: (ep && ep.showTitle) || "Saved episode", art: ep ? ep.art : "", kind: "podcast", length: ep ? ep.duration : 0, fromCore: true,
      source: async () => ({ url: URL.createObjectURL(await harpRoads.downloadAudio(record.download_id)), blob: true }),
    });
  }

  function playRun(items, from = 0) {
    const playable = (items || []).filter((i) => i && (i.source === "music" || i.source === "vault"));
    if (!playable.length) { setNotice("Nothing here can play yet."); return; }
    let order = playable;
    let at = Math.min(Math.max(0, from), playable.length - 1);
    if (shuffle) { order = shuffled(playable); at = 0; }
    setRun({ items: order, at });
    start(itemEntry(order[at]));
  }

  function queuedNext() {
    return epQueue.filter((k) => k !== keyRef.current).map((k) => episodeCache.current.get(k)).find(Boolean) || null;
  }

  function playNextQueued() {
    const next = queuedNext();
    if (!next) return false;
    changeEpisodeQueue(epQueue.filter((k) => k !== keyRef.current && k !== next.key));
    playEpisode(next);
    return true;
  }

  function step(direction) {
    const element = audioRef.current;
    if (direction < 0 && element && element.currentTime > 4) { element.currentTime = 0; return; }
    if (run.at >= 0 && run.items.length) {
      const next = nextIndex(run.at, run.items.length, direction, repeat === "one" ? "all" : repeat);
      if (next < 0) return;
      setRun({ ...run, at: next });
      start(itemEntry(run.items[next]));
      return;
    }
    if (direction < 0) { if (element) element.currentTime = 0; return; }
    playNextQueued();
  }
  stepRef.current = step;

  async function ended() {
    await savePlace();
    if (sleep.minutes === -1) { setSleep({ minutes: 0, until: 0 }); return; }
    const element = audioRef.current;
    if (repeat === "one" && element) { element.currentTime = 0; element.play().catch(() => {}); return; }
    if (run.at >= 0 && run.items.length) {
      const next = nextIndex(run.at, run.items.length, 1, repeat);
      if (next < 0) { setRun({ items: run.items, at: -1 }); return; }
      setRun({ ...run, at: next });
      start(itemEntry(run.items[next]));
      return;
    }
    if (now && now.kind === "podcast") playNextQueued();
  }

  function loaded() {
    const element = audioRef.current;
    if (!element) return;
    element.playbackRate = speedRef.current;
    const length = Number.isFinite(element.duration) ? element.duration : (now && now.length) || 0;
    if (resumeAt.current > 0 && (!length || resumeAt.current < length - 3)) element.currentTime = resumeAt.current;
    resumeAt.current = 0;
    setTime({ at: element.currentTime, length });
  }

  function ticked(event) {
    const element = event.currentTarget;
    const second = Math.floor(element.currentTime);
    if (second === shownSecond.current) return; // one repaint a second is plenty
    shownSecond.current = second;
    setTime({ at: element.currentTime, length: Number.isFinite(element.duration) ? element.duration : (now && now.length) || 0 });
  }

  function toggle() {
    const element = audioRef.current;
    if (!element) return;
    if (element.paused) element.play().catch(() => setNotice("This could not start playing."));
    else element.pause();
  }

  function skip(seconds) {
    const element = audioRef.current;
    if (!element) return;
    const end = Number.isFinite(element.duration) ? element.duration - 1 : Infinity;
    element.currentTime = Math.max(0, Math.min(end, element.currentTime + seconds));
  }

  function changeSpeed(value) {
    const next = Number(value) || 1;
    speedRef.current = next; setSpeed(next);
    if (audioRef.current) audioRef.current.playbackRate = next;
    savePlace();
  }

  function chooseSleep(value) {
    const choice = Number(value);
    setSleep(choice > 0 ? { minutes: choice, until: Date.now() + choice * 60000 } : { minutes: choice, until: 0 });
  }

  async function closePlayer() {
    await savePlace();
    audioRef.current?.pause();
    setNow(null); setRun({ items: [], at: -1 }); setSleep({ minutes: 0, until: 0 });
    keyRef.current = "";
    if (blobUrl.current) { URL.revokeObjectURL(blobUrl.current); blobUrl.current = ""; }
    loadRecords();
  }

  // The system's media keys reach the player.
  useEffect(() => {
    const session = typeof navigator !== "undefined" ? navigator.mediaSession : null;
    if (!session || !now) return undefined;
    try {
      if (typeof window.MediaMetadata === "function") session.metadata = new window.MediaMetadata({ title: now.title, artist: now.sub, artwork: now.art ? [{ src: now.art }] : [] });
      session.setActionHandler("play", () => audioRef.current?.play());
      session.setActionHandler("pause", () => audioRef.current?.pause());
      session.setActionHandler("previoustrack", () => stepRef.current(-1));
      session.setActionHandler("nexttrack", () => stepRef.current(1));
    } catch { /* a webview without media keys */ }
    return undefined;
  }, [now]);

  /* ---------------- podcasts ---------------- */

  async function search(event) {
    event.preventDefault();
    if (!term.trim()) return;
    setSearching(true); setNotice(""); setView(null);
    try { setFound((await harpRoads.search(term)).map(showView)); }
    catch (error) { setFound([]); say(error); }
    finally { setSearching(false); }
  }

  async function openShow(show) {
    setView({ type: "show", show }); setShowEps(null); setShowNote("");
    try {
      const eps = (await harpRoads.episodes(show.id)).map((raw) => episodeView(raw, show));
      cacheEpisodes(eps); setShowEps(eps);
    } catch (error) { setShowEps([]); setShowNote(harpWords(error)); }
  }

  const following = (id) => shows.some((s) => s.id === id);

  async function follow(show) {
    try {
      const saved = showView(await harpRoads.saveShow(show));
      setShows((current) => [saved, ...current.filter((s) => s.id !== saved.id)]);
      setFresh(null);
      setNotice(`Following ${saved.title}.`);
    } catch (error) { say(error); }
  }

  async function unfollow(show) {
    try {
      await harpRoads.unsaveShow(show.id);
      setShows((current) => current.filter((s) => s.id !== show.id));
      setFresh(null);
      setNotice(`Stopped following ${show.title}.`);
    } catch (error) { say(error); }
  }

  async function saveEpisode(ep) {
    try {
      const record = await harpRoads.startDownload(ep.key, ep);
      setDownloads((current) => [record, ...current.filter((d) => d.download_id !== record.download_id)]);
      setNotice("Saving it onto this computer. It plays from here once it is saved.");
    } catch (error) { say(error); }
  }

  async function markPlayed(ep, played) {
    try {
      const length = Math.floor(ep.duration || 0);
      const saved = await harpRoads.setPlayback({ episode_key: ep.key, position_seconds: played ? length : 0, duration_seconds: length, finished: played, speed_milli: Math.round(speedRef.current * 1000) });
      setRecords((current) => [saved, ...current.filter((r) => r.episode_key !== saved.episode_key)]);
    } catch (error) { say(error); }
  }

  async function changeEpisodeQueue(keys) {
    setEpQueue(keys);
    try { const saved = await harpRoads.setEpisodeQueue(keys); setEpQueue((saved && saved.episode_keys) || keys); }
    catch (error) { say(error); }
  }

  function queueEpisode(ep) {
    if (epQueue.includes(ep.key)) { setNotice("It is already up next."); return; }
    cacheEpisodes([ep]);
    changeEpisodeQueue([...epQueue, ep.key]);
    setNotice(`${ep.title} is up next.`);
  }

  // Queued episodes from another day are named once their show answers.
  useEffect(() => {
    const missing = epQueue.filter((k) => !episodeCache.current.has(k));
    if (!missing.length) return;
    const feeds = [...new Set(missing.map((k) => Number(k.split(":")[1])).filter(Boolean))].slice(0, 3);
    Promise.allSettled(feeds.map((id) => {
      const show = shows.find((s) => s.id === id) || { id, title: "", art: "" };
      return harpRoads.episodes(id).then((raw) => cacheEpisodes(raw.map((r) => episodeView(r, show))));
    }));
  }, [epQueue, shows, cacheEpisodes]);

  /* ---------------- music ---------------- */

  async function openFolder(path) {
    setView({ type: "folder" });
    setFolder((current) => ({ ...current, path, songs: null, note: "" }));
    try {
      const shelf = musicView(await harpRoads.music(path));
      setFolder({ path, folders: shelf.folders, songs: shelf.songs, note: "" });
    } catch (error) { setFolder({ path, folders: [], songs: [], note: harpWords(error) }); }
  }

  async function saveList(list) {
    try { const answer = await harpRoads.saveList(list); await loadLists(); return answer.list; }
    catch (error) { say(error); return null; }
  }

  async function removeList(list) {
    try { await harpRoads.removeList(list.id); await loadLists(); return true; }
    catch (error) { say(error); return false; }
  }

  async function addToList(list, item) {
    const saved = await saveList({ ...list, items: [...list.items, item] });
    if (saved) setNotice(`Added to ${saved.name}.`);
    setAdding(null);
  }

  async function newListWith(name, item) {
    const clean = String(name || "").trim();
    if (!clean) { setNotice("Give the playlist a name first."); return null; }
    const saved = await saveList({ name: clean, items: item ? [item] : [] });
    if (saved) setNotice(`Made the playlist ${saved.name}.`);
    setAdding(null);
    return saved;
  }

  async function enqueueTrack(track) {
    try { const answer = await harpRoads.enqueue(track.track_id); setMusicQueue((answer && answer.tracks) || []); setNotice(`${track.title} is up next.`); }
    catch (error) { say(error); }
  }

  const shelf = { lists, adding, setAdding, addToList, newListWith };
  const playingKey = now ? now.key : "";

  /* ---------------- rows (plain render functions: no state of their own) ---------------- */

  function songRow(song, onPlay) {
    const key = `music:${song.path}`;
    return <li key={song.path} className={`hp-row${playingKey === key ? " is-playing" : ""}`}>
      <button type="button" className="hp-play" disabled={!song.playable || loadingKey === key} onClick={onPlay} aria-label={`Play ${song.title}`}><FiPlay aria-hidden="true" /></button>
      <span className="hp-row__words"><strong>{song.title}</strong><small>{song.playable ? song.format.toUpperCase() : song.why}</small></span>
      {song.playable ? <AddToList item={songItem(song)} shelf={shelf} /> : null}
    </li>;
  }

  function episodeRow(ep, showName = false) {
    const resume = resumeView(recordMap.get(ep.key), ep.duration);
    const copy = savedCopy(downloads, ep.key);
    const saving = downloads.find((d) => d.episode_key === ep.key && d.state !== "done" && d.state !== "failed");
    return <li key={ep.key} className={`hp-row hp-row--tall${playingKey === ep.key ? " is-playing" : ""}${resume.state === "played" ? " is-played" : ""}`}>
      <button type="button" className="hp-play" disabled={!(copy || ep.audio) || loadingKey === ep.key} onClick={() => playEpisode(ep)} aria-label={`${resume.state === "started" ? "Resume" : "Play"} ${ep.title}`}>{resume.state === "started" ? <FiRotateCw aria-hidden="true" /> : <FiPlay aria-hidden="true" />}</button>
      <button type="button" className="hp-row__words hp-linkish" onClick={() => setView({ type: "episode", ep, from: view })}>
        {showName && ep.showTitle ? <em>{ep.showTitle}</em> : null}
        <strong>{ep.title}</strong>
        <small>{[dateWords(ep.published), minutes(ep.duration), resume.words, copy ? "Saved on this computer" : saving ? downloadView(saving).words : ""].filter(Boolean).join(" · ")}</small>
        <Bar percent={resume.state === "started" ? resume.percent : 0} />
      </button>
      <span className="hp-row__end">
        <button type="button" className="hp-icon" onClick={() => queueEpisode(ep)} aria-label={`Add ${ep.title} to up next`} title="Up next"><FiList aria-hidden="true" /></button>
        {ep.audio && !copy && !saving ? <button type="button" className="hp-icon" onClick={() => saveEpisode(ep)} aria-label={`Save ${ep.title} onto this computer`} title="Save"><FiDownload aria-hidden="true" /></button> : null}
      </span>
    </li>;
  }

  function showGrid(list) {
    return <div className="hp-grid">{list.map((show) => <button type="button" key={show.id} className="hp-tile" onClick={() => openShow(show)}>
      <Art src={show.art} kind="podcast" size="hp-art--fill" />
      <strong>{show.title}</strong><small>{show.author || "Independent show"}</small>
    </button>)}</div>;
  }

  /* ---------------- screens without their own state ---------------- */

  function showScreen(show) {
    const latest = showEps && showEps.find((ep) => ep.audio || savedCopy(downloads, ep.key));
    return <>
      <Back onClick={() => setView(null)} words={tab === "podcasts" ? "Podcasts" : "Back"} />
      <header className="hp-show">
        <Art src={show.art} kind="podcast" size="hp-art--xl" />
        <div>
          <h2>{show.title}</h2>
          <p className="hp-quiet">{show.author || "Independent show"}</p>
          <div className="hp-actions">
            {latest ? <button type="button" className="hp-solid" onClick={() => playEpisode(latest)}><FiPlay aria-hidden="true" /> Play latest</button> : null}
            {following(show.id)
              ? <button type="button" className="hp-ghost" aria-pressed="true" onClick={() => unfollow(show)}><FiCheck aria-hidden="true" /> Following</button>
              : <button type="button" className="hp-ghost" aria-pressed="false" onClick={() => follow(show)}><FiPlus aria-hidden="true" /> Follow</button>}
            {show.feedUrl ? <button type="button" className="hp-ghost" onClick={() => shareToPlaza({ kind: "track", url: show.feedUrl, title: show.title, image: show.art, note: show.author })}><FiShare2 aria-hidden="true" /> Share to Plaza</button> : null}
          </div>
        </div>
      </header>
      {show.description ? <p className="hp-notes">{show.description}</p> : null}
      <Section title="Episodes" action={showEps && showEps.length ? <small className="hp-count">{showEps.length} newest</small> : null}>
        {showNote ? <p className="hp-quiet">{showNote}</p>
          : showEps === null ? <p className="hp-quiet">Getting the episodes&hellip;</p>
          : showEps.length === 0 ? <XuEmpty className="hp-empty" text="This show has no episodes yet." />
          : <ul className="hp-rows">{showEps.map((ep) => episodeRow(ep))}</ul>}
      </Section>
      <p className="hp-foot">Episodes come from the show's own feed, found through Podcast Index. Playing one streams it from the show's server; a saved episode plays from this computer instead.</p>
    </>;
  }

  function episodeScreen(ep, from) {
    const resume = resumeView(recordMap.get(ep.key), ep.duration);
    const copy = savedCopy(downloads, ep.key);
    return <>
      <Back onClick={() => setView(from || null)} />
      <header className="hp-show">
        <Art src={ep.art} kind="podcast" size="hp-art--xl" />
        <div>
          {ep.showTitle ? <p className="hp-eyebrow">{ep.showTitle}</p> : null}
          <h2>{ep.title}</h2>
          <p className="hp-quiet">{[dateWords(ep.published), minutes(ep.duration), resume.words].filter(Boolean).join(" · ")}</p>
          <div className="hp-actions">
            <button type="button" className="hp-solid" disabled={!(copy || ep.audio)} onClick={() => playEpisode(ep)}>{resume.state === "started" ? <><FiRotateCw aria-hidden="true" /> Resume at {clock(resume.at)}</> : <><FiPlay aria-hidden="true" /> Play</>}</button>
            <button type="button" className="hp-ghost" onClick={() => queueEpisode(ep)}><FiList aria-hidden="true" /> Up next</button>
            {copy ? <span className="hp-badge"><FiCheck aria-hidden="true" /> Saved on this computer</span>
              : ep.audio ? <button type="button" className="hp-ghost" onClick={() => saveEpisode(ep)}><FiDownload aria-hidden="true" /> Save</button> : null}
            <button type="button" className="hp-ghost" onClick={() => markPlayed(ep, resume.state !== "played")}>{resume.state === "played" ? "Mark as not played" : "Mark as played"}</button>
          </div>
        </div>
      </header>
      <Section title="Show notes">
        {ep.notes ? <p className="hp-notes">{ep.notes}</p> : <p className="hp-quiet">This episode came with no notes.</p>}
      </Section>
      {ep.recipients.length ? <Section title="Who this show asks support to go to">
        <ul className="hp-split">{ep.recipients.map((r, i) => <li key={`${r.name}-${i}`}><span>{r.name}</span>{r.split != null ? <small>{r.split}%</small> : null}</li>)}</ul>
        <p className="hp-quiet">Harp does not send boosts. To support the show, use the ways its own site offers.</p>
      </Section> : null}
    </>;
  }

  function folderScreen() {
    const crumbs = folder.path ? folder.path.split("/") : [];
    const playable = (folder.songs || []).filter((s) => s.playable);
    return <>
      <Back onClick={() => setView(null)} words="Mine" />
      <header className="hp-screen-head">
        <h2>Songs on this computer</h2>
        <nav className="hp-crumbs" aria-label="Folder">
          <button type="button" className="hp-crumb" onClick={() => openFolder("")}>Music</button>
          {crumbs.map((part, i) => <button type="button" className="hp-crumb" key={`${part}-${i}`} onClick={() => openFolder(crumbs.slice(0, i + 1).join("/"))}>{part}</button>)}
        </nav>
      </header>
      {playable.length ? <div className="hp-runbar">
        <button type="button" className="hp-solid" onClick={() => playRun(playable.map(songItem))}><FiPlay aria-hidden="true" /> Play all</button>
        <button type="button" className="hp-ghost" aria-pressed={shuffle} onClick={() => setShuffle(!shuffle)}><FiShuffle aria-hidden="true" /> {shuffle ? "Shuffle on" : "Shuffle off"}</button>
      </div> : null}
      {folder.note ? <p className="hp-quiet">{folder.note}</p>
        : folder.songs === null ? <p className="hp-quiet">Opening the folder&hellip;</p>
        : !folder.folders.length && !folder.songs.length ? <XuEmpty className="hp-empty" text={folder.path ? "This folder is empty." : "No music found yet. Put songs in your Music folder and they show here."} />
        : <ul className="hp-rows">
          {folder.folders.map((f) => <li key={f.path} className="hp-row"><button type="button" className="hp-row__words hp-linkish hp-row--folder" onClick={() => openFolder(f.path)}><Art kind="folder" size="hp-art--sm" /><span><strong>{f.name}</strong><small>{plural(f.count, "item", "items")}</small></span><FiChevronRight aria-hidden="true" /></button></li>)}
          {folder.songs.map((song) => songRow(song, () => playRun(playable.map(songItem), Math.max(0, playable.indexOf(song)))))}
        </ul>}
      <p className="hp-foot">Where your music lives: the songs in your Music folder, also listed in your <a href="#/library" onClick={(e) => openInShell(e, "#/library")}>Library</a>. The public shelf's sounds are on the Library page.</p>
    </>;
  }

  function savedScreen() {
    return <>
      <Back onClick={() => setView(null)} words="Mine" />
      <header className="hp-screen-head"><h2>Saved on this computer</h2></header>
      <p className="hp-quiet">Episodes you save are kept by your Core on this computer, so they play from here without the show's server.</p>
      {downloads.length === 0 ? <XuEmpty className="hp-empty" text="Nothing saved yet. Press Save beside an episode." />
        : <ul className="hp-rows">{downloads.map((record) => {
          const d = downloadView(record);
          return <li key={d.id} className={`hp-row${playingKey === d.key ? " is-playing" : ""}`}>
            <button type="button" className="hp-play" disabled={!d.ready} aria-label={`Play ${d.title}`} onClick={() => playSaved(record)}><FiPlay aria-hidden="true" /></button>
            <span className="hp-row__words"><strong>{d.title}</strong><small>{d.words}</small>{d.state === "downloading" ? <Bar percent={d.percent} /> : null}</span>
          </li>;
        })}</ul>}
      <p className="hp-foot">Harp saves up to 10 GB of episodes a day. Saved episodes stay until the owner clears Harp's saved folder on this computer.</p>
    </>;
  }

  /* ---------------- the four places ---------------- */

  const upNextEpisodes = epQueue.map((k) => episodeCache.current.get(k) || { key: k, title: "An episode", showTitle: "Getting its name", audio: "", duration: 0, recipients: [] });

  const listenTab = <>
    {lives.length ? <button type="button" className="hp-onair" onClick={() => setTab("radio")}>
      <span className="hp-pulse" aria-hidden="true" /><span><strong>{lives.length === 1 ? `${lives[0].title || "A live show"} is on now` : `${lives.length} live shows are on now`}</strong><small>Open Radio to listen</small></span><FiChevronRight aria-hidden="true" />
    </button> : null}
    {jump.length ? <Section title="Jump back in">
      <div className="hp-jump">{jump.map((j) => {
        const ep = j.kind === "episode" ? episodeCache.current.get(j.key) : null;
        return <button type="button" key={j.key} className="hp-jump__tile" onClick={() => { if (j.kind === "episode") { if (ep) playEpisode(ep); else openShow(j.show); } else playRun([j.item]); }}>
          <Art src={j.show ? j.show.art : ""} kind={j.kind === "episode" ? "podcast" : "music"} size="hp-art--sm" />
          <span><strong>{ep ? ep.title : j.title}</strong><small>{ep ? j.title : j.sub}</small><Bar percent={j.resume.percent} /></span>
        </button>;
      })}</div>
    </Section> : null}
    {upNextEpisodes.length || musicQueue.length ? <Section title="Up next">
      <ul className="hp-rows">
        {upNextEpisodes.map((ep) => <li key={ep.key} className="hp-row">
          <button type="button" className="hp-play" disabled={!(ep.audio || savedCopy(downloads, ep.key))} onClick={() => { changeEpisodeQueue(epQueue.filter((k) => k !== ep.key)); playEpisode(ep); }} aria-label={`Play ${ep.title}`}><FiPlay aria-hidden="true" /></button>
          <span className="hp-row__words"><em>{ep.showTitle}</em><strong>{ep.title}</strong></span>
          <button type="button" className="hp-icon" onClick={() => changeEpisodeQueue(epQueue.filter((k) => k !== ep.key))} aria-label={`Take ${ep.title} off up next`} title="Take off"><FiX aria-hidden="true" /></button>
        </li>)}
        {musicQueue.map((track, i) => <li key={`${track.track_id}-${i}`} className="hp-row">
          <button type="button" className="hp-play" disabled={!trackItem(track)} onClick={() => playRun(musicQueue.map(trackItem).filter(Boolean), i)} aria-label={`Play ${track.title}`}><FiPlay aria-hidden="true" /></button>
          <span className="hp-row__words"><em>Your track</em><strong>{track.title}</strong></span>
        </li>)}
      </ul>
    </Section> : null}
    <Section title="New from your shows" action={shows.length ? <button type="button" className="hp-link" onClick={() => setTab("podcasts")}>All podcasts</button> : null}>
      {!shows.length ? <XuEmpty className="hp-empty" text="Follow a show and its new episodes show here.">
        <button type="button" className="hp-solid" onClick={() => setTab("podcasts")}><FiSearch aria-hidden="true" /> Find a podcast</button>
      </XuEmpty>
        : freshNote ? <p className="hp-quiet">{freshNote}</p>
        : fresh === null ? <p className="hp-quiet">Getting new episodes&hellip;</p>
        : freshEpisodes.length === 0 ? <p className="hp-quiet">You are all caught up.</p>
        : <ul className="hp-rows">{freshEpisodes.slice(0, 5).map((ep) => episodeRow(ep, true))}</ul>}
    </Section>
    <Section title="Your playlists" action={<button type="button" className="hp-link" onClick={() => { setTabState("mine"); setView({ type: "lists" }); }}>All playlists</button>}>
      {lists && lists.length ? <div className="hp-jump">{lists.slice(0, 6).map((l) => <button type="button" key={l.id} className="hp-jump__tile" disabled={!l.items.length} onClick={() => playRun(l.items)}>
        <Art kind="list" size="hp-art--sm" /><span><strong>{l.name}</strong><small>{plural(l.items.length, "song", "songs")}</small></span>
      </button>)}</div> : <p className="hp-quiet">{lists === null ? "Getting your playlists\u2026" : "No playlists yet. Press Playlist beside any song to start one."}</p>}
    </Section>
    <Section title="Newest in your music folder" action={<button type="button" className="hp-link" onClick={() => { setTabState("mine"); openFolder(""); }}>All songs</button>}>
      {musicNote ? <p className="hp-quiet">{musicNote}</p>
        : rootSongs === null ? <p className="hp-quiet">Looking in your music folder&hellip;</p>
        : rootSongs.length === 0 ? <p className="hp-quiet">No songs at the top of your music folder. Open All songs to look inside its folders.</p>
        : <ul className="hp-rows">{rootSongs.slice(0, 6).map((song) => songRow(song, () => { const ok = rootSongs.filter((s) => s.playable); playRun(ok.map(songItem), Math.max(0, ok.indexOf(song))); }))}</ul>}
    </Section>
  </>;

  const podcastsTab = <>
    <form className="hp-search" onSubmit={search} role="search">
      <FiSearch aria-hidden="true" />
      <input value={term} onChange={(e) => setTerm(e.target.value)} maxLength={160} placeholder="Search every podcast" aria-label="Search podcasts" />
      <button type="submit" className="hp-solid" disabled={searching || !term.trim()}>{searching ? "Searching\u2026" : "Search"}</button>
    </form>
    {found !== null ? <Section title="Shows found" action={<button type="button" className="hp-link" onClick={() => { setFound(null); setTerm(""); }}>Clear</button>}>
      {found.length ? showGrid(found) : <p className="hp-quiet">{searching ? "Searching\u2026" : notice ? "" : "No show by those words. Try other words."}</p>}
    </Section> : null}
    <Section title="Shows you follow">
      {shows.length ? showGrid(shows) : <XuEmpty className="hp-empty" text="Search to discover shows from Podcast Index." />}
    </Section>
    {shows.length ? <Section title="New episodes">
      {freshNote ? <p className="hp-quiet">{freshNote}</p>
        : fresh === null ? <p className="hp-quiet">Getting new episodes&hellip;</p>
        : freshEpisodes.length === 0 ? <p className="hp-quiet">You are all caught up.</p>
        : <ul className="hp-rows">{freshEpisodes.map((ep) => episodeRow(ep, true))}</ul>}
    </Section> : null}
    <p className="hp-foot">Podcast search comes from Podcast Index, asked by your own Core. Shows belong to the people who make them.</p>
  </>;

  const radioTab = <>
    <LivePicker app="harp" />
    <Section title="Member stations">
      <p className="hp-quiet">Stations that play all day are not open in Harp yet. Live shows above are on when their makers go live.</p>
    </Section>
  </>;

  const savedCount = downloads.filter((d) => d.state === "done").length;
  const mineRows = [
    ["folder", "Songs on this computer", "Your Music folder", FiMusic, () => openFolder("")],
    ["lists", "Playlists", lists ? `${lists.length}` : "", FiList, () => setView({ type: "lists" })],
    ["tracks", "Your tracks", tracks.length ? `${tracks.length}` : "", FiDisc, () => setView({ type: "tracks" })],
    ["saved", "Saved on this computer", savedCount ? `${savedCount}` : "", FiDownload, () => setView({ type: "saved" })],
    ["make", "Shows you make", myShows && myShows.length ? `${myShows.length}` : "", FiMic, () => setView({ type: "make" })],
  ];
  const mineTab = <>
    <ul className="hp-rows hp-hub">{mineRows.map(([id, words, count, Icon, open]) => <li key={id} className="hp-row">
      <button type="button" className="hp-row__words hp-linkish hp-row--folder" onClick={open}>
        <span className="hp-hub__icon" aria-hidden="true"><Icon /></span>
        <span><strong>{words}</strong>{id === "folder" ? <small>{count}</small> : null}</span>
        {id !== "folder" && count ? <span className="hp-count">{count}</span> : null}
        <FiChevronRight aria-hidden="true" />
      </button>
    </li>)}</ul>
    <p className="hp-foot">Your library, playlists, queue and where you left off stay on this computer.</p>
  </>;

  const toMine = () => setView(null);
  let body;
  if (view && view.type === "show") body = showScreen(view.show);
  else if (view && view.type === "episode") body = episodeScreen(view.ep, view.from);
  else if (view && view.type === "folder") body = folderScreen();
  else if (view && view.type === "lists") body = <ListsScreen lists={lists} shelf={shelf} shuffle={shuffle} setShuffle={setShuffle} playRun={playRun} saveList={saveList} removeList={removeList} onBack={toMine} />;
  else if (view && view.type === "tracks") body = <TracksScreen files={files} valueBlocks={valueBlocks} tracks={tracks} onTrackMade={(made) => { setTracks((cur) => [made, ...cur]); setNotice(`${made.title} is one of your tracks now.`); }} shelf={shelf} playingKey={playingKey} loadingKey={loadingKey} playRun={playRun} enqueueTrack={enqueueTrack} say={say} onBack={toMine} />;
  else if (view && view.type === "saved") body = savedScreen();
  else if (view && view.type === "make") body = <MakeScreen files={files} myShows={myShows} onShowMade={(made) => setMyShows((cur) => [made, ...(cur || [])])} bank={bank} setNotice={setNotice} say={say} onBack={toMine} />;
  else body = tab === "listen" ? listenTab : tab === "podcasts" ? podcastsTab : tab === "radio" ? radioTab : mineTab;

  const online = manor.data.health?.status === "ok";
  const length = time.length || (now && now.length) || 0;
  const canNext = (run.at >= 0 && run.items.length > 1) || !!(now && now.kind === "podcast" && queuedNext());

  return <MacksieShell activeWard="harp" className={`hp-page${now ? " hp-page--playing" : ""}`} identity={manor.data.identity} nodeName={manor.data.identity?.node_name || manor.data.device?.device_name} online={online} peerCount={Array.isArray(manor.data.mesh) ? manor.data.mesh.length : 0} onRefresh={manor.refresh} title="Harp">
    <header className="hp-heading">
      <div><h1>Harp</h1><p>Listen to music and podcasts.</p></div>
      <button type="button" className="hp-ghost hp-home" onClick={goHome}><FiHome aria-hidden="true" /> Home</button>
    </header>
    <nav className="hp-tabs" role="tablist" aria-label="Harp">
      {TABS.map(([id, words, Icon]) => <button key={id} type="button" role="tab" aria-selected={tab === id} className={tab === id ? "on" : ""} onClick={() => setTab(id)}><Icon aria-hidden="true" /> {words}</button>)}
    </nav>
    {notice ? <div className="hp-notice" role="status"><span>{notice}</span><button type="button" className="hp-ghost" onClick={() => setNotice("")}>OK</button></div> : null}
    <div className="hp-body">{body}</div>

    <audio ref={audioRef} src={now ? now.src : undefined} autoPlay preload="metadata"
      onLoadedMetadata={loaded} onPlay={() => setPaused(false)} onPause={() => { setPaused(true); savePlace(); }} onEnded={ended} onTimeUpdate={ticked}
      onError={(e) => { if (now && e.currentTarget.error) setNotice(now.kind === "podcast" && !now.fromCore ? "This episode could not be played. The show's server may be away. Save it to play it from this computer." : "This file could not be played here."); }} />

    {now ? <aside className="hp-player" aria-label="Now playing">
      <div className="hp-player__now">
        <Art src={now.art} kind={now.kind} size="hp-art--sm" />
        <span><small>{now.sub}{now.fromCore ? " · from this computer" : ""}</small><strong>{now.title}</strong></span>
      </div>
      <div className="hp-player__controls">
        <div className="hp-player__buttons">
          <button type="button" className="hp-icon" onClick={() => skip(-SKIP_BACK)} aria-label={`Back ${SKIP_BACK} seconds`} title={`Back ${SKIP_BACK} seconds`}><FiRotateCcw aria-hidden="true" /></button>
          <button type="button" className="hp-icon" onClick={() => step(-1)} aria-label="Previous"><FiSkipBack aria-hidden="true" /></button>
          <button type="button" className="hp-big" onClick={toggle} aria-label={paused ? "Play" : "Pause"} disabled={!!loadingKey}>{paused ? <FiPlay aria-hidden="true" /> : <FiPause aria-hidden="true" />}</button>
          <button type="button" className="hp-icon" onClick={() => step(1)} aria-label="Next" disabled={!canNext}><FiSkipForward aria-hidden="true" /></button>
          <button type="button" className="hp-icon" onClick={() => skip(SKIP_FORWARD)} aria-label={`Forward ${SKIP_FORWARD} seconds`} title={`Forward ${SKIP_FORWARD} seconds`}><FiRotateCw aria-hidden="true" /></button>
        </div>
        <div className="hp-scrub">
          <span>{clock(time.at)}</span>
          <input type="range" min="0" max={Math.max(1, Math.floor(length))} value={Math.min(Math.floor(time.at), Math.max(1, Math.floor(length)))} aria-label="Position" onChange={(e) => { if (audioRef.current) audioRef.current.currentTime = Number(e.target.value); }} />
          <span>{length ? clock(length) : "--:--"}</span>
        </div>
      </div>
      <div className="hp-player__more">
        {run.at >= 0 && run.items.length > 1 ? <>
          <button type="button" className="hp-icon" aria-pressed={shuffle} onClick={() => setShuffle(!shuffle)} aria-label={shuffle ? "Shuffle on" : "Shuffle off"} title={shuffle ? "Shuffle on" : "Shuffle off"}><FiShuffle aria-hidden="true" /></button>
          <small className="hp-count">{run.at + 1} of {run.items.length}</small>
        </> : null}
        <button type="button" className="hp-icon" aria-pressed={repeat !== "off"} onClick={() => setRepeat(nextRepeat(repeat))} aria-label={REPEAT_WORDS[repeat]} title={REPEAT_WORDS[repeat]}><FiRepeat aria-hidden="true" />{repeat === "one" ? <b className="hp-one">1</b> : null}</button>
        <label title="Speed"><FiClock aria-hidden="true" /><span className="hp-sr">Speed</span><select value={speed} onChange={(e) => changeSpeed(e.target.value)} aria-label="Playback speed">{SPEEDS.map((s) => <option key={s} value={s}>{s}x</option>)}</select></label>
        <label title="Sleep timer"><FiMoon aria-hidden="true" /><span className="hp-sr">Sleep timer</span><select value={sleep.minutes} onChange={(e) => chooseSleep(e.target.value)} aria-label="Sleep timer">{SLEEP_CHOICES.map((c) => <option key={c.minutes} value={c.minutes}>{c.words}</option>)}</select></label>
        <button type="button" className="hp-close" onClick={closePlayer}><FiX aria-hidden="true" /> Close</button>
      </div>
    </aside> : null}
  </MacksieShell>;
}
