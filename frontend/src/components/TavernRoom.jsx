// One Tavern room: the kept lines, who is here, the compose bar with your
// screen name, Rise and pin, the host's guards, and the report to the
// Round Table. Used by Tavern itself and by Plaza's board Room tab.
// Every action is a Core road in src/api/tavern.js; the room asks for new
// lines every few seconds because the Core pushes nothing.
import { useCallback, useEffect, useRef, useState } from "react";
import { FiArrowLeft, FiArrowUp, FiBell, FiBellOff, FiFlag, FiLock, FiMessageCircle, FiSend, FiSliders, FiUsers, FiX } from "react-icons/fi";
import {
  FAMILY_WORDS, HEARTBEAT_MS, LINE_MAX, NAME_MAX, PIN_RISE_THRESHOLD, ROOM_POLL_MS, SLOW_CHOICES,
  doorBanner, doorWords, interleave, isFamilyRefusal, maskWorn, mayPin, personView, plainWords,
  presenceChange, reportRange, roomView, shownName, slowWords, tavernRoads, tavernWords, whoIsHere,
} from "../api/tavern";

/* A soft two-note knock, made on this computer (no sound file, nothing
 * fetched). Only after the member has clicked in the room, so the
 * browser allows it. */
let chimeContext = null;
function knock(arriving) {
  try {
    const Ctx = window.AudioContext || window.webkitAudioContext;
    if (!Ctx) return;
    chimeContext = chimeContext || new Ctx();
    const ctx = chimeContext;
    const notes = arriving ? [660, 880] : [880, 660];
    notes.forEach((hz, i) => {
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = "sine";
      osc.frequency.value = hz;
      const at = ctx.currentTime + i * 0.12;
      gain.gain.setValueAtTime(0.0001, at);
      gain.gain.exponentialRampToValueAtTime(0.08, at + 0.02);
      gain.gain.exponentialRampToValueAtTime(0.0001, at + 0.25);
      osc.connect(gain).connect(ctx.destination);
      osc.start(at);
      osc.stop(at + 0.3);
    });
  } catch { /* no sound is no harm */ }
}

export default function TavernRoom({ topicId, me = "", screenName = "", prefs, onPrefs, onBack, onOpenTalk, embedded = false, onClosed }) {
  const [room, setRoom] = useState(null);
  const [problem, setProblem] = useState("");
  const [family, setFamily] = useState(false);
  const [standing, setStanding] = useState(false);
  const [roster, setRoster] = useState([]);
  const [events, setEvents] = useState([]);
  const [rises, setRises] = useState({});
  const [draft, setDraft] = useState("");
  const [worn, setWorn] = useState(screenName);
  const [mask, setMask] = useState("");
  const [useMask, setUseMask] = useState(false);
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState("");
  const [sheet, setSheet] = useState(null);
  const lastPresence = useRef(null);
  const lastLine = useRef(0);
  const standingRef = useRef(false);
  const talkEnd = useRef(null);
  const prefsRef = useRef(prefs);
  prefsRef.current = prefs;

  useEffect(() => { setWorn(screenName); }, [screenName]);

  const take = useCallback((raw) => {
    const view = roomView(raw);
    const seen = view.presence;
    if (lastPresence.current && standingRef.current) {
      const { entered, left } = presenceChange(lastPresence.current, seen);
      if (entered.length || left.length) {
        const p = prefsRef.current || {};
        if (p.entryLines !== false) {
          const after = lastLine.current;
          setEvents((cur) => [...cur,
            ...entered.map((n) => ({ id: `e${Date.now()}${n}`, after, words: `${n} entered the room` })),
            ...left.map((n) => ({ id: `l${Date.now()}${n}`, after, words: `${n} left the room` })),
          ].slice(-40));
        }
        if (p.chime !== false) knock(entered.length > 0);
      }
    }
    lastPresence.current = seen;
    lastLine.current = view.lines.length ? view.lines[view.lines.length - 1].id : lastLine.current;
    setRoom(view);
    setProblem("");
  }, []);

  const refresh = useCallback(async () => {
    try { take(await tavernRoads.read(topicId)); }
    catch (error) {
      if (isFamilyRefusal(error)) setFamily(true);
      setProblem(plainWords(error));
    }
  }, [topicId, take]);

  // Read now, then ask again every few seconds (the Core pushes nothing).
  useEffect(() => {
    let live = true;
    setRoom(null); setStanding(false); standingRef.current = false; setEvents([]); setRises({}); lastPresence.current = null; lastLine.current = 0;
    refresh();
    const timer = setInterval(() => { if (live && document.visibilityState !== "hidden") refresh(); }, ROOM_POLL_MS);
    return () => { live = false; clearInterval(timer); };
  }, [refresh]);

  // Standing keeps presence alive; walking out lets it go.
  useEffect(() => {
    if (!standing) return undefined;
    const beat = async () => {
      try { const answer = await tavernRoads.heartbeat(topicId); setRoster((answer?.presence || []).map(personView)); }
      catch (error) { setNote(plainWords(error)); }
    };
    const timer = setInterval(beat, HEARTBEAT_MS);
    const away = () => { tavernRoads.leave(topicId).catch(() => {}); };
    window.addEventListener("pagehide", away);
    return () => { clearInterval(timer); window.removeEventListener("pagehide", away); tavernRoads.leave(topicId).catch(() => {}); };
  }, [standing, topicId]);

  useEffect(() => { talkEnd.current?.scrollIntoView?.({ block: "end" }); }, [room?.lines.length, events.length]);

  async function comeIn(event) {
    event?.preventDefault();
    const name = useMask ? maskWorn(mask) : worn.trim();
    if (useMask && !name) { setNote("Pick a troll name first."); return; }
    setBusy(true); setNote("");
    try {
      const answer = await tavernRoads.join(topicId, name);
      setRoster((answer?.presence || []).map(personView));
      setStanding(true); standingRef.current = true;
      lastPresence.current = null; // your own arrival is said once, below, not again as "entered"
      if (!useMask && onPrefs && worn.trim() !== screenName) onPrefs({ screenName: worn.trim() });
      setEvents((cur) => [...cur, { id: `me${Date.now()}`, after: lastLine.current, words: `You came in as ${shownName(answer?.worn_name || name || me)}` }]);
      await refresh();
    } catch (error) { setNote(plainWords(error)); }
    setBusy(false);
  }

  async function walkOut() {
    // The standing effect's cleanup walks the member out (the leave road).
    setStanding(false); standingRef.current = false; setRoster([]);
    setNote("You left the room. You can still read it.");
  }

  async function speak(event) {
    event.preventDefault();
    const text = draft.trim();
    if (!text) return;
    setBusy(true); setNote("");
    try { await tavernRoads.say(topicId, text); setDraft(""); await refresh(); }
    catch (error) { setNote(plainWords(error)); }
    setBusy(false);
  }

  async function rise(line) {
    setNote("");
    try {
      const answer = await tavernRoads.rise(topicId, line.id);
      setRises((cur) => ({ ...cur, [line.id]: { rise: Number(answer?.rise) || 0, mine: !!answer?.placed } }));
    } catch (error) { setNote(plainWords(error)); }
  }

  async function pin(line) {
    setBusy(true); setNote("");
    try { await tavernRoads.pin(topicId, line.id); setNote("Pinned. The line is a post on the board now, under its author's name."); await refresh(); }
    catch (error) { setNote(plainWords(error)); }
    setBusy(false);
  }

  async function sendReport() {
    const range = reportRange(room?.lines, Math.floor(Date.now() / 1000));
    if (!range) { setSheet(null); setNote("There is nothing said in this room to report yet."); return; }
    setBusy(true);
    try { await tavernRoads.report(topicId, range); setSheet({ kind: "reported" }); }
    catch (error) { setSheet(null); setNote(plainWords(error)); }
    setBusy(false);
  }

  async function setGuards(guards) {
    setBusy(true); setNote("");
    try { await tavernRoads.guards(topicId, guards); await refresh(); }
    catch (error) { setNote(plainWords(error)); }
    setBusy(false);
  }

  async function closeRoom() {
    setBusy(true);
    try { await tavernRoads.close(topicId); setSheet(null); setStanding(false); standingRef.current = false; onClosed?.(); }
    catch (error) { setNote(plainWords(error)); }
    setBusy(false);
  }

  if (family) return <div className="tv-empty"><FiLock aria-hidden="true" /><p>{FAMILY_WORDS}</p>{onBack && <button type="button" className="tv-ghost" onClick={onBack}><FiArrowLeft aria-hidden="true" /> Back</button>}</div>;
  if (!room) {
    return <div className="tv-room tv-room--loading">
      {onBack && <button type="button" className="tv-back" onClick={onBack}><FiArrowLeft aria-hidden="true" /> All rooms</button>}
      <p className="tv-quiet" role="status">{problem || "Opening the room…"}</p>
      {problem && <button type="button" className="tv-ghost" onClick={refresh}>Try again</button>}
    </div>;
  }

  const isHost = !!me && me === room.host;
  const here = whoIsHere(room.presence, standing ? roster : null);
  const showWho = prefs?.showWho !== false;
  const items = interleave(room.lines, events);
  const slow = slowWords(room.slowSeconds);

  return <section className={`tv-room${embedded ? " tv-room--embedded" : ""}`} aria-label={room.name}>
    <header className="tv-room__bar">
      {onBack && <button type="button" className="tv-icon" onClick={onBack} aria-label="Back to all rooms" title="All rooms"><FiArrowLeft /></button>}
      <h2>{room.name}</h2>
      <button type="button" className="tv-icon" aria-pressed={prefs?.chime !== false} onClick={() => onPrefs?.({ chime: prefs?.chime === false })} aria-label={prefs?.chime === false ? "Turn on the door chime" : "Mute the door chime"} title="Door chime">{prefs?.chime === false ? <FiBellOff /> : <FiBell />}</button>
      <button type="button" className="tv-icon" aria-pressed={showWho} onClick={() => onPrefs?.({ showWho: !showWho })} aria-label="Show or hide who's here" title="Who's here"><FiUsers /></button>
      {isHost && <button type="button" className="tv-icon" onClick={() => setSheet({ kind: "guards" })} aria-label="Host tools" title="Host tools"><FiSliders /></button>}
      <button type="button" className="tv-icon" disabled={!standing} onClick={() => setSheet({ kind: "report" })} aria-label="Report to the Round Table" title={standing ? "Report" : "Come in to report"}><FiFlag /></button>
    </header>
    <p className={`tv-banner${room.door === "public" ? "" : " tv-banner--door"}`}>
      <span>{doorBanner(room.door, room.kept)}</span>
      {slow && <span>{slow}</span>}
      {room.allowTrolls && <span>Troll names allowed.</span>}
      <span className="tv-banner__host">Host {room.host || "unknown"}</span>
    </p>
    {problem && <p className="tv-note" role="status">{problem}</p>}
    <div className="tv-room__body">
      <div className="tv-talk" role="log" aria-live="polite" aria-label="Room talk">
        {items.length === 0 && <p className="tv-event">{tavernWords.first}</p>}
        {items.map((item) => item.kind === "event"
          ? <p key={item.id} className="tv-event">{item.words}</p>
          : <Line key={item.id} line={item} mine={item.author === me} rise={rises[item.id]} standing={standing}
              canPin={mayPin(item, { isHost, standing, rise: rises[item.id]?.rise })}
              onRise={() => rise(item)} onPin={() => pin(item)}
              onWho={() => setSheet({ kind: "person", person: { shown: item.shown, member: item.mask ? "" : item.author, mask: item.mask } })} busy={busy} />)}
        <div ref={talkEnd} />
      </div>
      {showWho && <aside className="tv-who" aria-label="Who's here">
        <h3>Here now · {here.length}</h3>
        {here.length === 0 && <p className="tv-quiet">No one is in the room.</p>}
        {here.map((p, i) => <button type="button" className="tv-who__p" key={`${p.member || p.worn}${i}`} onClick={() => setSheet({ kind: "person", person: p })}><span className="tv-dot" aria-hidden="true" />{p.shown}</button>)}
      </aside>}
    </div>
    {note && <p className="tv-note" role="status">{note}<button type="button" className="tv-link" onClick={() => setNote("")}>OK</button></p>}
    {standing
      ? <form className="tv-compose" onSubmit={speak}>
          <span className="tv-sn" title="The name you wear in this room">{shownName((roster.find((p) => p.member === me) || {}).worn || worn || me)}</span>
          <input value={draft} maxLength={LINE_MAX} onChange={(e) => setDraft(e.target.value)} placeholder="Say something" aria-label="Say something" autoComplete="off" />
          <button type="submit" className="tv-send" disabled={busy || !draft.trim()} aria-label="Send"><FiSend /></button>
          <button type="button" className="tv-ghost" onClick={walkOut}>Leave</button>
        </form>
      : <form className="tv-join" onSubmit={comeIn}>
          <label className="tv-field"><span>Your screen name here</span>
            <input value={useMask ? mask : worn} maxLength={NAME_MAX} onChange={(e) => (useMask ? setMask(e.target.value) : setWorn(e.target.value))} placeholder={useMask ? "A troll name" : me || "Your own name"} autoComplete="off" />
          </label>
          {room.allowTrolls && <label className="tv-check"><input type="checkbox" checked={useMask} onChange={(e) => setUseMask(e.target.checked)} /> Come in under a troll name</label>}
          <button type="submit" className="tv-solid" disabled={busy}>Come in</button>
          <span className="tv-quiet">{useMask ? "A troll name hides your own name from the room. Troll lines can be reported like any other." : "Leave it empty to use your own name."}</span>
        </form>}

    {sheet && <div className="tv-scrim" onClick={() => setSheet(null)} />}
    {sheet?.kind === "person" && <div className="tv-sheet" role="dialog" aria-label="Person">
      <div className="tv-sheet__who"><span className="tv-av" aria-hidden="true">{(sheet.person.shown || "?").slice(0, 1).toUpperCase()}</span><div><b>{sheet.person.shown}</b>{sheet.person.member && sheet.person.member !== sheet.person.worn && <small>{sheet.person.member}</small>}</div></div>
      <p className="tv-quiet">{sheet.person.mask ? "Wearing a troll name. Troll lines can be reported like any other." : sheet.person.member ? "In this room now." : "Their account name shows once you come in."}</p>
      <div className="tv-row">
        {sheet.person.member && sheet.person.member !== me && !sheet.person.mask && <button type="button" className="tv-solid" onClick={() => { setSheet(null); onOpenTalk?.(sheet.person.member); }}><FiMessageCircle aria-hidden="true" /> Message in Talk</button>}
        <button type="button" className="tv-ghost" onClick={() => setSheet(null)}><FiX aria-hidden="true" /> Close</button>
      </div>
      <p className="tv-foot">{tavernWords.privateTalk}</p>
    </div>}
    {sheet?.kind === "report" && <div className="tv-sheet" role="dialog" aria-label="Report">
      <h3>Send this stretch to the Round Table?</h3>
      <p className="tv-quiet">The last few minutes of talk are saved as a case, even though the room itself fades. The Round Table decides, and its decisions go on its public list.</p>
      <div className="tv-row"><button type="button" className="tv-solid" disabled={busy} onClick={sendReport}>Send report</button><button type="button" className="tv-ghost" onClick={() => setSheet(null)}>Cancel</button></div>
    </div>}
    {sheet?.kind === "reported" && <div className="tv-sheet" role="dialog" aria-label="Report sent">
      <h3>Report sent</h3>
      <p className="tv-quiet">Thanks. The Round Table has the case.</p>
      <div className="tv-row"><button type="button" className="tv-solid" onClick={() => setSheet(null)}>Back to the room</button></div>
    </div>}
    {sheet?.kind === "guards" && <div className="tv-sheet" role="dialog" aria-label="Host tools">
      <h3>Host tools</h3>
      <p className="tv-label">Slow mode</p>
      <div className="tv-seg" role="group" aria-label="Slow mode">{SLOW_CHOICES.map(([s, words]) => <button type="button" className="tv-seg__b" key={s} aria-pressed={room.slowSeconds === s} disabled={busy} onClick={() => setGuards({ slowSeconds: s })}>{words}</button>)}</div>
      {room.door === "public"
        ? <label className="tv-check"><input type="checkbox" checked={room.allowTrolls} disabled={busy} onChange={(e) => setGuards({ allowTrolls: e.target.checked })} /> Allow troll names</label>
        : <p className="tv-quiet">Troll names never come into a {doorWords(room.door).toLowerCase()} room.</p>}
      <p className="tv-quiet">As host you can pin any line to the board.</p>
      <div className="tv-row"><button type="button" className="tv-danger" disabled={busy} onClick={closeRoom}>Close the room</button><button type="button" className="tv-ghost" onClick={() => setSheet(null)}>Done</button></div>
      <p className="tv-foot">Closing lets the room's talk go. Lines pinned to the board stay there.</p>
    </div>}
  </section>;
}

function Line({ line, mine, rise, standing, canPin, onRise, onPin, onWho, busy }) {
  const count = rise?.rise || 0;
  return <div className={`tv-line${mine ? " tv-line--me" : ""}${line.pinned ? " tv-line--pin" : ""}`}>
    <button type="button" className="tv-line__who" onClick={onWho}>{line.shown}:</button>
    <span className="tv-line__words">{line.body}{line.pinned && <span className="tv-tag">{tavernWords.pinned}</span>}</span>
    {standing && !line.pinned && <button type="button" className="tv-rise" aria-pressed={!!rise?.mine} onClick={onRise} title={`${PIN_RISE_THRESHOLD} Rises let anyone here pin a line to the board`}><FiArrowUp aria-hidden="true" /> Rise{count ? ` ${count}` : ""}</button>}
    {canPin && <button type="button" className="tv-rise tv-rise--pin" disabled={busy} onClick={onPin}>Pin to the board</button>}
  </div>;
}
