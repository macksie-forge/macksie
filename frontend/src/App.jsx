import { useEffect, useState } from "react";
import "./App.css";
import CharterPage from "./pages/CharterPage";
import GitPage from "./pages/GitPage";

const modules = [
  { code: "01", name: "Profile", state: "live", detail: "Your public home, made personal again." },
  { code: "02", name: "Com", state: "building", detail: "Private messages between people you trust." },
  { code: "03", name: "Pic", state: "building", detail: "Original pictures shared on your terms." },
  { code: "04", name: "Git", state: "live", detail: "Code, projects, and history under your name." },
  { code: "05", name: "Dame", state: "local", detail: "One coordinator, from small local AI to specialists." },
  { code: "06", name: "Files", state: "next", detail: "Your documents, devices, versions, and backups." },
];

const proof = [
  ["2", "owned identities"],
  ["LOCAL", "first by design"],
  ["OPEN", "source backbone"],
  ["1", "coherent app"],
];

function Brand() {
  return (
    <a className="brand" href="/" aria-label="Macksie home">
      <span className="brand-mark">M</span>
      <span>
        <strong>MACKSIE</strong>
        <small>PERSONAL INTERNET</small>
      </span>
    </a>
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
      <header className="site-header">
        <Brand />
        <nav aria-label="Primary navigation">
          <a href="#system">The system</a>
          <a href="#network">The first network</a>
          <a href="/charter">Charter</a>
          <a href="/git">Git</a>
        </nav>
        <a className="header-action" href="https://maxwell.macksie.com">
          Visit Maxwell <span>↗</span>
        </a>
      </header>

      <section className="home-hero">
        <div className="hero-grid" aria-hidden="true" />
        <div className="hero-copy">
          <p className="kicker"><span>●</span> AN INTERNET WITH A PERSON AT THE CENTER</p>
          <h1>
            Your internet
            <span>should have a</span>
            <em>front door.</em>
          </h1>
          <p className="hero-intro">
            Macksie is one lightweight app for your identity, people, messages,
            pictures, files, tools, and AI. It starts on your devices. It grows
            with you. It stays yours.
          </p>
          <div className="hero-actions">
            <a className="button primary-button" href="https://maxwell.macksie.com">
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
            <p>Profile today. A whole personal internet tomorrow.</p>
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

      <section className="modules-section">
        <div className="section-heading compact">
          <p className="kicker">ONE DOOR // MANY ROOMS</p>
          <h2>Everything has a place.<br />Nothing owns the whole.</h2>
        </div>
        <div className="module-list">
          {modules.map((module) => (
            <article key={module.code}>
              <span className="module-code">{module.code}</span>
              <h3>{module.name}</h3>
              <p>{module.detail}</p>
              <b className={`state state-${module.state}`}>{module.state}</b>
            </article>
          ))}
        </div>
      </section>

      <section className="network-section" id="network">
        <div className="network-copy">
          <p className="kicker">THE FIRST REAL NETWORK</p>
          <h2>It starts with two people who matter.</h2>
          <p>
            Macksie begins as a father-and-daughter network: two independently
            owned identities, connected by trust—not trapped inside somebody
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

      <section className="manifesto">
        <p className="kicker">THE MACKSIE RULE</p>
        <blockquote>
          Build an internet that becomes <em>more personal</em> as it grows,
          not less.
        </blockquote>
        <div className="manifesto-grid">
          <p><b>OWN IT.</b> Your identity, keys, work, history, and address remain portable.</p>
          <p><b>RUN IT.</b> Ordinary personal devices should be enough for the essential node.</p>
          <p><b>CONNECT IT.</b> Open tools can attach through clear permissions instead of disappearing into a monolith.</p>
        </div>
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
            <a className="button primary-button" href="/git">Open Macksie Git <span>→</span></a>
            <a className="button outline-button" href="https://maxwell.macksie.com">Visit Maxwell <span>↗</span></a>
          </div>
        </div>
      </section>

      <footer>
        <Brand />
        <p>One lightweight app for a person&apos;s own internet.</p>
        <div><a href="/charter">Charter</a><a href="/git">Git</a><a href="https://maxwell.macksie.com">Maxwell</a><a href="#system">System</a></div>
      </footer>
    </main>
  );
}

export default function App() {
  const path = window.location.pathname.replace(/\/+$/, "") || "/";
  if (path === "/git") return <GitPage />;
  if (path === "/charter") return <CharterPage />;
  return <HomePage />;
}
