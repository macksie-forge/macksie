import { useEffect, useRef, useState } from "react";
import { FiAlertTriangle, FiHeadphones, FiPlay, FiSearch } from "react-icons/fi";
import { coreBlobRequest, coreRequest } from "../api/coreClient";
import { fetchBank, tipLineView } from "../api/bank";
import MacksieShell from "../components/MacksieShell";
import { useManorState } from "../hooks/useManorState";
import ThreadComments from "../components/ThreadComments";
import "../styles/HarpPage.css";
import XuEmpty from "../components/XuEmpty";

export default function HarpPage() {
  const manor = useManorState();
  const [term, setTerm] = useState("");
  const [feeds, setFeeds] = useState([]);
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

  useEffect(() => { let live = true; fetchBank().then((view) => { if (live) setBank(view); }).catch(() => {}); return () => { live = false; }; }, []);
  useEffect(() => {
    document.title = "Harp — Macksie";
    Promise.all([coreRequest("/api/v1/files"), coreRequest("/api/v1/harp/tracks"), coreRequest("/api/v1/harp/queue")])
      .then(([files, ownedTracks, currentQueue]) => {
        setLibrary(files.filter(file => file.visibility === "private" && file.content_type?.startsWith("audio/")));
        setTracks(ownedTracks);
        setQueue(currentQueue.tracks || []);
      })
      .catch(error => setNotice(error.message));
    coreRequest("/api/v1/treasury/blocks").then(setValueBlocks).catch(() => setValueBlocks([]));
    coreRequest("/api/v1/harp/saved-shows").then(setSavedShows).catch(() => setSavedShows([]));
    coreRequest("/api/v1/harp/downloads").then(setDownloads).catch(() => setDownloads([]));
    coreRequest("/api/v1/harp/my-shows").then(setMyShows).catch(() => setMyShows([]));
    coreRequest("/api/v1/files").then(files => setImages(files.filter(file => file.visibility === "private" && file.content_type?.startsWith("image/")))).catch(() => setImages([]));
    coreRequest("/api/v1/harp/playback").then(all => { const withSpeed = Array.isArray(all) ? all.find(item => item.speed_milli) : null; if (withSpeed) { setSpeed(withSpeed.speed_milli / 1000); speedRef.current = withSpeed.speed_milli / 1000; } }).catch(() => {});
    return () => { if (audioUrlRef.current) URL.revokeObjectURL(audioUrlRef.current); };
  }, []);

  async function search(event) {
    event.preventDefault();
    if (audioUrlRef.current) URL.revokeObjectURL(audioUrlRef.current);
    audioUrlRef.current = "";
    setBusy(true); setNotice(""); setSelected(null); setEpisodes([]);
    try { setFeeds(await coreRequest(`/api/v1/harp/discover?q=${encodeURIComponent(term.trim())}`)); }
    catch (error) { setNotice(error.message); }
    finally { setBusy(false); }
  }

  async function openFeed(feed) {
    if (audioUrlRef.current) URL.revokeObjectURL(audioUrlRef.current);
    audioUrlRef.current = "";
    setSelected(feed); setEpisodes([]); setPlaying(null); setNotice(""); setAudioUrl("");
    try { setEpisodes(await coreRequest(`/api/v1/harp/episodes?feed_id=${encodeURIComponent(feed.id)}`)); }
    catch (error) { setNotice(error.message); }
  }

  function episodeKey(feed, episode) { return `pi:${feed.id}:${episode.id}`; }

  async function savePosition() {
    const element = audioElementRef.current;
    const key = playingKeyRef.current;
    if (!element || !key) return;
    try {
      await coreRequest("/api/v1/harp/playback", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ episode_key: key, position_seconds: Math.floor(element.currentTime || 0), duration_seconds: Math.floor(element.duration || 0), finished: element.ended === true, speed_milli: Math.round(speedRef.current * 1000) }) });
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

  async function saveShow(feed) {
    try {
      const saved = await coreRequest("/api/v1/harp/saved-shows", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ feed_id: feed.id, title: feed.title, author: feed.author || "", description: feed.description || "", image: feed.artwork || feed.image || null, feed_url: feed.url || "" }) });
      setSavedShows(current => [saved, ...current.filter(item => item.feed_id !== saved.feed_id)]);
      setNotice("Show saved to your Harp library.");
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
      const record = await coreRequest("/api/v1/harp/downloads", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ episode_key: episodeKey(feed, episode), title: episode.title, enclosure_url: episode.enclosureUrl }) });
      setDownloads(current => [record, ...current.filter(item => item.download_id !== record.download_id)]);
      setNotice("Download started. Progress shows in your downloads below.");
    } catch (error) { setNotice(error.message); }
  }

  async function createShow(event) {
    event.preventDefault();
    setBusy(true); setNotice("");
    try {
      const created = await coreRequest("/api/v1/harp/my-shows", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ title: showForm.title.trim(), description: showForm.description.trim(), author: showForm.author.trim(), language: showForm.language.trim() || "en", categories: showForm.categories.split(",").map(item => item.trim()).filter(Boolean), artwork_file_id: showForm.artwork_file_id || null }) });
      setMyShows(current => [created, ...current]);
      setEpisodeForm(current => ({ ...current, show_id: created.show_id }));
      setShowForm({ title: "", description: "", author: "", language: "en", categories: "", artwork_file_id: "" });
      setNotice("Your show is created. Add an episode below, then share its feed address.");
    } catch (error) { setNotice(error.message); }
    finally { setBusy(false); }
  }

  async function addShowEpisode(event) {
    event.preventDefault();
    if (!episodeForm.show_id || !episodeForm.audio_file_id) return;
    setBusy(true); setNotice("");
    try {
      await coreRequest(`/api/v1/harp/my-shows/${encodeURIComponent(episodeForm.show_id)}/episodes`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ title: episodeForm.title.trim(), description: "", audio_file_id: episodeForm.audio_file_id, duration_seconds: Number(episodeForm.duration_seconds) || 0 }) });
      setEpisodeForm(current => ({ ...current, title: "", audio_file_id: "", duration_seconds: 0 }));
      setNotice("Episode added. It is in your show's feed now.");
    } catch (error) { setNotice(error.message); }
    finally { setBusy(false); }
  }

  async function addLibraryTrack(event) {
    event.preventDefault();
    const file = library.find(item => item.file_id === chosenFile);
    if (!file) return;
    setBusy(true); setNotice("");
    try {
      const created = await coreRequest("/api/v1/harp/tracks", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ title: trackTitle.trim() || file.file_name, audio_ref: `vault/${file.file_id}`, kind: "music", duration_seconds: Number(duration), value_block_id: valueBlockId || null }) });
      setTracks(current => [created, ...current]); setTrackTitle(""); setValueBlockId(""); setNotice("Added to your private Harp library.");
    } catch (error) { setNotice(error.message); }
    finally { setBusy(false); }
  }

  async function playOwned(track) {
    const fileId = track.audio_ref.startsWith("vault/") ? track.audio_ref.slice("vault/".length) : "";
    if (!fileId) { setNotice("This track points to an external source. Open it from its original source."); return; }
    setBusy(true); setNotice("");
    try {
      await beginPlayback(track.track_id, true);
      const blob = await coreBlobRequest(`/api/v1/files/${encodeURIComponent(fileId)}/content`);
      setPlaying({ id: track.track_id, title: track.title, source: "vault" });
      if (audioUrlRef.current) URL.revokeObjectURL(audioUrlRef.current);
      audioUrlRef.current = URL.createObjectURL(blob);
      setAudioUrl(audioUrlRef.current);
    } catch (error) { setNotice(error.message); }
    finally { setBusy(false); }
  }

  async function enqueue(track) {
    try { const updated = await coreRequest("/api/v1/harp/queue", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ track_id: track.track_id }) }); setQueue(updated.tracks || []); }
    catch (error) { setNotice(error.message); }
  }

  const online = manor.data.health?.status === "ok";
  const compatibleValueBlocks = valueBlocks.filter(block => block.content_id === `vault/${chosenFile}`);
  return <MacksieShell activeWard="harp" className="harp-page" identity={manor.data.identity} nodeName={manor.data.identity?.node_name || manor.data.device?.device_name} online={online} peerCount={Array.isArray(manor.data.mesh) ? manor.data.mesh.length : 0} onRefresh={manor.refresh} title="Harp">
    <header className="harp-heading"><div><span>LISTEN ON YOUR TERMS</span><h1>Harp</h1><p>Find independent shows, listen in your browser, and follow the work you love.</p></div><FiHeadphones aria-hidden="true" /></header>
    <form className="harp-search" onSubmit={search}><FiSearch aria-hidden="true"/><input value={term} onChange={event => setTerm(event.target.value)} maxLength={160} placeholder="Search podcasts" aria-label="Search podcasts" required/><button disabled={busy}>{busy ? "Searching…" : "Discover"}</button></form>
    {notice && <div className="harp-notice"><FiAlertTriangle/>{notice}</div>}
    <div className="harp-layout">
      <section className="harp-results"><h2>Shows {feeds.length > 0 && <small>{feeds.length} results</small>}</h2>{feeds.length ? feeds.map(feed => <button className={`harp-feed ${selected?.id === feed.id ? "is-selected" : ""}`} key={feed.id} onClick={() => openFeed(feed)}>
        {(feed.artwork || feed.image) && <img src={feed.artwork || feed.image} alt="" loading="lazy"/>}<span><strong>{feed.title}</strong><small>{feed.author || "Independent show"} · {feed.episodeCount} episodes</small></span><FiPlay aria-hidden="true"/>
      </button>) : <XuEmpty className="harp-empty" text="Search to discover shows from Podcast Index." />}</section>
      <section className="harp-episodes"><h2>{selected ? selected.title : "Episodes"}</h2>{selected && (savedShows.some(item => item.feed_id === selected.id)
        ? <button onClick={() => unsaveShow(selected.id)}>Saved — remove from your library</button>
        : <button onClick={() => saveShow(selected)}>Save show to your library</button>)}{episodes.length ? episodes.map(episode => {
        const audioUrl = /^https:\/\//i.test(episode.enclosureUrl) ? episode.enclosureUrl : "";
        return <article className="harp-episode" key={episode.id}><div><strong>{episode.title}</strong><small>{episode.datePublished ? new Date(episode.datePublished * 1000).toLocaleDateString() : "Date unavailable"}{episode.duration ? ` · ${Math.round(episode.duration / 60)} min` : ""}</small>{episode.description && <p>{episode.description.replace(/<[^>]*>/g, " ").replace(/\s+/g, " ").slice(0, 260)}</p>}{episode.value?.destinations?.length > 0 && <details className="harp-value"><summary>Creator value recipients · informational</summary>{episode.value.destinations.map((recipient, index) => <small key={`${episode.id}-value-${index}`}>{recipient.name || recipient.type || "Recipient"}{recipient.split != null ? ` · ${recipient.split}% split` : ""}{recipient.address ? ` · ${recipient.address}` : ""}</small>)}<small>Payments are not enabled in Harp yet. Never send a payment without confirming recipient and amount in your wallet.</small></details>}</div><span><button disabled={!audioUrl} onClick={async () => { if (audioUrlRef.current) URL.revokeObjectURL(audioUrlRef.current); audioUrlRef.current = ""; setAudioUrl(""); await beginPlayback(episodeKey(selected, episode), true); setPlaying({ ...episode, source: "podcast" }); }} aria-label={`Play ${episode.title}`}><FiPlay/></button>{audioUrl && <button onClick={() => downloadEpisode(selected, episode)}>Download</button>}</span></article>;
      }) : <XuEmpty className="harp-empty" text={selected ? "Loading episodes…" : "Choose a show to see its latest episodes."} />}</section>
    </div>
    <section className="harp-library"><div><span>YOUR CORE · PRIVATE BY DEFAULT</span><h2>Your music library</h2><p>Audio files stay in your Vault. Harp adds signed track details and a private listening queue.</p><p>Where your music lives: music you keep on this computer is listed in your <a href="#/library">Library</a>. Harp adds signed track details and a queue on top — it is not a feed from the Library. The public shelf's sounds are on the Library page.</p></div>
      {library.length ? <form className="harp-add-track" onSubmit={addLibraryTrack}><select value={chosenFile} onChange={event => { setChosenFile(event.target.value); setValueBlockId(""); }} aria-label="Choose an audio file"><option value="">Choose an audio file in Vault</option>{library.map(file => <option key={file.file_id} value={file.file_id}>{file.file_name}</option>)}</select><input value={trackTitle} onChange={event => setTrackTitle(event.target.value)} maxLength={256} placeholder="Track title (optional)" aria-label="Track title"/><label>Duration (seconds)<input type="number" min="1" max="86400" value={duration} onChange={event => setDuration(event.target.value)}/></label><label>Creator terms<select value={valueBlockId} onChange={event => setValueBlockId(event.target.value)}><option value="">No value block</option>{compatibleValueBlocks.map(block => <option key={block.block_id} value={block.block_id}>{block.visibility} · {block.block_id.slice(0, 8)}…</option>)}</select></label><button disabled={!chosenFile || busy}>Add to Harp</button><small className="harp-value-help">To attach creator splits, create a Treasury value block for content ID <code>vault/{chosenFile || "<file-id>"}</code>. The block records terms only; payments are not connected.</small></form> : <XuEmpty className="harp-empty" text="No audio files found in this computer's Vault yet. Add an audio file in Vault, then return here." />}
      <div className="harp-owned-tracks">{tracks.map(track => <article key={track.track_id}><span><strong>{track.title}</strong><small>{track.kind} · {Math.floor(track.duration_seconds / 60)} min · signed on this computer</small></span><button onClick={() => playOwned(track)} disabled={busy}>Play</button><button onClick={() => enqueue(track)}>Queue</button></article>)}</div>
      {!!queue.length && <div className="harp-queue"><strong>Up next</strong>{queue.map((track, index) => <span key={track.track_id}>{index + 1}. {track.title}</span>)}</div>}
    </section>
    {playing && <aside className="harp-player"><div><small>NOW PLAYING · {playing.source === "podcast" ? "PODCAST" : "YOUR LIBRARY"}</small><strong>{playing.title}</strong></div>{playing.source === "vault" ? <audio ref={audioElementRef} key={audioUrl} controls autoPlay src={audioUrl} onLoadedMetadata={handleLoadedMetadata} onPause={savePosition} onEnded={savePosition} onError={() => setNotice("This Vault file could not be played by the browser.")}/> : <audio ref={audioElementRef} key={playing.id} controls autoPlay src={playing.enclosureUrl} onLoadedMetadata={handleLoadedMetadata} onPause={savePosition} onEnded={savePosition} onError={() => setNotice("This publisher's audio could not be played here. The feed may be offline or block browser playback.")}/>}<label>Speed<select value={speed} onChange={event => changeSpeed(event.target.value)} aria-label="Playback speed"><option value={0.75}>0.75×</option><option value={1}>1×</option><option value={1.25}>1.25×</option><option value={1.5}>1.5×</option><option value={2}>2×</option></select></label><button onClick={async () => { await savePosition(); setPlaying(null); setAudioUrl(""); if (audioUrlRef.current) URL.revokeObjectURL(audioUrlRef.current); audioUrlRef.current = ""; }}>Close</button></aside>}
    {!!savedShows.length && <section className="harp-library"><div><span>YOUR PODCAST LIBRARY</span><h2>Saved shows</h2></div><div className="harp-owned-tracks">{savedShows.map(show => <article key={show.feed_id}><span><strong>{show.title}</strong><small>{show.author || "Independent show"}</small></span><button onClick={() => openFeed({ id: show.feed_id, title: show.title, author: show.author, description: show.description, artwork: show.image, image: show.image, url: show.feed_url })}>Episodes</button><button onClick={() => unsaveShow(show.feed_id)}>Remove</button></article>)}</div></section>}
    {!!downloads.length && <section className="harp-library"><div><span>ON THIS CORE</span><h2>Downloads</h2></div><div className="harp-owned-tracks">{downloads.map(record => <article key={record.download_id}><span><strong>{record.title}</strong><small>{record.state}{record.bytes_total ? ` · ${Math.min(100, Math.round((record.bytes_downloaded / record.bytes_total) * 100))}%` : ""}{record.error ? ` · ${record.error}` : ""}</small></span></article>)}</div></section>}
    <section className="harp-library"><div><span>YOUR OWN SHOW</span><h2>Create a podcast</h2><p>Make a show here, add episodes from audio in your Vault, and Harp hosts its feed from this Core. Share the feed address with any podcast app.</p></div>
      <form className="harp-add-track" onSubmit={createShow}><input value={showForm.title} onChange={event => setShowForm(current => ({ ...current, title: event.target.value }))} maxLength={256} placeholder="Show title" aria-label="Show title" required/><input value={showForm.author} onChange={event => setShowForm(current => ({ ...current, author: event.target.value }))} maxLength={256} placeholder="Author" aria-label="Show author" required/><input value={showForm.description} onChange={event => setShowForm(current => ({ ...current, description: event.target.value }))} maxLength={4000} placeholder="What is the show about?" aria-label="Show description" required/><input value={showForm.language} onChange={event => setShowForm(current => ({ ...current, language: event.target.value }))} maxLength={35} placeholder="Language (en)" aria-label="Show language"/><input value={showForm.categories} onChange={event => setShowForm(current => ({ ...current, categories: event.target.value }))} placeholder="Categories, comma separated" aria-label="Show categories"/><label>Artwork<select value={showForm.artwork_file_id} onChange={event => setShowForm(current => ({ ...current, artwork_file_id: event.target.value }))} aria-label="Show artwork"><option value="">No artwork</option>{images.map(file => <option key={file.file_id} value={file.file_id}>{file.file_name}</option>)}</select></label><button disabled={busy}>Create show</button></form>
      {!!myShows.length && <div className="harp-owned-tracks">{myShows.map(show => <article key={show.show_id}><span><strong>{show.title}</strong><small>Feed: /api/v1/harp/shows/{show.show_id}/feed.xml</small></span><ThreadComments surface="harp" first={show.show_id} /></article>)}</div>}
      {!!myShows.length && <form className="harp-add-track" onSubmit={addShowEpisode}><select value={episodeForm.show_id} onChange={event => setEpisodeForm(current => ({ ...current, show_id: event.target.value }))} aria-label="Choose your show"><option value="">Choose your show</option>{myShows.map(show => <option key={show.show_id} value={show.show_id}>{show.title}</option>)}</select><select value={episodeForm.audio_file_id} onChange={event => setEpisodeForm(current => ({ ...current, audio_file_id: event.target.value }))} aria-label="Choose episode audio"><option value="">Choose an audio file in Vault</option>{library.map(file => <option key={file.file_id} value={file.file_id}>{file.file_name}</option>)}</select><input value={episodeForm.title} onChange={event => setEpisodeForm(current => ({ ...current, title: event.target.value }))} maxLength={256} placeholder="Episode title" aria-label="Episode title" required/><label>Duration (seconds)<input type="number" min="0" max="86400" value={episodeForm.duration_seconds} onChange={event => setEpisodeForm(current => ({ ...current, duration_seconds: event.target.value }))}/></label><button disabled={!episodeForm.show_id || !episodeForm.audio_file_id || busy}>Add episode</button></form>}
    </section>
    {bank && <p className="harp-tip">{bank.state === "set" ? tipLineView(bank.address).text : <a href="/treasury">{tipLineView(null).text}</a>}</p>}
    <footer className="harp-boundary">Podcast discovery is provided by Podcast Index. Shows and audio belong to their publishers; availability and browser playback depend on each publisher's feed and server. Paid listening is not connected yet; tips go through the Bank, above.</footer>
  </MacksieShell>;
}
