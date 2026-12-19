// The Harp (UI v2): music and podcasts in one player.
//   Your music  the songs on this computer (the Library's music folder),
//               your Harp tracks, and the queue.
//   Podcasts    search every show (Podcast Index), save shows, play,
//               download, pick up where you left off.
//   Make        your own show: episodes from your audio, a public feed
//               any podcast app can follow, comments, Share to Plaza.
// One player bar stays at the bottom whatever you open.
import { useCallback, useEffect, useRef, useState } from "react";
import {
  FiAlertTriangle, FiCopy, FiDownload, FiFolder, FiHeadphones, FiList, FiMic, FiMusic,
  FiPlay, FiPlus, FiRadio, FiSearch, FiShare2, FiStar,
} from "react-icons/fi";
import { coreBlobRequest, coreRequest } from "../api/coreClient";
import { fetchBank, tipLineView } from "../api/bank";
import MacksieShell from "../components/MacksieShell";
import { useManorState } from "../hooks/useManorState";
import ThreadComments from "../components/ThreadComments";
import { shareToPlaza } from "../share";
import "../styles/HarpPage.css";
import XuEmpty from "../components/XuEmpty";
import LivePicker from "../components/LivePicker";

const JSON_POST = (body) => ({ method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });

function minutes(seconds) {
  if (!seconds) return "";
  const m = Math.round(seconds / 60);
  return m < 60 ? `${m} min` : `${Math.floor(m / 60)} h ${m % 60} min`;
}

function cleanText(html) {
  return String(html || "").replace(/<[^>]*>/g, " ").replace(/\s+/g, " ").trim();
}

export default function HarpPage() {
  const manor = useManorState();
  const [tab, setTab] = useState(() => (window.location.hash.includes("podcasts") ? "podcasts" : window.location.hash.includes("make") ? "make" : window.location.hash.includes("live") ? "live" : "music"));
  const [term, setTerm] = useState("");
  const [feeds, setFeeds] = useState([]);
  const [searched, setSearched] = useState(false);
  const [episodes, setEpisodes] = useState([]);
  const [selected, setSelected] = useState(null);
  const [playing, setPlaying] = useState(null);
  const [library, setLibrary] = useState([]);
  const [tracks, setTracks] = useState([]);
  const [valueBlocks, setValueBlocks] = useState([]);
  const [valueBlockId, setValueBlockId] = useState("");
  const [queue, setQueue] = useState([]);
  const [chosenFile, setChosenFile] = useState("");
  const [trackTitle, setTrackTitle] = useState("");
  const [duration, setDuration] = useState(180);
  const [audioUrl, setAudioUrl] = useState("");
  const audioUrlRef = useRef("");
  const [savedShows, setSavedShows] = useState([]);
  const [downloads, setDownloads] = useState([]);
  const [myShows, setMyShows] = useState([]);
  const [images, setImages] = useState([]);
  const [speed, setSpeed] = useState(1);
  const [showForm, setShowForm] = useState({ title: "", description: "", author: "", language: "en", categories: "", artwork_file_id: "" });
  const [episodeForm, setEpisodeForm] = useState({ show_id: "", title: "", audio_file_id: "", duration_seconds: 0 });
  const audioElementRef = useRef(null);
  const resumeRef = useRef(0);
  const playingKeyRef = useRef("");
  const speedRef = useRef(1);
  const [busy, setBusy] = useState(false);
  const [bank, setBank] = useState(null);
  const [notice, setNotice] = useState("");
  // The music folder on this computer (the Library's music shelf).
  const [folder, setFolder] = useState("");
  const [songs, setSongs] = useState(null);
  const [songsError, setSongsError] = useState("");
  // Playlists (kept on the house) and the play order: a run of songs that
  // plays on by itself, with shuffle and repeat.
  const [lists, setLists] = useState([]);
  const [openList, setOpenList] = useState(null);
  const [run, setRun] = useState({ items: [], at: -1 });
  const [shuffle, setShuffle] = useState(false);
  const [repeat, setRepeat] = useState("off"); // off | all | one
  const [adding, setAdding] = useState(null);

  useEffect(() => { let live = true; fetchBank().then((view) => { if (live) setBank(view); }).catch(() => {}); return () => { live = false; }; }, []);
  useEffect(() => {
    document.title = "Harp · Macksie";
    Promise.all([coreRequest("/api/v1/files"), coreRequest("/api/v1/harp/tracks"), coreRequest("/api/v1/harp/queue")])
      .then(([files, ownedTracks, currentQueue]) => {
        setLibrary(files.filter(file => file.visibility === "private" && file.content_type?.startsWith("audio/")));
        setImages(files.filter(file => file.visibility === "private" && file.content_type?.startsWith("image/")));
        setTracks(ownedTracks);
        setQueue(currentQueue.tracks || []);
      })
      .catch(() => { /* a visitor has no tracks; the music tab says so */ });
    coreRequest("/api/v1/treasury/blocks").then(setValueBlocks).catch(() => setValueBlocks([]));
    coreRequest("/api/v1/harp/saved-shows").then(setSavedShows).catch(() => setSavedShows([]));
    coreRequest("/api/v1/harp/downloads").then(setDownloads).catch(() => setDownloads([]));
    coreRequest("/api/v1/harp/my-shows").then(setMyShows).catch(() => setMyShows([]));
    coreRequest("/api/v1/harp/playback").then(all => { const withSpeed = Array.isArray(all) ? all.find(item => item.speed_milli) : null; if (withSpeed) { setSpeed(withSpeed.speed_milli / 1000); speedRef.current = withSpeed.speed_milli / 1000; } }).catch(() => {});
    return () => { if (audioUrlRef.current) URL.revokeObjectURL(audioUrlRef.current); };
  }, []);

  const loadSongs = useCallback(async (path) => {
    setSongsError("");
    try {
      const r = await coreRequest(`/api/v1/library/music?folder=${encodeURIComponent(path)}`);
      setSongs(r.items || []); setFolder(path);
    } catch (error) {
      setSongs([]);
      setSongsError(/owner|sign in|not accepted|40[13]/i.test(error.message) ? "The music folder belongs to this computer's owner. Sign in as the owner to play it." : error.message);
    }
  }, []);
  useEffect(() => { loadSongs(""); }, [loadSongs]);
  const loadLists = useCallback(() => coreRequest("/api/v1/harp/lists").then((r) => setLists(r.lists || [])).catch(() => setLists([])), []);
  useEffect(() => { loadLists(); }, [loadLists]);

  const itemOfSong = (song) => ({ source: "music", key: song.path, title: song.name.replace(/\.[a-z0-9]+$/i, ""), by: "" });
  function playItem(item) {
    if (item.source === "music") return playBlob(`music:${item.key}`, item.title, `/api/v1/library/bytes?shelf=music&path=${encodeURIComponent(item.key)}`, "music");
    if (item.source === "vault") return playBlob(`vault:${item.key}`, item.title, `/api/v1/files/${encodeURIComponent(item.key)}/content`, "vault");
    return undefined;
  }
  function startRun(items, from = 0) {
    const playable = items.filter((i) => i.source !== "episode");
    if (!playable.length) return;
    let order = playable;
    if (shuffle) { order = [...playable]; for (let i = order.length - 1; i > 0; i--) { const j = Math.floor(Math.random() * (i + 1)); [order[i], order[j]] = [order[j], order[i]]; } from = 0; }
    setRun({ items: order, at: from });
    playItem(order[from]);
  }
  function step(d) {
    if (!run.items.length) return;
    let next = run.at + d;
    if (next >= run.items.length) { if (repeat !== "all") { setRun({ ...run, at: -1 }); return; } next = 0; }
    if (next < 0) next = 0;
    setRun({ ...run, at: next });
    playItem(run.items[next]);
  }
  async function songEnded() {
    await savePosition();
    if (repeat === "one" && audioElementRef.current) { audioElementRef.current.currentTime = 0; audioElementRef.current.play().catch(() => {}); return; }
    if (run.at >= 0) step(1);
  }
  async function saveList(list) {
    try {
      const r = list.id
        ? await coreRequest(`/api/v1/harp/lists/${list.id}`, { method: "PUT", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ name: list.name, items: list.items }) })
        : await coreRequest("/api/v1/harp/lists", JSON_POST({ name: list.name, items: list.items }));
      await loadLists();
      return r.list;
    } catch (error) { setNotice(error.message); return null; }
  }
  async function newList(firstItem) {
    const name = window.prompt("Name your new list", "My list");
    if (!name) return;
    const made = await saveList({ name, items: firstItem ? [firstItem] : [] });
    if (made) setNotice(`Made “${made.name}”.`);
    setAdding(null);
  }
  async function addTo(list, item) {
    await saveList({ ...list, items: [...list.items, item] });
    setNotice(`Added to “${list.name}”.`);
    setAdding(null);
  }
  async function dropFrom(list, index) {
    const next = await saveList({ ...list, items: list.items.filter((_, i) => i !== index) });
    if (next) setOpenList(next);
  }
  async function removeList(list) {
    if (!window.confirm(`Remove the list “${list.name}”? The songs stay where they are.`)) return;
    try { await coreRequest(`/api/v1/harp/lists/${list.id}`, { method: "DELETE" }); setOpenList(null); loadLists(); }
    catch (error) { setNotice(error.message); }
  }

  function releaseBlob() {
    if (audioUrlRef.current) URL.revokeObjectURL(audioUrlRef.current);
    audioUrlRef.current = "";
  }

  async function search(event) {
    event.preventDefault();
    setBusy(true); setNotice(""); setSelected(null); setEpisodes([]); setSearched(true);
    try { setFeeds(await coreRequest(`/api/v1/harp/discover?q=${encodeURIComponent(term.trim())}`)); }
    catch (error) { setNotice(error.message); }
    finally { setBusy(false); }
  }

  async function openFeed(feed) {
    setSelected(feed); setEpisodes([]); setNotice("");
    try { setEpisodes(await coreRequest(`/api/v1/harp/episodes?feed_id=${encodeURIComponent(feed.id)}`)); }
    catch (error) { setNotice(error.message); }
  }

  function episodeKey(feed, episode) { return `pi:${feed.id}:${episode.id}`; }

  async function savePosition() {
    const element = audioElementRef.current;
    const key = playingKeyRef.current;
    if (!element || !key) return;
    try {
      await coreRequest("/api/v1/harp/playback", JSON_POST({ episode_key: key, position_seconds: Math.floor(element.currentTime || 0), duration_seconds: Math.floor(element.duration || 0), finished: element.ended === true, speed_milli: Math.round(speedRef.current * 1000) }));
    } catch { /* playback state is a convenience; failing to save it must not interrupt listening */ }
  }

  async function beginPlayback(key, resumeFromPlayback) {
    playingKeyRef.current = key;
    resumeRef.current = 0;
    if (resumeFromPlayback) {
      try {
        const saved = await coreRequest(`/api/v1/harp/playback?key=${encodeURIComponent(key)}`);
        if (saved && !saved.finished && saved.position_seconds > 5) resumeRef.current = saved.position_seconds;
        if (saved?.speed_milli) { setSpeed(saved.speed_milli / 1000); speedRef.current = saved.speed_milli / 1000; }
      } catch { /* no saved position: start at the beginning */ }
    }
  }

  function handleLoadedMetadata() {
    const element = audioElementRef.current;
    if (!element) return;
    element.playbackRate = speedRef.current;
    if (resumeRef.current > 0) { element.currentTime = resumeRef.current; resumeRef.current = 0; }
  }

  async function changeSpeed(value) {
    const next = Number(value);
    setSpeed(next); speedRef.current = next;
    if (audioElementRef.current) audioElementRef.current.playbackRate = next;
    await savePosition();
  }

  async function playEpisode(feed, episode) {
    releaseBlob(); setAudioUrl("");
    await beginPlayback(episodeKey(feed, episode), true);
    setPlaying({ ...episode, show: feed.title, source: "podcast" });
  }

  async function playBlob(key, title, path, source) {
    setBusy(true); setNotice("");
    try {
      await beginPlayback(key, true);
      const blob = await coreBlobRequest(path);
      releaseBlob();
      audioUrlRef.current = URL.createObjectURL(blob);
      setAudioUrl(audioUrlRef.current);
      setPlaying({ id: key, title, source });
    } catch (error) { setNotice(error.message); }
    finally { setBusy(false); }
  }

  function playSong(item) {
    return playBlob(`music:${item.path}`, item.name.replace(/\.[a-z0-9]+$/i, ""), `/api/v1/library/bytes?shelf=music&path=${encodeURIComponent(item.path)}`, "music");
  }

  function playOwned(track) {
    const fileId = track.audio_ref.startsWith("vault/") ? track.audio_ref.slice("vault/".length) : "";
    if (!fileId) { setNotice("This track points to an outside source. Open it there."); return; }
    return playBlob(track.track_id, track.title, `/api/v1/files/${encodeURIComponent(fileId)}/content`, "vault");
  }

  async function saveShow(feed) {
    try {
      const saved = await coreRequest("/api/v1/harp/saved-shows", JSON_POST({ feed_id: feed.id, title: feed.title, author: feed.author || "", description: feed.description || "", image: feed.artwork || feed.image || null, feed_url: feed.url || "" }));
      setSavedShows(current => [saved, ...current.filter(item => item.feed_id !== saved.feed_id)]);
      setNotice("Show saved.");
    } catch (error) { setNotice(error.message); }
  }

  async function unsaveShow(feedId) {
    try {
      await coreRequest(`/api/v1/harp/saved-shows?feed_id=${encodeURIComponent(feedId)}`, { method: "DELETE" });
      setSavedShows(current => current.filter(item => item.feed_id !== feedId));
    } catch (error) { setNotice(error.message); }
  }

  async function downloadEpisode(feed, episode) {
    try {
      const record = await coreRequest("/api/v1/harp/downloads", JSON_POST({ episode_key: episodeKey(feed, episode), title: episode.title, enclosure_url: episode.enclosureUrl }));
      setDownloads(current => [record, ...current.filter(item => item.download_id !== record.download_id)]);
      setNotice("Downloading. It shows under Downloads.");
    } catch (error) { setNotice(error.message); }
  }

  async function createShow(event) {
    event.preventDefault();
    setBusy(true); setNotice("");
    try {
      const created = await coreRequest("/api/v1/harp/my-shows", JSON_POST({ title: showForm.title.trim(), description: showForm.description.trim(), author: showForm.author.trim(), language: showForm.language.trim() || "en", categories: showForm.categories.split(",").map(item => item.trim()).filter(Boolean), artwork_file_id: showForm.artwork_file_id || null }));
      setMyShows(current => [created, ...current]);
      setEpisodeForm(current => ({ ...current, show_id: created.show_id }));
      setShowForm({ title: "", description: "", author: "", language: "en", categories: "", artwork_file_id: "" });
      setNotice("Your show is made. Add its first episode below.");
    } catch (error) { setNotice(error.message); }
    finally { setBusy(false); }
  }

  async function addShowEpisode(event) {
    event.preventDefault();
    if (!episodeForm.show_id || !episodeForm.audio_file_id) return;
    setBusy(true); setNotice("");
    try {
      await coreRequest(`/api/v1/harp/my-shows/${encodeURIComponent(episodeForm.show_id)}/episodes`, JSON_POST({ title: episodeForm.title.trim(), description: "", audio_file_id: episodeForm.audio_file_id, duration_seconds: Number(episodeForm.duration_seconds) || 0 }));
      setEpisodeForm(current => ({ ...current, title: "", audio_file_id: "", duration_seconds: 0 }));
      setNotice("Episode added. Anyone following your show's feed gets it.");
    } catch (error) { setNotice(error.message); }
    finally { setBusy(false); }
  }

  async function addLibraryTrack(event) {
    event.preventDefault();
    const file = library.find(item => item.file_id === chosenFile);
    if (!file) return;
    setBusy(true); setNotice("");
    try {
      const created = await coreRequest("/api/v1/harp/tracks", JSON_POST({ title: trackTitle.trim() || file.file_name, audio_ref: `vault/${file.file_id}`, kind: "music", duration_seconds: Number(duration), value_block_id: valueBlockId || null }));
      setTracks(current => [created, ...current]); setTrackTitle(""); setValueBlockId(""); setNotice("Added to your tracks.");
    } catch (error) { setNotice(error.message); }
    finally { setBusy(false); }
  }

  async function enqueue(track) {
    try { const updated = await coreRequest("/api/v1/harp/queue", JSON_POST({ track_id: track.track_id })); setQueue(updated.tracks || []); setNotice(`${track.title} is up next.`); }
    catch (error) { setNotice(error.message); }
  }

  function feedAddress(show) {
    const origin = window.location.origin.startsWith("http") ? window.location.origin : "";
    return `${origin}/api/v1/harp/shows/${show.show_id}/feed.xml`;
  }

  async function copy(text) {
    try { await navigator.clipboard.writeText(text); setNotice("Copied."); } catch { setNotice(text); }
  }

  const online = manor.data.health?.status === "ok";
  const compatibleValueBlocks = valueBlocks.filter(block => block.content_id === `vault/${chosenFile}`);
  const crumbs = folder ? folder.split("/") : [];

  const musicTab = <>
    <section className="harp-section">
      <header className="harp-section__head"><h2><FiMusic /> On this computer</h2>
        {crumbs.length > 0 && <nav className="harp-crumbs" aria-label="Folder"><button type="button" onClick={() => loadSongs("")}>Music</button>{crumbs.map((part, i) => <button type="button" key={i} onClick={() => loadSongs(crumbs.slice(0, i + 1).join("/"))}>{part}</button>)}</nav>}
      </header>
      {songsError ? <p className="harp-quiet">{songsError}</p>
        : songs === null ? <p className="harp-quiet">Loading your music…</p>
        : songs.length === 0 ? <XuEmpty className="harp-empty" text={folder ? "This folder is empty." : "No music found yet. Put songs in your Music folder and they show here."} />
        : <ul className="harp-rows">{songs.map((item) => item.isFolder
          ? <li key={item.path}><button type="button" className="harp-row" onClick={() => loadSongs(item.path)}><span className="harp-row__icon"><FiFolder /></span><span className="harp-row__words"><strong>{item.name}</strong><small>{item.size} {item.size === 1 ? "item" : "items"}</small></span></button></li>
          : <li key={item.path}><div className={`harp-row${playing?.id === `music:${item.path}` ? " is-playing" : ""}`}>
              <button type="button" className="harp-row__icon" disabled={!item.playable || busy} onClick={() => playSong(item)} aria-label={`Play ${item.name}`}><FiPlay /></button>
              <span className="harp-row__words"><strong>{item.name.replace(/\.[a-z0-9]+$/i, "")}</strong><small>{item.playable ? (item.format || "").toUpperCase() : item.unplayableWords || "Cannot be played here"}</small></span>
              {item.playable ? <span className="harp-add">
                <button type="button" onClick={() => setAdding(adding === item.path ? null : item.path)} aria-label={`Add ${item.name} to a list`}>+ List</button>
                {adding === item.path ? <span className="harp-add__menu">{lists.map((l) => <button type="button" key={l.id} onClick={() => addTo(l, itemOfSong(item))}>{l.name}</button>)}<button type="button" onClick={() => newList(itemOfSong(item))}>New list…</button></span> : null}
              </span> : null}
            </div></li>)}</ul>}
      {songs && songs.some((i) => !i.isFolder && i.playable) ? <div className="harp-runbar">
        <button type="button" className="harp-primary" onClick={() => startRun(songs.filter((i) => !i.isFolder && i.playable).map(itemOfSong))}><FiPlay /> Play all</button>
        <button type="button" className={shuffle ? "on" : ""} aria-pressed={shuffle} onClick={() => setShuffle(!shuffle)}>Shuffle</button>
        <button type="button" onClick={() => setRepeat(repeat === "off" ? "all" : repeat === "all" ? "one" : "off")}>Repeat: {repeat === "off" ? "off" : repeat === "all" ? "all" : "one song"}</button>
      </div> : null}
      <p className="harp-quiet">Where your music lives: the songs in your Music folder, also listed in your <a href="#/library">Library</a>. The public shelf's sounds are on the Library page.</p>
    </section>
    <section className="harp-section">
      <header className="harp-section__head"><h2>Your lists</h2><button type="button" onClick={() => newList(null)}>+ New list</button></header>
      {lists.length === 0 ? <p className="harp-quiet">No lists yet. Press “+ List” beside a song to start one.</p> : null}
      {openList ? <div className="harp-list-open">
        <header><button type="button" onClick={() => setOpenList(null)}>← Lists</button><h3>{openList.name}</h3><small>{openList.items.length} songs</small>
          <button type="button" className="harp-primary" disabled={!openList.items.length} onClick={() => startRun(openList.items)}><FiPlay /> Play</button>
          <button type="button" onClick={() => { const n = window.prompt("Rename the list", openList.name); if (n) saveList({ ...openList, name: n }).then((l) => l && setOpenList(l)); }}>Rename</button>
          <button type="button" onClick={() => removeList(openList)}>Remove list</button></header>
        <ol className="harp-rows">{openList.items.map((it, i) => <li key={`${it.key}-${i}`}><div className="harp-row">
          <button type="button" className="harp-row__icon" onClick={() => startRun(openList.items, i)} aria-label={`Play ${it.title}`}><FiPlay /></button>
          <span className="harp-row__words"><strong>{it.title}</strong><small>{it.source === "music" ? "Your music" : it.source === "vault" ? "Your vault" : "Podcast"}</small></span>
          <span className="harp-add"><button type="button" onClick={() => dropFrom(openList, i)} aria-label={`Take ${it.title} off the list`}>Take off</button></span>
        </div></li>)}</ol>
      </div> : <ul className="harp-rows">{lists.map((l) => <li key={l.id}><button type="button" className="harp-row" onClick={() => setOpenList(l)}><span className="harp-row__icon"><FiMusic /></span><span className="harp-row__words"><strong>{l.name}</strong><small>{l.items.length} {l.items.length === 1 ? "song" : "songs"}</small></span></button></li>)}</ul>}
    </section>

    <section className="harp-section">
      <header className="harp-section__head"><h2><FiStar /> Your tracks</h2></header>
      <p className="harp-quiet">Harp adds track details and a queue on top.</p>
      {tracks.length ? <ul className="harp-rows">{tracks.map(track => <li key={track.track_id}><div className={`harp-row${playing?.id === track.track_id ? " is-playing" : ""}`}>
        <button type="button" className="harp-row__icon" disabled={busy} onClick={() => playOwned(track)} aria-label={`Play ${track.title}`}><FiPlay /></button>
        <span className="harp-row__words"><strong>{track.title}</strong><small>{minutes(track.duration_seconds) || track.kind}</small></span>
        <button type="button" className="harp-ghost" onClick={() => enqueue(track)}><FiList /> Queue</button>
      </div></li>)}</ul> : <p className="harp-quiet">No tracks yet. Add one from your files below.</p>}
      {!!queue.length && <div className="harp-queue"><strong>Up next</strong>{queue.map((track, index) => <span key={track.track_id}>{index + 1}. {track.title}</span>)}</div>}
      <details className="harp-details"><summary><FiPlus /> Add a track from your files</summary>
        {library.length ? <form className="harp-form" onSubmit={addLibraryTrack}>
          <select value={chosenFile} onChange={event => { setChosenFile(event.target.value); setValueBlockId(""); }} aria-label="Choose an audio file"><option value="">Choose an audio file</option>{library.map(file => <option key={file.file_id} value={file.file_id}>{file.file_name}</option>)}</select>
          <input value={trackTitle} onChange={event => setTrackTitle(event.target.value)} maxLength={256} placeholder="Title (optional)" aria-label="Track title" />
          <label>Length in seconds<input type="number" min="1" max="86400" value={duration} onChange={event => setDuration(event.target.value)} /></label>
          {compatibleValueBlocks.length > 0 && <label>Creator terms<select value={valueBlockId} onChange={event => setValueBlockId(event.target.value)}><option value="">None</option>{compatibleValueBlocks.map(block => <option key={block.block_id} value={block.block_id}>{block.visibility} · {block.block_id.slice(0, 8)}</option>)}</select></label>}
          <button className="harp-solid" disabled={!chosenFile || busy}>Add track</button>
        </form> : <p className="harp-quiet">No audio in your files yet. Add an audio file in Files, then come back.</p>}
      </details>
    </section>
  </>;

  const showGrid = (list, savedView) => <div className="harp-grid">{list.map(feed => {
    const art = feed.artwork || feed.image;
    return <button type="button" key={feed.id || feed.feed_id} className={`harp-tile${selected?.id === (feed.id || feed.feed_id) ? " is-selected" : ""}`}
      onClick={() => openFeed(savedView ? { id: feed.feed_id, title: feed.title, author: feed.author, description: feed.description, artwork: feed.image, image: feed.image, url: feed.feed_url } : feed)}>
      {art ? <img src={art} alt="" loading="lazy" /> : <span className="harp-tile__blank"><FiMic /></span>}
      <strong>{feed.title}</strong><small>{feed.author || "Independent show"}</small>
    </button>;
  })}</div>;

  const podcastsTab = <>
    <form className="harp-search" onSubmit={search}><FiSearch aria-hidden="true" /><input value={term} onChange={event => setTerm(event.target.value)} maxLength={160} placeholder="Search every podcast" aria-label="Search podcasts" required /><button disabled={busy}>{busy ? "Searching…" : "Search"}</button></form>
    {selected ? <section className="harp-section harp-show">
      <header className="harp-show__head">
        {(selected.artwork || selected.image) && <img src={selected.artwork || selected.image} alt="" />}
        <div><button type="button" className="harp-ghost" onClick={() => setSelected(null)}>Back</button><h2>{selected.title}</h2><p className="harp-quiet">{selected.author || "Independent show"}</p>
          <div className="harp-actions">{savedShows.some(item => item.feed_id === selected.id)
            ? <button type="button" className="harp-ghost" onClick={() => unsaveShow(selected.id)}>Saved. Remove from your library</button>
            : <button type="button" className="harp-solid" onClick={() => saveShow(selected)}><FiStar /> Save show</button>}
            {selected.url && <button type="button" className="harp-ghost" onClick={() => shareToPlaza({ kind: "track", url: selected.url, title: selected.title, image: selected.artwork || selected.image || "", note: selected.author || "" })}><FiShare2 /> Share to Plaza</button>}
          </div></div>
      </header>
      {episodes.length ? <ul className="harp-rows">{episodes.map(episode => {
        const audio = /^https:\/\//i.test(episode.enclosureUrl) ? episode.enclosureUrl : "";
        return <li key={episode.id}><div className={`harp-row harp-row--tall${playing?.id === episode.id ? " is-playing" : ""}`}>
          <button type="button" className="harp-row__icon" disabled={!audio} onClick={() => playEpisode(selected, episode)} aria-label={`Play ${episode.title}`}><FiPlay /></button>
          <span className="harp-row__words"><strong>{episode.title}</strong>
            <small>{episode.datePublished ? new Date(episode.datePublished * 1000).toLocaleDateString() : ""}{episode.duration ? ` · ${minutes(episode.duration)}` : ""}</small>
            {episode.description && <p>{cleanText(episode.description).slice(0, 220)}</p>}
            {episode.value?.destinations?.length > 0 && <details className="harp-value"><summary>Who this creator asks tips to go to</summary>{episode.value.destinations.map((recipient, index) => <small key={`${episode.id}-value-${index}`}>{recipient.name || recipient.type || "Recipient"}{recipient.split != null ? ` · ${recipient.split}%` : ""}</small>)}<small>Tipping from Harp is not switched on yet.</small></details>}
          </span>
          {audio && <button type="button" className="harp-ghost" onClick={() => downloadEpisode(selected, episode)} aria-label={`Download ${episode.title}`}><FiDownload /></button>}
        </div></li>;
      })}</ul> : <XuEmpty className="harp-empty" text="Loading episodes…" />}
    </section> : <>
      {searched && <section className="harp-section"><header className="harp-section__head"><h2>Shows {feeds.length > 0 && <small>{feeds.length} found</small>}</h2></header>
        {feeds.length ? showGrid(feeds, false) : <p className="harp-quiet">{busy ? "Searching…" : "Nothing found. Try other words."}</p>}</section>}
      <section className="harp-section"><header className="harp-section__head"><h2><FiStar /> Your shows</h2></header>
        {savedShows.length ? showGrid(savedShows, true) : <XuEmpty className="harp-empty" text="Search to discover shows from Podcast Index." />}</section>
      {!!downloads.length && <section className="harp-section"><header className="harp-section__head"><h2><FiDownload /> Downloads</h2></header>
        <ul className="harp-rows">{downloads.map(record => <li key={record.download_id}><div className="harp-row"><span className="harp-row__icon"><FiDownload /></span><span className="harp-row__words"><strong>{record.title}</strong><small>{record.state}{record.bytes_total ? ` · ${Math.min(100, Math.round((record.bytes_downloaded / record.bytes_total) * 100))}%` : ""}{record.error ? ` · ${record.error}` : ""}</small></span></div></li>)}</ul></section>}
    </>}
  </>;

  const makeTab = <>
    <section className="harp-section"><header className="harp-section__head"><h2><FiMic /> Your own show</h2></header>
      <p className="harp-quiet">Make a podcast or an album here. Harp gives it a public feed that any podcast app can follow, and you can share it to the Plaza.</p>
      {myShows.length > 0 && <ul className="harp-rows">{myShows.map(show => <li key={show.show_id}><div className="harp-row harp-row--tall">
        <span className="harp-row__icon"><FiMic /></span>
        <span className="harp-row__words"><strong>{show.title}</strong><small>{show.author}</small>
          <span className="harp-actions">
            <button type="button" className="harp-ghost" onClick={() => copy(feedAddress(show))}><FiCopy /> Copy feed address</button>
            <button type="button" className="harp-ghost" onClick={() => shareToPlaza({ kind: "track", url: feedAddress(show), title: show.title, note: show.author || "" })}><FiShare2 /> Share to Plaza</button>
          </span>
          <ThreadComments surface="harp" first={show.show_id} />
        </span>
      </div></li>)}</ul>}
      <details className="harp-details" open={!myShows.length}><summary><FiPlus /> Make a new show</summary>
        <form className="harp-form" onSubmit={createShow}>
          <input value={showForm.title} onChange={event => setShowForm(current => ({ ...current, title: event.target.value }))} maxLength={256} placeholder="Show name" aria-label="Show title" required />
          <input value={showForm.author} onChange={event => setShowForm(current => ({ ...current, author: event.target.value }))} maxLength={256} placeholder="Your name as the maker" aria-label="Show author" required />
          <textarea value={showForm.description} onChange={event => setShowForm(current => ({ ...current, description: event.target.value }))} maxLength={4000} placeholder="What is it about?" aria-label="Show description" rows={3} required />
          <input value={showForm.categories} onChange={event => setShowForm(current => ({ ...current, categories: event.target.value }))} placeholder="Kinds, with commas (Music, Comedy...)" aria-label="Show categories" />
          <label>Language<input value={showForm.language} onChange={event => setShowForm(current => ({ ...current, language: event.target.value }))} maxLength={35} aria-label="Show language" /></label>
          {images.length > 0 && <label>Cover picture<select value={showForm.artwork_file_id} onChange={event => setShowForm(current => ({ ...current, artwork_file_id: event.target.value }))} aria-label="Show artwork"><option value="">None</option>{images.map(file => <option key={file.file_id} value={file.file_id}>{file.file_name}</option>)}</select></label>}
          <button className="harp-solid" disabled={busy}>Make the show</button>
        </form>
      </details>
      {myShows.length > 0 && <details className="harp-details"><summary><FiPlus /> Add an episode or song</summary>
        <form className="harp-form" onSubmit={addShowEpisode}>
          <select value={episodeForm.show_id} onChange={event => setEpisodeForm(current => ({ ...current, show_id: event.target.value }))} aria-label="Choose your show"><option value="">Which show</option>{myShows.map(show => <option key={show.show_id} value={show.show_id}>{show.title}</option>)}</select>
          <select value={episodeForm.audio_file_id} onChange={event => setEpisodeForm(current => ({ ...current, audio_file_id: event.target.value }))} aria-label="Choose episode audio"><option value="">Choose the audio from your files</option>{library.map(file => <option key={file.file_id} value={file.file_id}>{file.file_name}</option>)}</select>
          <input value={episodeForm.title} onChange={event => setEpisodeForm(current => ({ ...current, title: event.target.value }))} maxLength={256} placeholder="Title" aria-label="Episode title" required />
          <label>Length in seconds<input type="number" min="0" max="86400" value={episodeForm.duration_seconds} onChange={event => setEpisodeForm(current => ({ ...current, duration_seconds: event.target.value }))} /></label>
          <button className="harp-solid" disabled={!episodeForm.show_id || !episodeForm.audio_file_id || busy}>Add it</button>
        </form>
      </details>}
    </section>
    {bank && <p className="harp-tip">{bank.state === "set" ? tipLineView(bank.address).text : <a href="/treasury">{tipLineView(null).text}</a>}</p>}
  </>;

  return <MacksieShell activeWard="harp" className={`harp-page${playing ? " harp-page--playing" : ""}`} identity={manor.data.identity} nodeName={manor.data.identity?.node_name || manor.data.device?.device_name} online={online} peerCount={Array.isArray(manor.data.mesh) ? manor.data.mesh.length : 0} onRefresh={manor.refresh} title="Harp">
    <header className="harp-heading"><div><h1>Harp</h1><p>Your music, every podcast, and the shows you make.</p></div>
      <div className="harp-switch" role="tablist" aria-label="Harp">
        {[["music", "Your music", FiMusic], ["podcasts", "Podcasts", FiHeadphones], ["make", "Make", FiMic], ["live", "Live", FiRadio]].map(([id, word, Icon]) =>
          <button key={id} type="button" role="tab" aria-selected={tab === id} className={tab === id ? "on" : ""} onClick={() => setTab(id)}><Icon /> {word}</button>)}
      </div>
    </header>
    {notice && <div className="harp-notice" role="status"><FiAlertTriangle />{notice}<button type="button" className="harp-ghost" onClick={() => setNotice("")}>OK</button></div>}
    {tab === "music" ? musicTab : tab === "podcasts" ? podcastsTab : tab === "live" ? <LivePicker app="harp" /> : makeTab}
    <footer className="harp-boundary">Podcast search comes from Podcast Index. Shows belong to the people who make them.</footer>
    {playing && <aside className="harp-player"><div><small>NOW PLAYING · {playing.source === "podcast" ? (playing.show || "PODCAST").toUpperCase() : "YOUR MUSIC"}</small><strong>{playing.title}</strong></div>{playing.source === "podcast" ? <audio ref={audioElementRef} key={playing.id} controls autoPlay src={playing.enclosureUrl} onLoadedMetadata={handleLoadedMetadata} onPause={savePosition} onEnded={savePosition} onError={() => setNotice("This show's audio could not be played here. Its server may be offline.")} /> : <audio ref={audioElementRef} key={audioUrl} controls autoPlay src={audioUrl} onLoadedMetadata={handleLoadedMetadata} onPause={savePosition} onEnded={songEnded} onError={() => setNotice("This file could not be played here.")} />}{run.at >= 0 && playing.source !== "podcast" ? <span className="harp-steps"><button type="button" onClick={() => step(-1)} aria-label="Previous song">⏮</button><small>{run.at + 1} of {run.items.length}</small><button type="button" onClick={() => step(1)} aria-label="Next song">⏭</button></span> : null}<label>Speed<select value={speed} onChange={event => changeSpeed(event.target.value)} aria-label="Playback speed"><option value={0.75}>0.75×</option><option value={1}>1×</option><option value={1.25}>1.25×</option><option value={1.5}>1.5×</option><option value={2}>2×</option></select></label><button onClick={async () => { await savePosition(); setPlaying(null); setAudioUrl(""); releaseBlob(); }}>Close</button></aside>}
  </MacksieShell>;
}
