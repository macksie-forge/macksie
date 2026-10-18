import { useEffect, useRef, useState } from "react";
import { FiAlertCircle, FiGamepad, FiUpload } from "react-icons/fi";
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
  const objectUrl = useRef(null);
  const script = useRef(null);
  const [system, setSystem] = useState("nes");
  const [game, setGame] = useState(null);
  const [message, setMessage] = useState("");

  useEffect(() => {
    document.title = "Melee Arcade — Macksie";
    return () => {
      if (objectUrl.current) URL.revokeObjectURL(objectUrl.current);
      script.current?.remove();
    };
  }, []);

  function loadGame(file) {
    if (!file || !gameHost.current) return;
    if (objectUrl.current) URL.revokeObjectURL(objectUrl.current);
    script.current?.remove();
    const url = URL.createObjectURL(file);
    objectUrl.current = url;
    setGame({ name: file.name, url, system });
    setMessage("");
    gameHost.current.innerHTML = '<div id="melee-emulator-screen"></div>';
    window.EJS_player = "#melee-emulator-screen";
    window.EJS_core = system;
    window.EJS_gameUrl = url;
    window.EJS_gameName = file.name.replace(/\.[^.]+$/, "");
    window.EJS_pathtodata = "https://cdn.emulatorjs.org/stable/data/";
    window.EJS_startOnLoaded = true;
    const loader = document.createElement("script");
    loader.src = `${window.EJS_pathtodata}loader.js`;
    loader.async = true;
    loader.onerror = () => setMessage("The emulator runtime could not load. Check the browser connection to emulatorjs.org's CDN.");
    script.current = loader;
    document.body.appendChild(loader);
  }

  const online = manor.data.health?.status === "ok";
  return <MacksieShell activeWard="melee" className="melee-page" identity={manor.data.identity} nodeName={manor.data.identity?.node_name || manor.data.device?.device_name} online={online} peerCount={Array.isArray(manor.data.mesh) ? manor.data.mesh.length : 0} onRefresh={manor.refresh} title="Melee">
    <header className="melee-heading"><div><span>YOUR GAMES · YOUR DEVICE · YOUR CHOICE</span><h1>Melee Arcade</h1><p>Bring a game file you own. Play it in this browser; the ROM is never uploaded to Macksie.</p></div><FiGamepad /></header>
    <section className="melee-console" onDragOver={(event) => event.preventDefault()} onDrop={(event) => { event.preventDefault(); loadGame(event.dataTransfer.files?.[0]); }}>
      <div className="melee-controls"><label>System<select value={system} onChange={(event) => setSystem(event.target.value)}>{SYSTEMS.map(([id, name]) => <option key={id} value={id}>{name}</option>)}</select></label><label className="melee-file"><FiUpload />Choose a game file<input type="file" onChange={(event) => loadGame(event.target.files?.[0])} /></label></div>
      {message && <p className="melee-message"><FiAlertCircle />{message}</p>}
      <div className={`melee-screen ${game ? "playing" : ""}`} ref={gameHost}>
        {!game && <div><FiGamepad /><strong>Insert your own game</strong><p>Choose a system, then select a ROM file from your device. Compatible files vary by system.</p></div>}
      </div>
      <footer>{game ? <><strong>{game.name}</strong><span>{SYSTEMS.find(([id]) => id === game.system)?.[1]}</span><button type="button" onClick={() => { setGame(null); setMessage(""); if (objectUrl.current) URL.revokeObjectURL(objectUrl.current); objectUrl.current = null; script.current?.remove(); script.current = null; if (gameHost.current) gameHost.current.innerHTML = ""; }}>Close game</button></> : <span>Game data stays in this tab’s memory. Save data behavior depends on the selected emulator core and browser.</span>}</footer>
    </section>
    <aside className="melee-note"><strong><FiAlertCircle />Bring games you have the right to use.</strong><p>Macksie does not provide ROMs, BIOS files, or copyrighted game downloads. EmulatorJS supplies the browser emulator runtime from its CDN; the selected game file stays on your device. The first launch needs an internet connection to load the emulator core.</p><a href="https://emulatorjs.org/docs/" target="_blank" rel="noreferrer">EmulatorJS documentation ↗</a></aside>
  </MacksieShell>;
}
