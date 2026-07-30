import { useEffect, useState } from "react";
import "./App.css";
import CharterPage from "./pages/CharterPage";
import DashboardPage from "./pages/DashboardPage";
import GitPage from "./pages/GitPage";
import ComPage from "./pages/ComPage";
import PicPage from "./pages/PicPage";
import FilesPage from "./pages/FilesPage";
import VotePage from "./pages/VotePage";
import { STATUS_LABEL, WARDS } from "./data/wards";

const MANOR_URL = "https://maxwell.macksie.com";
const SIGNUP_ENDPOINT = "https://maxwell.macksie.com/api/signup";

const proof = [
  ["17", "wards in the realm"],
  ["LOCAL", "first by design"],
  ["OPEN", "source backbone"],
  ["1", "front door"],
];

function CrestMark({ size = 38 }) {
  return (
    <svg width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
      <path d="M32 4 58 12 58 30C58 47 46 57 32 62 18 57 6 47 6 30L6 12Z" fill="#080704" />
      <path d="M32 4 58 12 58 30C58 47 46 57 32 62 18 57 6 47 6 30L6 12Z" fill="none" stroke="#f5c518" strokeWidth="3" />
      <path d="M14 18 22 18 32 32 42 18 50 18 50 48 42 48 42 26 32 40 22 26 22 48 14 48Z" fill="#f5c518" />
    </svg>
  );
}

function Brand() {
  return (
    <a className="brand" href="/" aria-label="Macksie home">
      <CrestMark />
      <span>
        <strong>MACKSIE</strong>
        <small>PERSONAL INTERNET</small>
      </span>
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
      <input
        type="email"
        required
        placeholder="thy@email.here"
        value={email}
        onChange={(event) => setEmail(event.target.value)}
        aria-label="Email address"
      />
      <button className="button primary-button" type="submit" disabled={state.status === "sending"}>
        {state.status === "sending" ? "Signing the rolls…" : "Join the rolls"}
      </button>
      {state.message && (
        <p className={`form-note ${state.status === "error" ? "err" : "ok"}`}>{state.message}</p>
      )}
    </form>
  );
}

function NodePreview() {
  const [active, setActive] = useState("HOME");

  return (
    <div className="node-frame" aria-label="Concept preview of a Macksie personal node">
      <div className="node-titlebar">
        <span>MACKSIE://MAXWELL</span>
        <div><i /><i /><i /></div>
      </div>
      <div className="node-layout">
        <aside>
          <div className="node-avatar">M</div>
          {["HOME", "COM", "PIC", "GIT", "DAME"].map((item) => (
            <button
              className={active === item ? "active" : ""}
              key={item}
              onClick={() => setActive(item)}
              type="button"
            >
              {item}
            </button>
          ))}
        </aside>
        <div className="node-main">
          <div className="node-status">
            <span><i /> MAXWELL&apos;S NODE</span>
            <b>OWNED + ONLINE</b>
          </div>
          <p className="node-label">NOW VIEWING // {active}</p>
          <h3>{active === "HOME" ? "Good evening, Maxwell." : `${active} belongs here.`}</h3>
          <p className="node-copy">
            {active === "COM" && "A private line to Scarlett and the people you trust."}
            {active === "PIC" && "Family pictures stay private until you choose otherwise."}
            {active === "GIT" && "Projects travel with your Macksie identity."}
            {active === "DAME" && "Local thought first. Specialists only with permission."}
            {active === "HOME" && "Your people, messages, pictures, files, tools, and AI—one front door."}
          </p>
          <div className="node-cards">
            <article>
              <span>TRUSTED PERSON</span>
              <strong>Scarlett</strong>
              <small>private connection</small>
            </article>
            <article>
              <span>LATEST SIGNAL</span>
              <strong>Core synced</strong>
              <small>local network</small>
            </article>
          </div>
          <div className="node-command"><b>›</b><span>What would you like to do?</span><i>ASK DAME</i></div>
        </div>
      </div>
    </div>
  );
}

function HomePage() {
  useEffect(() => {
    document.title = "Macksie — Your own internet";
  }, []);

  return (
    <main className="home-page">
      <div className="browser-warning">
        <span>★ BEST BEHELD UPON THY OWN MACHINE ★</span>
        <span>NO SPIES · NO WORDPRESS · NO CORPORATE LANDLORD</span>
      </div>

      <header className="site-header">
        <Brand />
        <nav aria-label="Primary navigation">
          <a href={MANOR_URL}>Manor</a>
          <a href={`${MANOR_URL}/plaza/`}>Plaza</a>
          <a href="/charter">Charter</a>
          <a href="https://git.macksie.com">Forge</a>
          <a href="#wards">All wards</a>
        </nav>
        <a className="header-action" href={MANOR_URL}>
          Enter my lord&apos;s Keep <span>↗</span>
        </a>
      </header>

      <div className="ticker" aria-label="Macksie announcement">
        <div className="ticker-track">
          HEAR YE, HEAR YE — WELCOME TO MACKSIE ★ CEASE THY RENTING OF THY
          DIGITAL LIFE ★ THE PERSONAL INTERNET RETURNS ★ OPEN SOURCE ★ SELF
          HOSTED ★ CREATOR OWNED ★ LIGHTNING POWERED ★
        </div>
      </div>

      <section className="home-hero">
        <div className="hero-grid" aria-hidden="true" />
        <div className="hero-copy">
          <p className="kicker"><span>●</span> AN INTERNET WITH A LORD AT THE CENTER, NOT A LANDLORD</p>
          <h1>
            Your internet
            <span>should have a</span>
            <em>front door.</em>
          </h1>
          <p className="hero-intro">
            Macksie is one lightweight keep for your identity, people, messages,
            pictures, files, tools, and AI — built like the old internet felt
            (yours, weird, worth visiting) with none of the old internet&apos;s
            fragility. It starts on your own devices. It grows with you. It
            stays yours.
          </p>
          <div className="hero-actions">
            <a className="button primary-button" href={MANOR_URL}>
              Enter the first Macksie <span>↗</span>
            </a>
            <a className="button text-button" href="#system">
              See how it fits together <span>↓</span>
            </a>
          </div>
        </div>
        <div className="hero-side">
          <div className="address-card">
            <span>THE ADDRESS IS THE PERSON</span>
            <strong>maxwell.macksie.com</strong>
            <p>A profile today. A whole personal internet tomorrow.</p>
          </div>
          <div className="hero-note">
            <b>NOT ANOTHER ACCOUNT</b>
            <p>A portable identity and a node you can run, move, extend, and keep.</p>
          </div>
        </div>
      </section>

      <section className="proof-strip" aria-label="Macksie principles">
        {proof.map(([value, label]) => (
          <div key={label}><strong>{value}</strong><span>{label}</span></div>
        ))}
      </section>

      <section className="system-section" id="system">
        <div className="section-heading">
          <p className="kicker">THE PERSONAL NODE // ONE PLACE TO BEGIN</p>
          <h2>Not a super-app.<br />A backbone.</h2>
          <p>
            The essential pieces stay small. Bigger services and stronger AI
            attach when you want them, without becoming the owner of your life.
          </p>
        </div>
        <NodePreview />
      </section>

      <section className="modules-section" id="wards">
        <div className="section-heading compact">
          <p className="kicker">ONE DOOR // SEVENTEEN WARDS</p>
          <h2>Everything has a place.<br />No one Ward owns the realm.</h2>
        </div>
        <div className="module-list">
          {WARDS.map((ward, index) => (
            <a
              key={ward.slug}
              className="module-row"
              href={`${MANOR_URL}/${ward.slug}/`}
            >
              <span className="module-code">{String(index + 1).padStart(2, "0")}</span>
              <h3>{ward.name}</h3>
              <p>{ward.tagline}</p>
              <b className={`state state-${ward.status}`}>{STATUS_LABEL[ward.status]}</b>
            </a>
          ))}
        </div>
      </section>

      <section className="network-section" id="network">
        <div className="network-copy">
          <p className="kicker">THE FIRST REAL NETWORK</p>
          <h2>It starts with two people who matter.</h2>
          <p>
            Macksie begins as a father-and-daughter network: two independently
            owned identities, connected by trust — not trapped inside somebody
            else&apos;s social graph.
          </p>
          <div className="network-rule">
            <span>01</span>
            <p><strong>Private by default.</strong> A child&apos;s identity, messages, and pictures are not public product data.</p>
          </div>
          <div className="network-rule">
            <span>02</span>
            <p><strong>Useful without the cloud.</strong> Nearby devices keep communicating when the wider internet does not.</p>
          </div>
        </div>
        <div className="people-map" aria-label="Maxwell and Scarlett trusted network">
          <div className="person maxwell">
            <span>M</span><strong>MAXWELL</strong><small>owned node</small>
          </div>
          <div className="trust-line"><span>TRUSTED + ENCRYPTED</span></div>
          <div className="person scarlett">
            <span>S</span><strong>SCARLETT</strong><small>protected node</small>
          </div>
        </div>
      </section>

      <section className="treasury-section">
        <p className="kicker">SATS FLOW LIKE COIN OF THE REALM</p>
        <h2>Every corner of the realm carries a purse.</h2>
        <p className="treasury-copy">
          Treasury threads a noncustodial Lightning wallet through everything
          you touch here — a tip on a Harp track, a bounty in Patronage, a
          purchase at the Faire. The coin is always thine: hold it, spend it,
          or move it to thy own bank whenever thou please. And thy own Macksie
          network — the family and friends thou trust — help keep thy data
          backed up and thy realm standing, node by node, the more of you
          online. This is the Macksie protocol. We are rebuilding the
          internet, one keep at a time.
        </p>
      </section>

      <section className="manifesto">
        <p className="kicker">THE MACKSIE RULE</p>
        <blockquote>
          Build an internet that becomes <em>more personal</em> as it grows,
          not less.
        </blockquote>
        <div className="manifesto-grid">
          <p><b>OWN IT.</b> Thy identity, keys, work, history, and address remain thine and portable.</p>
          <p><b>RUN IT.</b> Ordinary personal devices should be enough for the essential node.</p>
          <p><b>CONNECT IT.</b> Open tools can attach through clear permissions instead of disappearing into a monolith.</p>
        </div>
      </section>

      <section className="signup-section" id="signup">
        <div>
          <p className="kicker">THE GATES ARE NOT YET OPEN, BUT THE ROLLS ARE</p>
          <h2>Be the first through the gate.</h2>
          <p>
            Signups aren&apos;t live yet. Leave thy email and my lord&apos;s
            herald will ring the moment the gates open — nothing else, no spam,
            no selling thy name to anyone.
          </p>
        </div>
        <EmailSignup source="macksie.com/homepage" />
      </section>

      <section className="build-section">
        <div>
          <p className="kicker">THE DOOR IS OPEN</p>
          <h2>We are building this in public.</h2>
        </div>
        <div className="build-copy">
          <p>
            Macksie is early, real, and open source. Explore the code, follow
            the working system, or simply visit the first profile and see where
            a person&apos;s own internet begins.
          </p>
          <div>
            <a className="button primary-button" href="https://git.macksie.com">Open Macksie Git <span>→</span></a>
            <a className="button outline-button" href={MANOR_URL}>Visit Maxwell <span>↗</span></a>
          </div>
        </div>
      </section>

      <footer>
        <Brand />
        <p>One lightweight keep for a person&apos;s own internet.</p>
        <div>
          <a href="/charter">Charter</a>
          <a href="https://git.macksie.com">Forge</a>
          <a href={MANOR_URL}>Maxwell</a>
          <a href="#wards">Wards</a>
        </div>
        <div className="footer-buttons">
          {["OPEN SOURCE", "SELF HOSTED", "LIGHTNING READY", "MADE BY HUMAN HANDS"].map((label) => (
            <span key={label}>{label}</span>
          ))}
        </div>
      </footer>
    </main>
  );
}

export default function App() {
  const path = window.location.pathname.replace(/\/+$/, "") || "/";
  if (path === "/dashboard") return <DashboardPage />;
  if (path === "/git") return <GitPage />;
  if (path === "/charter") return <CharterPage />;
  if (path === "/com") return <ComPage />;
  if (path === "/pic") return <PicPage />;
  if (path === "/files") return <FilesPage />;
  if (path === "/vote") return <VotePage />;
  return <HomePage />;
}
