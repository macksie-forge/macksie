// Tavern: where you hang out and talk in chat rooms.
//   Rooms     every open room you may see, the busiest first; tap one to
//             read it, come in under a screen name, and talk.
//   People    who is standing in the rooms right now.
//   Settings  your screen name, the door chime, "entered the room" lines.
// Rooms stand beside Plaza boards (the Core's rooms road); a board's host
// makes its room with the plus button. Private messages stay in Talk.
// A Home button is always in reach. Every list is filled from the Core's
// own roads (src/api/tavern.js); an empty answer is shown as empty.
import { useCallback, useEffect, useMemo, useState } from "react";
import { FiArrowLeft, FiHome, FiLock, FiMessageCircle, FiPlus, FiRefreshCw, FiSettings, FiUsers } from "react-icons/fi";
import { DoorIcon } from "../components/TavernIcons";
import MacksieShell from "../components/MacksieShell";
import TavernRoom from "../components/TavernRoom";
import { useManorState } from "../hooks/useManorState";
import { isEmbedded } from "../embedded";
import {
  DOOR_CHOICES, FAMILY_WORDS, KEPT_STRETCH, LOBBY_POLL_MS, NAME_MAX, NOT_YET, OPEN_KEY, SLOW_CHOICES,
  boardsToOpen, doorWords, hereWords, isFamilyRefusal, loadPrefs, lobbyView, openBody, plainWords,
  savePrefs, screenNameProblem, slowWords, takeHandoff, tavernRoads, tavernWords,
} from "../api/tavern";
import "../styles/TavernPage.css";

const TABS = [
  ["rooms", "Rooms", DoorIcon],
  ["people", "People", FiUsers],
  ["settings", "Settings", FiSettings],
];

function goHome() {
  if (isEmbedded()) {
    try { window.top.location.hash = "#/"; return; } catch { /* fall through */ }
  }
  window.location.href = "/";
}

/** Private messages live in Talk. Inside the desktop shell, Talk opens
 *  with that person; anywhere else Tavern says where Talk is. */
function openTalk(member, say) {
  try {
    const top = window.top;
    if (top && top !== window && typeof top.macksieOpenTalk === "function") { top.macksieOpenTalk(member); return; }
  } catch { /* a cross-origin parent: no Talk here */ }
  say(member ? `Talk opens in the Macksie app. Message ${member} there.` : "Talk opens in the Macksie app.");
}

const store = () => { try { return window.localStorage; } catch { return null; } };

export default function TavernPage() {
  const manor = useManorState();
  const [tab, setTab] = useState("rooms");
  const [lobby, setLobby] = useState(null);
  const [problem, setProblem] = useState("");
  const [family, setFamily] = useState(false);
  const [me, setMe] = useState({ name: "", shown: "" });
  const [roomId, setRoomId] = useState(() => takeHandoff(store()));
  const [making, setMaking] = useState(false);
  const [prefs, setPrefsState] = useState(() => loadPrefs(store()));
  const [notice, setNotice] = useState("");

  const setPrefs = useCallback((change) => {
    setPrefsState((cur) => { const next = { ...cur, ...change }; savePrefs(store(), next); return next; });
  }, []);

  const loadLobby = useCallback(async () => {
    try { const view = lobbyView(await tavernRoads.list()); setLobby(view); setProblem(""); if (view.member) setMe((cur) => ({ ...cur, name: view.member })); }
    catch (error) { if (isFamilyRefusal(error)) setFamily(true); setProblem(plainWords(error)); }
  }, []);

  useEffect(() => {
    document.title = "Tavern · Macksie";
    loadLobby();
    tavernRoads.me().then((answer) => setMe((cur) => ({ name: String(answer?.account_name || cur.name || ""), shown: String(answer?.display_name || "") })))
      .catch(() => { /* the lobby's answer names the member too */ });
  }, [loadLobby]);

  // The lobby refreshes while it is on screen (the Core pushes nothing).
  useEffect(() => {
    if (roomId || making) return undefined;
    const timer = setInterval(() => { if (document.visibilityState !== "hidden") loadLobby(); }, LOBBY_POLL_MS);
    return () => clearInterval(timer);
  }, [roomId, making, loadLobby]);

  // The desktop shell hands over a room to open (a notification, say).
  useEffect(() => {
    const handed = (event) => { if (event.key === OPEN_KEY && event.newValue) { const id = takeHandoff(store()); if (id) { setMaking(false); setTab("rooms"); setRoomId(id); } } };
    window.addEventListener("storage", handed);
    return () => window.removeEventListener("storage", handed);
  }, []);

  const online = manor.data.health?.status === "ok";
  const say = (words) => setNotice(words);
  const leaveRoom = () => { setRoomId(""); loadLobby(); };

  let body;
  if (family) {
    body = <div className="tv-empty"><FiLock aria-hidden="true" /><h2>No chat rooms here</h2><p>{FAMILY_WORDS}</p></div>;
  } else if (roomId) {
    body = <TavernRoom topicId={roomId} me={me.name} screenName={prefs.screenName} prefs={prefs} onPrefs={setPrefs} onBack={leaveRoom} onClosed={leaveRoom} onOpenTalk={(member) => openTalk(member, say)} />;
  } else if (making) {
    body = <MakeRoom me={me.name} lobby={lobby} onBack={() => setMaking(false)} onOpened={(id) => { setMaking(false); setRoomId(id); }} />;
  } else if (tab === "people") {
    body = <People lobby={lobby} onRoom={setRoomId} onTalk={() => openTalk("", say)} />;
  } else if (tab === "settings") {
    body = <Settings prefs={prefs} setPrefs={setPrefs} me={me} />;
  } else {
    body = <Lobby lobby={lobby} problem={problem} onRoom={setRoomId} onMake={() => setMaking(true)} onRefresh={loadLobby} />;
  }

  const inside = !!roomId || making;
  return <MacksieShell activeWard="tavern" className="tv-page" identity={manor.data.identity} nodeName={manor.data.identity?.node_name || manor.data.device?.device_name} online={online} peerCount={Array.isArray(manor.data.mesh) ? manor.data.mesh.length : 0} onRefresh={() => { manor.refresh(); loadLobby(); }} title="Tavern">
    <header className="tv-heading">
      <div><h1>{tavernWords.title}</h1><p>{tavernWords.line}</p></div>
      <button type="button" className="tv-ghost tv-home" onClick={goHome}><FiHome aria-hidden="true" /> Home</button>
    </header>
    {!inside && !family && <nav className="tv-tabs" role="tablist" aria-label="Tavern">
      {TABS.map(([id, words, Icon]) => <button key={id} type="button" role="tab" aria-selected={tab === id} className={tab === id ? "on" : ""} onClick={() => setTab(id)}><Icon aria-hidden="true" /> {words}</button>)}
    </nav>}
    {notice && <div className="tv-notice" role="status"><span>{notice}</span><button type="button" className="tv-ghost" onClick={() => setNotice("")}>OK</button></div>}
    {body}
  </MacksieShell>;
}

function RoomRow({ room, onOpen, place }) {
  return <button type="button" className="tv-row-btn" onClick={() => onOpen(room.topicId)}>
    <span className="tv-av" aria-hidden="true">{room.name.slice(0, 1).toUpperCase()}</span>
    <span className="tv-row-btn__meta">
      <span className="tv-row-btn__name">{room.name} <span className={`tv-kind${room.door === "public" ? "" : " tv-kind--door"}`}>{doorWords(room.door)}</span></span>
      <span className="tv-row-btn__line">{place || [`Host ${room.host}`, slowWords(room.slowSeconds), room.allowTrolls ? "Troll names allowed." : ""].filter(Boolean).join(" · ")}</span>
    </span>
    <span className="tv-count">{hereWords(room.here)}</span>
  </button>;
}

function Lobby({ lobby, problem, onRoom, onMake, onRefresh }) {
  return <div className="tv-lobby">
    <div className="tv-screen-head">
      <p className="tv-quiet">{tavernWords.lobbyHint}</p>
      <div className="tv-row">
        <button type="button" className="tv-ghost" onClick={onRefresh} aria-label="Look again"><FiRefreshCw aria-hidden="true" /> Look again</button>
        <button type="button" className="tv-solid" onClick={onMake}><FiPlus aria-hidden="true" /> Make a room</button>
      </div>
    </div>
    {problem && <div className="tv-empty"><p>{problem}</p><button type="button" className="tv-ghost" onClick={onRefresh}>Try again</button></div>}
    {!problem && !lobby && <p className="tv-quiet" role="status">Looking for open rooms…</p>}
    {lobby && lobby.rooms.length === 0 && !problem && <div className="tv-empty"><h2>{tavernWords.noRooms}</h2><p>{tavernWords.noRoomsHow}</p><button type="button" className="tv-solid" onClick={onMake}><FiPlus aria-hidden="true" /> Make a room</button></div>}
    {lobby && lobby.rooms.length > 0 && <>
      <h2 className="tv-sec">Busiest right now</h2>
      <div className="tv-list">{lobby.rooms.map((room) => <RoomRow key={room.topicId} room={room} onOpen={onRoom} />)}</div>
    </>}
    <p className="tv-foot">{tavernWords.fades(KEPT_STRETCH)} A host can pin a line to the room's Plaza board, and three Rises let anyone in the room pin one. {tavernWords.privateTalk}</p>
  </div>;
}

function People({ lobby, onRoom, onTalk }) {
  const standing = useMemo(() => (lobby?.rooms || []).flatMap((room) => room.hereNames.map((name, i) => ({ key: `${room.topicId}:${i}`, name, room }))), [lobby]);
  return <div className="tv-people">
    <div className="tv-card tv-card--off" aria-disabled="true">
      <h3>Your away message</h3>
      <p>{NOT_YET.away}</p>
    </div>
    <p className="tv-foot">{NOT_YET.buddies}</p>
    <h2 className="tv-sec"><span className="tv-dot" aria-hidden="true" /> In rooms now ({standing.length})</h2>
    {!lobby && <p className="tv-quiet" role="status">Looking…</p>}
    {lobby && standing.length === 0 && <p className="tv-quiet">No one is standing in a room you can see.</p>}
    <div className="tv-list">{standing.map((p) => <button type="button" key={p.key} className="tv-row-btn" onClick={() => onRoom(p.room.topicId)}>
      <span className="tv-av" aria-hidden="true">{p.name.replace(/^troll:/, "").slice(0, 1).toUpperCase() || "?"}</span>
      <span className="tv-row-btn__meta"><span className="tv-row-btn__name">{p.name.startsWith("troll:") ? `${p.name.slice(6)} (troll)` : p.name}</span><span className="tv-row-btn__line">in {p.room.name}</span></span>
    </button>)}</div>
    <div className="tv-card">
      <h3>Talk to one person</h3>
      <p>{tavernWords.privateTalk} Tap a name in a room to message that person.</p>
      <button type="button" className="tv-ghost" onClick={onTalk}><FiMessageCircle aria-hidden="true" /> Open Talk</button>
    </div>
  </div>;
}

function Toggle({ label, small, on, onChange, disabled }) {
  return <div className={`tv-tog${disabled ? " tv-tog--off" : ""}`}>
    <span>{label}<small>{small}</small></span>
    <button type="button" className="tv-switch" role="switch" aria-label={label} aria-checked={!!on} disabled={disabled} onClick={() => onChange(!on)} />
  </div>;
}

function Settings({ prefs, setPrefs, me }) {
  const [name, setName] = useState(prefs.screenName);
  const [saved, setSaved] = useState("");
  const problem = screenNameProblem(name);
  return <div className="tv-settings">
    <form className="tv-card" onSubmit={(e) => { e.preventDefault(); if (problem) return; setPrefs({ screenName: name.trim() }); setSaved(name.trim() ? `You will come into rooms as ${name.trim()}.` : `You will come into rooms under your own name${me.shown ? `, ${me.shown}` : ""}.`); }}>
      <h3>Screen name</h3>
      <p>The name you wear in rooms. You can change it at each room's door too. Leave it empty to use your own name. Kept on this computer.</p>
      <div className="tv-row">
        <input className="tv-input" value={name} maxLength={NAME_MAX} onChange={(e) => { setName(e.target.value); setSaved(""); }} placeholder={me.shown || me.name || "Your own name"} aria-label="Screen name" autoComplete="off" />
        <button type="submit" className="tv-solid" disabled={!!problem}>Save</button>
      </div>
      {(problem || saved) && <p className="tv-quiet" role="status">{problem || saved}</p>}
    </form>
    <Toggle label="Door chime" small="A soft knock when someone comes in or leaves a room you are in." on={prefs.chime} onChange={(v) => setPrefs({ chime: v })} />
    <Toggle label={'Show "entered the room" lines'} small="Off: you only see what people say." on={prefs.entryLines} onChange={(v) => setPrefs({ entryLines: v })} />
    <Toggle label="Show who's here" small="The list of people beside the talk." on={prefs.showWho} onChange={(v) => setPrefs({ showWho: v })} />
    <Toggle label="Let room members message me" small={NOT_YET.dmRequests} on={false} onChange={() => {}} disabled />
    <div className="tv-card"><h3>Look</h3><p>Modern, in Macksie violet and lapis, with the old chat room habits: screen names, who's here, and the door chime.</p></div>
    <div className="tv-card"><h3>Family accounts</h3><p>Kids' accounts have no chat rooms. They see: "{FAMILY_WORDS}"</p></div>
  </div>;
}

function MakeRoom({ me, lobby, onBack, onOpened }) {
  const [boards, setBoards] = useState(null);
  const [problem, setProblem] = useState("");
  const [board, setBoard] = useState("");
  const [door, setDoor] = useState("public");
  const [invited, setInvited] = useState("");
  const [slow, setSlow] = useState(0);
  const [trolls, setTrolls] = useState(false);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    tavernRoads.boards()
      .then((answer) => { const list = boardsToOpen(answer, me || answer?.member, lobby?.rooms); setBoards(list); setBoard((cur) => cur || list[0]?.topicId || ""); })
      .catch((error) => { setBoards([]); setProblem(plainWords(error)); });
  }, [me, lobby]);

  async function open(event) {
    event.preventDefault();
    if (!board) return;
    setBusy(true); setProblem("");
    try { await tavernRoads.open(board, { door, invited, allowTrolls: trolls, slowSeconds: slow }); onOpened(board); }
    catch (error) { setProblem(plainWords(error)); }
    setBusy(false);
  }

  const body = openBody({ door, invited, allowTrolls: trolls, slowSeconds: slow });
  return <form className="tv-make" onSubmit={open}>
    <button type="button" className="tv-back" onClick={onBack}><FiArrowLeft aria-hidden="true" /> All rooms</button>
    <h2>Make a room</h2>
    <p className="tv-quiet">A room opens beside a Plaza board you host, and carries the board's name. Lines pinned in the room become posts on that board.</p>
    {boards === null && <p className="tv-quiet" role="status">Looking for your boards…</p>}
    {boards && boards.length === 0 && !problem && <div className="tv-empty"><h3>No board to open a room beside</h3><p>You host no board without a room. A board is founded when someone you invited answers your seed; you host the boards you found.</p></div>}
    {boards && boards.length > 0 && <>
      <label className="tv-field"><span>Board</span>
        <select value={board} onChange={(e) => setBoard(e.target.value)}>{boards.map((b) => <option key={b.topicId} value={b.topicId}>{b.name}</option>)}</select>
      </label>
      <p className="tv-label">Who can come in</p>
      <div className="tv-seg" role="group" aria-label="Who can come in">{DOOR_CHOICES.map(([d, words]) => <button type="button" className="tv-seg__b" key={d} aria-pressed={door === d} onClick={() => { setDoor(d); if (d !== "public") setTrolls(false); }}>{words}</button>)}</div>
      {door === "invited" && <label className="tv-field"><span>Invite by member name (commas or spaces between names)</span><input value={invited} onChange={(e) => setInvited(e.target.value)} placeholder="ana, bramble" autoComplete="off" /></label>}
      <p className="tv-label">Slow mode</p>
      <div className="tv-seg" role="group" aria-label="Slow mode">{SLOW_CHOICES.map(([s, words]) => <button type="button" className="tv-seg__b" key={s} aria-pressed={slow === s} onClick={() => setSlow(s)}>{words}</button>)}</div>
      <Toggle label="Allow troll names" small="People can come in under a troll name. Never in members-only or invited rooms." on={body.allow_trolls} onChange={setTrolls} disabled={door !== "public"} />
      <p className="tv-foot">{tavernWords.fades(KEPT_STRETCH)} {NOT_YET.keep} {NOT_YET.categories}</p>
      <button type="submit" className="tv-solid" disabled={busy || !board}>Open the room</button>
    </>}
    {problem && <p className="tv-note" role="status">{problem}</p>}
  </form>;
}
