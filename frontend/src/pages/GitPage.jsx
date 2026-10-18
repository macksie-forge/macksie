import { useEffect, useMemo, useState } from "react";
import "../styles/GitPage.css";

const HANDLE_PATTERN = /^(?!.*--)[a-z0-9][a-z0-9-]{1,18}[a-z0-9]$/;
const RESERVED_HANDLES = new Set([
  "admin",
  "api",
  "cloud",
  "commons",
  "dame",
  "directory",
  "git",
  "relay",
  "security",
  "status",
  "support",
  "www",
]);

function normalizeHandle(value) {
  return value.toLowerCase().trim();
}

function handleError(handle) {
  if (!handle) return "";
  if (handle.length < 3 || handle.length > 20) {
    return "Use 3–20 characters.";
  }
  if (!HANDLE_PATTERN.test(handle)) {
    return "Use letters, numbers, and single internal hyphens.";
  }
  if (RESERVED_HANDLES.has(handle)) {
    return "That name is reserved for Macksie infrastructure.";
  }
  return "";
}

export default function GitPage() {
  const [handle, setHandle] = useState("");
  const normalized = normalizeHandle(handle);
  const error = useMemo(() => handleError(normalized), [normalized]);
  const personalUrl = normalized
    ? `https://${normalized}.macksie.com/git`
    : "https://you.macksie.com/git";

  useEffect(() => {
    const previousTitle = document.title;
    document.title = "Macksie Git — Code in public";
    return () => {
      document.title = previousTitle;
    };
  }, []);

  function openPersonalGit(event) {
    event.preventDefault();
    if (!normalized || error) return;
    window.location.assign(personalUrl);
  }

  return (
    <main className="git-page">
      <nav className="git-nav" aria-label="Macksie Git navigation">
        <a className="git-brand" href="/">
          <span aria-hidden="true">M</span>
          <strong>MACKSIE</strong>
        </a>
        <div className="git-nav-links">
          <a href="/forge">Forge catalog</a>
          <a href="/charter">The Charter</a>
          <a href="https://git.macksie.com/explore/repos">Explore code</a>
          <a href="https://git.macksie.com/user/login">Sign in</a>
          <a className="nav-signup" href="https://git.macksie.com/user/sign_up">
            Create account
          </a>
        </div>
      </nav>

      <section className="git-hero">
        <div className="git-hero-copy">
          <p className="git-kicker">MACKSIE GIT · CODE HOSTING</p>
          <h1>
            Code in public.
            <span>Keep your name.</span>
          </h1>
          <p className="git-intro">
            A friendly, open place to build software from your own Macksie
            address. Start private, publish when you are ready, and take your
            repositories with you.
          </p>

          <div className="git-actions">
            <a className="git-primary" href="https://git.macksie.com/user/sign_up">
              Get your Git
            </a>
            <a className="git-secondary" href="https://git.macksie.com/explore/repos">
              Browse public projects
            </a>
          </div>

          <ul className="git-trust" aria-label="Service principles">
            <li>Free public signup</li>
            <li>Private by default</li>
            <li>Portable Git repositories</li>
          </ul>
        </div>

        <aside className="git-terminal" aria-label="Example Git session">
          <div className="terminal-bar">
            <div><i /><i /><i /></div>
            <span>macksie://git</span>
            <b>GIT HOST · FORGEJO</b>
          </div>
          <div className="terminal-body">
            <p><em>$</em> git clone</p>
            <code>https://git.macksie.com/maxwell/macksie.git</code>
            <p><em>$</em> cd macksie</p>
            <p><em>$</em> git checkout -b build-the-future</p>
            <p className="terminal-success">✓ Your work. Your history. Your address.</p>
          </div>
          <div className="terminal-address">
            <small>PERSONAL GIT ADDRESS</small>
            <strong>maxwell.macksie.com/git</strong>
          </div>
        </aside>
      </section>

      <section className="handle-section">
        <div>
          <p className="git-kicker">FIND YOUR DOOR</p>
          <h2>Already have a Macksie Git username?</h2>
          <p>
            Enter it here to open the stable personal address that follows you,
            even if your Git server changes later.
          </p>
        </div>

        <form className="handle-form" onSubmit={openPersonalGit} noValidate>
          <label htmlFor="git-handle">Macksie handle</label>
          <div className={`handle-control ${error ? "has-error" : ""}`}>
            <input
              id="git-handle"
              value={handle}
              onChange={(event) => setHandle(event.target.value)}
              placeholder="your-name"
              autoCapitalize="none"
              autoComplete="username"
              spellCheck="false"
              maxLength={20}
              aria-describedby="handle-help"
              aria-invalid={Boolean(error)}
            />
            <span>.macksie.com/git</span>
          </div>
          <p id="handle-help" className={error ? "handle-error" : "handle-preview"}>
            {error || personalUrl}
          </p>
          <button type="submit" disabled={!normalized || Boolean(error)}>
            Open personal Git <span aria-hidden="true">→</span>
          </button>
        </form>
      </section>

      <section className="git-grid">
        <article>
          <span>01</span>
          <h3>Make an account</h3>
          <p>
            Choose a 3–20 character username for the shared Forgejo Git service.
          </p>
          <a href="https://git.macksie.com/user/sign_up">Open signup →</a>
        </article>
        <article>
          <span>02</span>
          <h3>Create a repository</h3>
          <p>
            Repositories begin private. Add code in the browser or push with
            ordinary Git when you are ready.
          </p>
          <a href="https://git.macksie.com/repo/create">Create repository →</a>
        </article>
        <article>
          <span>03</span>
          <h3>Publish deliberately</h3>
          <p>
            Make selected projects public for collaboration while keeping
            drafts, experiments, and family work private.
          </p>
          <a href="https://git.macksie.com/explore/repos">See public work →</a>
        </article>
      </section>

      <section className="git-modules" aria-label="Macksie Modules">
        <div>
          <p className="git-kicker">BUILD ON THE PROTOCOL</p>
          <h2>Macksie Modules — apps that speak the protocol.</h2>
          <p>
            Forge is planned as a catalog for apps that integrate with
            Macksie. Its extension registry, package signing, and install
            flow are not connected yet. Built-in Wards are available from
            the <a href="/modules">Macksie app launcher</a>; Git hosting is
            a separate service.
          </p>
        </div>
        <div className="git-grid" style={{ marginTop: 24 }}>
          <article>
            <span>⚡</span>
            <h3>Value for Value</h3>
            <p>
              Planned through Treasury. Lightning tips and value-for-value
              payments are not connected to Git or app packages today.
            </p>
          </article>
          <article>
            <span>🏪</span>
            <h3>Set-Price Sales</h3>
            <p>
              Planned through Faire. Macksie checkout and package sales are
              not available yet.
            </p>
          </article>
          <article>
            <span>🛡️</span>
            <h3>Protocol-Native</h3>
            <p>
              The target is visible permissions, signed releases, and exportable
              packages. The extension security and distribution pipeline is
              still being built.
            </p>
          </article>
        </div>
      </section>

      <section className="git-note">
        <div>
          <p className="git-kicker">BUILT ON OPEN TOOLS</p>
          <h2>A Macksie address in front. Forgejo underneath.</h2>
        </div>
        <p>
          Macksie Git currently uses a shared Forgejo server. Your personal
          Macksie URL is designed to stay stable as the system grows toward
          user-owned and self-hosted nodes.
        </p>
      </section>

      <section className="git-covenant" aria-label="The code covenant">
        <span className="git-seal" aria-hidden="true">M</span>
        <div>
          <p className="git-kicker">THE CODE COVENANT</p>
          <h2>Free the code. Keep the keys. Leave by the same open gate.</h2>
          <p>
            Build alone, form a guild, trade freely, or fork the realm. Macksie
            serves the maker; the maker does not serve the platform.
          </p>
        </div>
        <a href="/charter">Read the Founding Charter →</a>
      </section>

      <footer className="git-footer">
        <a className="git-brand" href="/">
          <span aria-hidden="true">M</span>
          <strong>MACKSIE</strong>
        </a>
        <p>One lightweight app for a person&apos;s own internet.</p>
        <a href="https://git.macksie.com">Open Macksie Git ↗</a>
      </footer>
    </main>
  );
}
