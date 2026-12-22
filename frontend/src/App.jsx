import { tauriInvoke } from "./api/coreClient";
import { isEmbedded } from './embedded.js'
import { useEffect, useState } from "react";
import "./App.css";
import CharterPage from "./pages/CharterPage";
import DashboardPage from "./pages/DashboardPage";
import ComPage from "./pages/ComPage";
import CourtPage from "./pages/CourtPage";
import ChroniclePage from "./pages/ChroniclePage";
import LauncherPage from "./pages/LauncherPage";
import ModulesPage from "./pages/ModulesPage";
import PortraitPage from "./pages/PortraitPage";
import SanctuaryPage from "./pages/SanctuaryPage";
import SentinelPage from "./pages/SentinelPage";
import PlazaPage from "./pages/PlazaPage";
import GuildPage from "./pages/GuildPage";
import HeraldPage from "./pages/HeraldPage";
import MeleePage from "./pages/MeleePage";
import HarpPage from "./pages/HarpPage";
import TavernPage from "./pages/TavernPage";
import CommonsPage from "./pages/CommonsPage";
import IvyPage from "./pages/IvyPage";
import ForgePage from "./pages/ForgePage";
import PatronagePage from "./pages/PatronagePage";
import TreasuryPage from "./pages/TreasuryPage";
import NotesPage from "./pages/NotesPage";
import CallsPage from "./pages/CallsPage";
import PasswordsPage from "./pages/PasswordsPage";
import TextsPage from "./pages/TextsPage";
import TeddyPage from "./pages/TeddyPage";
import OfficePage from "./pages/OfficePage";
import StudioPage from "./pages/StudioPage";
import SavesPage from "./pages/SavesPage";
import WardPage from "./pages/WardPage";
import VaultPage from "./pages/VaultPage";
import { WARDS } from "./data/wards";

const MANOR_URL = window.location.origin;
const SIGNUP_ENDPOINT = "https://maxwell.macksie.com/api/signup";

function CrestMark({ size = 34 }) {
  return (
    <svg width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
      <rect x="5" y="5" width="54" height="54" rx="18" fill="#FFFFFF" stroke="#5E2B97" strokeWidth="2.5" />
      <path d="M18 46V27c0-13 14-13 14 0v19m0 0V31c0-12 14-12 14 0v15" fill="none" stroke="#5E2B97" strokeWidth="5" strokeLinecap="round" />
    </svg>
  );
}

function Brand() {
  return (
    <a className="brand" href="/" aria-label="Macksie home">
      <CrestMark />
      <strong>MACKSIE</strong>
    </a>
  );
}

function EmailSignup({ source }) {
  const [email, setEmail] = useState("");
  const [state, setState] = useState({ status: "idle", message: "" });

  async function handleSubmit(event) {
    event.preventDefault();

    if (state.status === "sending") return;

    setState({ status: "sending", message: "" });

    try {
      const response = await fetch(SIGNUP_ENDPOINT, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ email, source }),
      });
      const body = await response.json();

      if (!response.ok) {
        throw new Error(body.error || `HTTP ${response.status}`);
      }

      setState({ status: "ok", message: body.message });
      setEmail("");
    } catch (error) {
      setState({ status: "error", message: error.message });
    }
  }

  return (
    <form className="signup-form" onSubmit={handleSubmit}>
      <label htmlFor="early-access-email">Email address</label>
      <input
        id="early-access-email"
        type="email"
        required
        placeholder="you@example.com"
        value={email}
        onChange={(event) => setEmail(event.target.value)}
      />
      <button className="button primary-button" type="submit" disabled={state.status === "sending"}>
        {state.status === "sending" ? "Signing you up…" : "Get early access"}
      </button>
      {state.message && (
        <p className={`form-note ${state.status === "error" ? "err" : "ok"}`}>{state.message}</p>
      )}
    </form>
  );
}

function HomePage() {
  useEffect(() => {
    document.title = "Macksie: Your own internet";
  }, []);

  return (
    <main className="home-page">
      <header className="site-header">
        <Brand />
        <nav aria-label="Primary navigation">
          <a href={MANOR_URL}>Manor</a>
          <a href={`${MANOR_URL}/plaza/`}>Plaza</a>
          <a href="/dashboard">Dashboard</a>
          <a href="/com">Com</a>
          <a href="/git">Git</a>
          <a href="/charter">Charter</a>
          <a href={`${MANOR_URL}/maxi/`}>Protocol</a>
        </nav>
        <a className="header-action" href={MANOR_URL}>
          Open your workspace <span>↗</span>
        </a>
      </header>

      <section className="home-hero">
        <h1>
          Your internet
          <em>should have a front door.</em>
        </h1>
        <p className="hero-intro">
          One lightweight keep for your identity, people, messages, pictures,
          files, and AI: self-hosted, yours, and open. Signups aren&apos;t
          live yet; leave your email and we&apos;ll ring when the gate opens.
        </p>

        <EmailSignup source="macksie.com/homepage" />

        <a className="hero-link" href={MANOR_URL}>
          Or visit the first Macksie now <span>↗</span>
        </a>
      </section>

      <section className="wards-section" id="wards">
        <h2>Eighteen apps. One personal world.</h2>
        <div className="ward-grid">
          {WARDS.map((ward) => (
            <a key={ward.slug} className="ward-card" href={`${MANOR_URL}/${ward.slug}/`}>
              <h3>{ward.name}</h3>
              <p>{ward.tagline}</p>
            </a>
          ))}
        </div>
      </section>

      <footer>
        <Brand />
        <div>
          <a href="/charter">Charter</a>
          <a href={MANOR_URL}>Manor</a>
        </div>
      </footer>
    </main>
  );
}

// The desktop shell frames each room as /ui/index.html#/<room>. Inside
// that frame the Tauri internals are not always injected, so a framed
// page (or the shell itself) routes by its hash. A plain browser visit
// routes by path, as before. (Founder 2026-12-16: framed rooms showed
// the old landing page.)
function hashRouted() {
  return Boolean(window.__TAURI_INTERNALS__) || isEmbedded();
}

export default function App() {
  const [desktopPath, setDesktopPath] = useState(() => window.location.hash.slice(1) || "/");
  useEffect(() => {
    if (!hashRouted()) return;
    const updatePath = () => setDesktopPath(window.location.hash.slice(1) || "/");
    const keys = (event) => {
      const invoke = tauriInvoke();
      if (!invoke) return;
      if (event.ctrlKey && event.key.toLowerCase() === "q") { event.preventDefault(); invoke("quit_app"); }
      if (event.key === "F11") { event.preventDefault(); invoke("toggle_fullscreen"); }
    };
    window.addEventListener("hashchange", updatePath);
    document.addEventListener("keydown", keys);
    const navigate = (event) => {
      const anchor = event.target.closest("a[href]");
      if (!anchor || event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
      const url = new URL(anchor.href, location.href);
      if (url.origin !== location.origin || !anchor.getAttribute("href").startsWith("/")) return;
      event.preventDefault();
      const legacy = { "/vault": "ward/vault", "/kin": "kin", "/games": "games" };
      location.href = legacy[url.pathname.replace(/\/$/, "")] ? `/index.html#/${legacy[url.pathname.replace(/\/$/, "")]}` : `/ui/index.html#${url.pathname}`;
    };
    document.addEventListener("click", navigate);
    return () => {
      document.removeEventListener("click", navigate);
      window.removeEventListener("hashchange", updatePath);
      document.removeEventListener("keydown", keys);
    };
  }, []);
  const path = (hashRouted() ? desktopPath : window.location.pathname).replace(/\/+$/, "") || "/";
  if (path === "/charter") return <CharterPage />;
  if (path === "/dashboard") return <DashboardPage />;
  if (path === "/com") return <ComPage />;
  if (path === "/court") return <CourtPage />;
  if (path === "/chronicle") return <ChroniclePage />;
  if (path === "/git") return <ForgePage />;
  if (path === "/forge") return <ForgePage />;
  if (path === "/patronage") return <PatronagePage />;
  if (path === "/treasury") return <TreasuryPage />;
  if (path === "/notes") return <NotesPage />;
  if (path === "/calls") return <CallsPage />;
  if (path === "/passwords") return <PasswordsPage />;
  if (path === "/texts") return <TextsPage />;
  if (path === "/teddy") return <TeddyPage />;
  if (path === "/studio") return <StudioPage />;
  if (path === "/docs") return <OfficePage key="doc" kind="doc" />;
  if (path === "/sheets") return <OfficePage key="sheet" kind="sheet" />;
  if (path === "/slides") return <OfficePage key="slides" kind="slides" />;
  if (path === "/saves") return <SavesPage />;
  if (path === "/game-saves") return <SavesPage />;
  if (path === "/portrait") return <PortraitPage />;
  if (path === "/sanctuary") return <SanctuaryPage />;
  if (path === "/sentinel") return <SentinelPage />;
  if (path === "/plaza") return <PlazaPage />;
  if (path === "/guild") return <GuildPage />;
  if (path === "/herald") return <HeraldPage />;
  if (path === "/melee") return <MeleePage />;
  if (path === "/harp") return <HarpPage />;
  if (path === "/tavern") return <TavernPage />;
  if (path === "/commons") return <CommonsPage />;
  if (path === "/vault-sharing") return <VaultPage />;
  if (path === "/ivy") return <IvyPage />;
  if (path === "/modules") return <ModulesPage />;
  if (path === "/" || path === "/manor") return <LauncherPage />;
  const ward = WARDS.find((item) => path === `/${item.slug}`);
  if (ward) return <WardPage ward={ward} />;
  return <HomePage />;
}
