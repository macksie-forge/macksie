import { useEffect, useRef, useState } from "react";
import { FiAlertTriangle, FiHeadphones, FiPlay, FiSearch } from "react-icons/fi";
import { coreBlobRequest, coreRequest } from "../api/coreClient";
import MacksieShell from "../components/MacksieShell";
import { useManorState } from "../hooks/useManorState";
import "../styles/HarpPage.css";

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
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState("");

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
      </button>) : <p className="harp-empty">Search to discover shows from Podcast Index.</p>}</section>
      <section className="harp-episodes"><h2>{selected ? selected.title : "Episodes"}</h2>{episodes.length ? episodes.map(episode => {
        const audioUrl = /^https:\/\//i.test(episode.enclosureUrl) ? episode.enclosureUrl : "";
        return <article className="harp-episode" key={episode.id}><div><strong>{episode.title}</strong><small>{episode.datePublished ? new Date(episode.datePublished * 1000).toLocaleDateString() : "Date unavailable"}{episode.duration ? ` · ${Math.round(episode.duration / 60)} min` : ""}</small>{episode.description && <p>{episode.description.replace(/<[^>]*>/g, " ").replace(/\s+/g, " ").slice(0, 260)}</p>}{episode.value?.destinations?.length > 0 && <details className="harp-value"><summary>Creator value recipients · informational</summary>{episode.value.destinations.map((recipient, index) => <small key={`${episode.id}-value-${index}`}>{recipient.name || recipient.type || "Recipient"}{recipient.split != null ? ` · ${recipient.split}% split` : ""}{recipient.address ? ` · ${recipient.address}` : ""}</small>)}<small>Payments are not enabled in Harp yet. Never send a payment without confirming recipient and amount in your wallet.</small></details>}</div><button disabled={!audioUrl} onClick={() => { if (audioUrlRef.current) URL.revokeObjectURL(audioUrlRef.current); audioUrlRef.current = ""; setAudioUrl(""); setPlaying({ ...episode, source: "podcast" }); }} aria-label={`Play ${episode.title}`}><FiPlay/></button></article>;
      }) : <p className="harp-empty">{selected ? "Loading episodes…" : "Choose a show to see its latest episodes."}</p>}</section>
    </div>
    <section className="harp-library"><div><span>YOUR CORE · PRIVATE BY DEFAULT</span><h2>Your music library</h2><p>Audio files stay in your Vault. Harp adds signed track details and a private listening queue.</p></div>
      {library.length ? <form className="harp-add-track" onSubmit={addLibraryTrack}><select value={chosenFile} onChange={event => { setChosenFile(event.target.value); setValueBlockId(""); }} aria-label="Choose an audio file"><option value="">Choose an audio file in Vault</option>{library.map(file => <option key={file.file_id} value={file.file_id}>{file.file_name}</option>)}</select><input value={trackTitle} onChange={event => setTrackTitle(event.target.value)} maxLength={256} placeholder="Track title (optional)" aria-label="Track title"/><label>Duration (seconds)<input type="number" min="1" max="86400" value={duration} onChange={event => setDuration(event.target.value)}/></label><label>Creator terms<select value={valueBlockId} onChange={event => setValueBlockId(event.target.value)}><option value="">No value block</option>{compatibleValueBlocks.map(block => <option key={block.block_id} value={block.block_id}>{block.visibility} · {block.block_id.slice(0, 8)}…</option>)}</select></label><button disabled={!chosenFile || busy}>Add to Harp</button><small className="harp-value-help">To attach creator splits, create a Treasury value block for content ID <code>vault/{chosenFile || "<file-id>"}</code>. The block records terms only; payments are not connected.</small></form> : <p className="harp-empty">No audio files found in this Core's Vault yet. Add an audio file in Vault, then return here.</p>}
      <div className="harp-owned-tracks">{tracks.map(track => <article key={track.track_id}><span><strong>{track.title}</strong><small>{track.kind} · {Math.floor(track.duration_seconds / 60)} min · signed on this Core</small></span><button onClick={() => playOwned(track)} disabled={busy}>Play</button><button onClick={() => enqueue(track)}>Queue</button></article>)}</div>
      {!!queue.length && <div className="harp-queue"><strong>Up next</strong>{queue.map((track, index) => <span key={track.track_id}>{index + 1}. {track.title}</span>)}</div>}
    </section>
    {playing && <aside className="harp-player"><div><small>NOW PLAYING · {playing.source === "podcast" ? "PODCAST" : "YOUR LIBRARY"}</small><strong>{playing.title}</strong></div>{playing.source === "vault" ? <audio key={audioUrl} controls autoPlay src={audioUrl} onError={() => setNotice("This Vault file could not be played by the browser.")}/> : <audio key={playing.id} controls autoPlay src={playing.enclosureUrl} onError={() => setNotice("This publisher's audio could not be played here. The feed may be offline or block browser playback.")}/>}<button onClick={() => { setPlaying(null); setAudioUrl(""); if (audioUrlRef.current) URL.revokeObjectURL(audioUrlRef.current); audioUrlRef.current = ""; }}>Close</button></aside>}
    <footer className="harp-boundary">Podcast discovery is provided by Podcast Index. Shows and audio belong to their publishers; availability and browser playback depend on each publisher's feed and server. Tips and paid listening are not connected yet.</footer>
  </MacksieShell>;
}
