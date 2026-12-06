import { useEffect, useRef, useState } from "react";
import { FiAlertCircle, FiZap, FiUpload } from "react-icons/fi";
import MacksieShell from "../components/MacksieShell";
import { useManorState } from "../hooks/useManorState";
import "../styles/MeleePage.css";

const SYSTEMS = [
  ["nes", "NES / Famicom"], ["snes", "SNES / Super Famicom"], ["gb", "Game Boy"],
  ["gbc", "Game Boy Color"], ["gba", "Game Boy Advance"], ["segaMD", "Sega Genesis / Mega Drive"],
  ["n64", "Nintendo 64"], ["psx", "PlayStation"],
];

export default function MeleePage() {
  const manor = useManorState();
  const gameHost = useRef(null);
  const session = useRef(0);
  const [system, setSystem] = useState("nes");
  const [game, setGame] = useState(null);
  const [dragging, setDragging] = useState(false);
  const [message, setMessage] = useState("");

  useEffect(() => {
    document.title = "Melee Arcade — Macksie";
    function receive(event) {
      if (event.origin !== "null" || event.source !== gameHost.current?.contentWindow) return;
      if (["melee-error", "melee-ready"].includes(event.data?.type)) setMessage(event.data.message);
      if (event.data?.type === "melee-started") setMessage("");
    }
    window.addEventListener("message", receive);
    return () => window.removeEventListener("message", receive);
  }, []);

  function loadGame(file) {
    if (!file) return;
    if (!file.size) { setMessage("This file is empty. Choose a game file from your device."); return; }
    const extension = file.name.split(".").pop().toLowerCase();
    if (["nsp", "xci", "iso", "gcm", "rvz", "wbfs"].includes(extension)) {
      setMessage("This game needs a native emulator. See the GameCube and Switch options below.");
      return;
    }
    const systemsByExtension = { nes: "nes", sfc: "snes", smc: "snes", gb: "gb", gbc: "gbc", gba: "gba", md: "segaMD", gen: "segaMD", n64: "n64", z64: "n64", v64: "n64", pbp: "psx" };
    const detected = systemsByExtension[extension] || system;
    setSystem(detected);
    session.current += 1;
    setGame({ name: file.name, file, system: detected, id: session.current });
    setMessage("Loading the emulator runtime. Large games may take a while; use the player’s Start button when ready.");
  }

  const online = manor.data.health?.status === "ok";
  return <MacksieShell activeWard="melee" className="melee-page" identity={manor.data.identity} nodeName={manor.data.identity?.node_name || manor.data.device?.device_name} online={online} peerCount={Array.isArray(manor.data.mesh) ? manor.data.mesh.length : 0} onRefresh={manor.refresh} title="Melee">
    <header className="melee-heading"><div><span>YOUR GAMES · YOUR DEVICE · YOUR CHOICE</span><h1>Melee Arcade</h1><p>Bring a game file you own. Play it in this browser; your game file stays on this device.</p></div><FiZap /></header>
    <section className={`melee-console ${dragging ? "is-dragging" : ""}`} onDragOver={(event) => { event.preventDefault(); setDragging(true); }} onDragLeave={() => setDragging(false)} onDrop={(event) => { event.preventDefault(); setDragging(false); loadGame(event.dataTransfer.files?.[0]); }}>
      <div className="melee-controls"><label>System<select value={system} onChange={(event) => setSystem(event.target.value)}>{SYSTEMS.map(([id, name]) => <option key={id} value={id}>{name}</option>)}</select></label><label className="melee-file"><FiUpload />Choose a game file<input type="file" aria-label="Choose a game file" onChange={(event) => { loadGame(event.target.files?.[0]); event.target.value = ""; }} /></label></div>
      {message && <p className="melee-message" role="status"><FiAlertCircle />{message}</p>}
      <div className={`melee-screen ${game ? "playing" : ""}`}>
        {game ? <iframe key={game.id} ref={gameHost} title={`Playing ${game.name}`} src={`${import.meta.env.BASE_URL}melee-runtime.html`} sandbox="allow-scripts allow-downloads allow-pointer-lock" allow="autoplay *; fullscreen *; gamepad *" allowFullScreen onLoad={() => gameHost.current?.contentWindow?.postMessage({ type: "melee-load", file: game.file, system: game.system }, "*")} /> : <div><FiZap /><strong>Insert your own game</strong><p>Choose a system, then select or drop a ROM file. Use the player menu for controllers, graphics, and saves.</p></div>}
      </div>
      <footer>{game ? <><strong>{game.name}</strong><span>{SYSTEMS.find(([id]) => id === game.system)?.[1]}</span><button type="button" onClick={() => { setGame(current => ({ ...current, id: ++session.current })); setMessage("Restarting emulator…"); }}>Restart</button><button type="button" onClick={() => { gameHost.current?.focus(); const result = gameHost.current?.requestFullscreen?.(); result?.catch(() => setMessage("Fullscreen is unavailable. You can keep playing in the arcade.")); }}>Fullscreen</button><button type="button" onClick={() => { setGame(null); setMessage(""); }}>Close game</button></> : <span>Export your saves from the player menu before closing a game. Save data behavior depends on the selected emulator core and browser.</span>}</footer>
    </section>
    <aside className="melee-note"><strong>Make yourself at home</strong><p>Plug in a controller before pressing Start, or use the player’s controls menu to map your keyboard. Click the game to focus controls. The player menu also holds save states, controller settings, and save exports. Restart resets the current session; export saves first.</p></aside>
    <aside className="melee-note"><strong>GameCube, Wii & Switch · Native play</strong><p>These systems are not supported by this browser player. Native emulators run as installed apps and can use your device’s graphics hardware directly. A powerful phone alone does not add a missing browser core.</p><p>For GameCube and Wii, install Dolphin on your computer or Android device, then open your own game file in Dolphin. Switch needs a separate compatible native emulator and may require files from your own console. Automatic native installation and launch from Melee are not connected yet.</p><a href="https://dolphin-emu.org/download/" target="_blank" rel="noreferrer">Get Dolphin for your device ↗</a></aside>
    <aside className="melee-note"><strong><FiAlertCircle />Bring games you have the right to use.</strong><p>Macksie does not provide ROMs, BIOS files, or copyrighted game downloads. EmulatorJS supplies the browser emulator runtime from its CDN; the selected game file stays on your device. Export saves before closing; browser storage can be cleared. The first launch needs an internet connection to load the emulator core.</p><a href="https://emulatorjs.org/docs/" target="_blank" rel="noreferrer">EmulatorJS documentation ↗</a></aside>
  </MacksieShell>;
}
