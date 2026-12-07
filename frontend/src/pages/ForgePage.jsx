import { useCallback, useEffect, useState } from "react";
import { FiArrowUpRight, FiBox, FiCode, FiFileText, FiFolder, FiKey, FiLock, FiShield } from "react-icons/fi";
import MacksieShell from "../components/MacksieShell";
import { useManorState } from "../hooks/useManorState";
import { WARDS } from "../data/wards";
import { isEmbedded, wardStateLabel } from "../embedded";
import { WardIcon } from "../components/MacksieShell";
import { coreBaseUrl } from "../api/coreClient";
import {
  createForgeRepo,
  createGitToken,
  forgeCloneUrl,
  getForgeFile,
  getForgeReadme,
  getForgeTree,
  listForgeRepos,
  listGitTokens,
  revokeGitToken,
} from "../api/forge";
import "../styles/ForgePage.css";
import ThreadComments from "../components/ThreadComments";
import XuEmpty from "../components/XuEmpty";

const BUILD_STEPS = [
  { icon: FiCode, title: "Package format", text: "A portable manifest that declares its author, version, source, and supported Macksie APIs." },
  { icon: FiShield, title: "Permission review", text: "Show the data and actions an extension requests before a person chooses to connect it." },
  { icon: FiLock, title: "Safe updates", text: "Verify signed releases, isolate extension failures, and give people a clear way to remove or roll back an app." },
];

function RepoBrowser({ repo, onNotice }) {
  const [path, setPath] = useState("");
  const [entries, setEntries] = useState(null);
  const [file, setFile] = useState(null);
  const [readme, setReadme] = useState(null);

  const loadTree = useCallback(async (nextPath) => {
    try {
      const data = await getForgeTree(repo.owner, repo.name, nextPath);
      setEntries(data.entries || []);
      setPath(nextPath);
      setFile(null);
    } catch (error) {
      onNotice(error.message);
    }
  }, [repo, onNotice]);

  useEffect(() => {
    setReadme(null);
    loadTree("");
    getForgeReadme(repo.owner, repo.name).then(setReadme).catch(() => setReadme(null));
  }, [repo, loadTree]);

  async function openFile(entry) {
    try {
      setFile(await getForgeFile(repo.owner, repo.name, entry.path));
    } catch (error) {
      onNotice(error.message);
    }
  }

  const crumbs = path ? path.split("/") : [];
  return <div className="forge-browser">
    <div className="forge-browser-head">
      <strong>{repo.owner}/{repo.name}</strong>
      <span className="forge-clone">git clone {forgeCloneUrl(coreBaseUrl(), repo)}</span>
    </div>
    <nav className="forge-crumbs" aria-label="Repository path">
      <button type="button" onClick={() => loadTree("")}>root</button>
      {crumbs.map((part, index) => (
        <button key={index} type="button" onClick={() => loadTree(crumbs.slice(0, index + 1).join("/"))}>/ {part}</button>
      ))}
    </nav>
    {file ? (
      <div className="forge-file">
        <div className="forge-file-head"><FiFileText /> {file.path} <span>{file.size} bytes</span></div>
        {file.binary
          ? <p>This file is binary; the Forge shows its size but does not render it.</p>
          : <pre>{file.text}</pre>}
      </div>
    ) : entries === null ? <p>Loading files…</p> : entries.length === 0 ? (
      <XuEmpty className="xu-empty--compact" text="No files yet — this repo has no commits. Push to it with git and they will stand here." />
    ) : (
      <ul className="forge-tree">
        {entries.map((entry) => (
          <li key={entry.path}>
            {entry.kind === "dir"
              ? <button type="button" onClick={() => loadTree(entry.path)}><FiFolder /> {entry.name}/</button>
              : <button type="button" onClick={() => openFile(entry)}><FiFileText /> {entry.name}{entry.size != null ? <span> {entry.size} bytes</span> : null}</button>}
          </li>
        ))}
      </ul>
    )}
    <ThreadComments surface="forge" first={repo.owner} second={repo.name} />
    {readme?.html ? (
      <article className="forge-readme">
        <h3>{readme.path}</h3>
        {/* The Core renders the README itself: markdown escaped
            first, then shaped — no raw HTML from a repo reaches
            this page unescaped. */}
        <div dangerouslySetInnerHTML={{ __html: readme.html }} />
      </article>
    ) : null}
  </div>;
}

export default function ForgePage() {
  const manor = useManorState();
  useEffect(() => { document.title = "Forge — Macksie"; }, []);
  const online = manor.data.health?.status === "ok";

  const [repos, setRepos] = useState(null);
  const [selected, setSelected] = useState(null);
  const [notice, setNotice] = useState("");
  const [repoForm, setRepoForm] = useState({ name: "", description: "", visibility: "private" });
  const [tokens, setTokens] = useState(null);
  const [tokenLabel, setTokenLabel] = useState("");
  const [tokenRepos, setTokenRepos] = useState([]);
  const [freshToken, setFreshToken] = useState("");

  const loadRepos = useCallback(async () => {
    try {
      setRepos(await listForgeRepos());
    } catch (error) {
      setRepos(null);
      setNotice(error.message);
    }
  }, []);

  const loadTokens = useCallback(async () => {
    try {
      const data = await listGitTokens();
      setTokens(data.tokens || []);
    } catch {
      setTokens(null);
    }
  }, []);

  useEffect(() => { loadRepos(); loadTokens(); }, [loadRepos, loadTokens]);

  async function submitRepo(event) {
    event.preventDefault();
    setNotice("");
    try {
      const repo = await createForgeRepo(repoForm);
      setRepoForm({ name: "", description: "", visibility: "private" });
      await loadRepos();
      setSelected(repo);
    } catch (error) {
      setNotice(error.message);
    }
  }

  async function submitToken(event) {
    event.preventDefault();
    setNotice("");
    try {
      const created = await createGitToken(tokenLabel, tokenRepos);
      setFreshToken(created.token || "");
      setTokenLabel("");
      setTokenRepos([]);
      await loadTokens();
    } catch (error) {
      setNotice(error.message);
    }
  }

  async function revoke(id) {
    setNotice("");
    try {
      await revokeGitToken(id);
      await loadTokens();
    } catch (error) {
      setNotice(error.message);
    }
  }

  const repoRow = (repo) => (
    <li key={repo.id}>
      <button type="button" className="forge-repo-row" onClick={() => setSelected(repo)}>
        <span><strong>{repo.owner}/{repo.name}</strong>{repo.description ? <small>{repo.description}</small> : null}</span>
        <i>{repo.visibility === "public" ? "PUBLIC" : "PRIVATE"}</i>
      </button>
    </li>
  );

  return <MacksieShell activeWard="forge" className="forge-page" identity={manor.data.identity} nodeName={manor.data.identity?.node_name || manor.data.device?.device_name} online={online} peerCount={Array.isArray(manor.data.mesh) ? manor.data.mesh.length : 0} onRefresh={manor.refresh} title="Forge">
    <header className="forge-heading"><div><span>APPS · EXTENSIONS · OPEN TOOLS</span><h1>Forge</h1><p>Discover the tools in your Macksie home and see how the open app ecosystem is taking shape.</p></div><FiBox aria-hidden="true"/></header>
    <section className="forge-status-card"><span className="forge-status-pill">EXTENSION CATALOG · IN DEVELOPMENT</span><h2>Your Wards are ready to explore.</h2><p>The built-in Wards are Macksie’s first apps. A third-party extension catalog and install flow are not connected yet, so this page does not offer downloads or run outside code.</p><a href="/modules">Browse built-in apps <FiArrowUpRight/></a></section>
    <section className="forge-apps"><header><div><span>BUILT INTO MACKSIE</span><h2>18 Wards</h2></div><a href="/modules">Open app launcher ↗</a></header><div>{WARDS.map(ward => <a href={`/${ward.slug}`} key={ward.slug} className={`forge-app forge-app--${ward.status}`}><WardIcon ward={ward.slug}/><span><strong>{ward.name}</strong><small>{ward.tagline}</small></span><i>{wardStateLabel(ward, isEmbedded()) === "Open" ? "OPEN" : ward.status === "foretold" ? "PLANNED" : "IN DEVELOPMENT"}</i></a>)}</div></section>
    <section className="forge-build"><header><span>WHAT A TRUSTWORTHY CATALOG NEEDS</span><h2>Built for tools you can inspect and leave.</h2></header><div>{BUILD_STEPS.map(({ icon: Icon, title, text }) => <article key={title}><Icon/><strong>{title}</strong><p>{text}</p></article>)}</div></section>
    <section className="forge-repos">
      <header><div><span>CODE HOSTING · ON THIS CORE</span><h2>Repositories</h2></div><FiCode aria-hidden="true"/></header>
      <p>Your repos live in this Core, under your own name — browse them here, or clone and push with ordinary git. Nothing about a repo sends you to another service.</p>
      {notice ? <p className="forge-notice" role="alert">{notice}</p> : null}
      {repos === null ? <p>Repositories are not answering right now — sign in and make sure your Core is online, then refresh.</p> : <>
        <h3>Your repositories</h3>
        {repos.mine?.length ? <ul className="forge-repo-list">{repos.mine.map(repoRow)}</ul> : <p>You keep no repos yet. Found one below.</p>}
        <h3>Public repositories</h3>
        {repos.public?.length ? <ul className="forge-repo-list">{repos.public.map(repoRow)}</ul> : <XuEmpty className="xu-empty--compact" text="No public repos stand in this Forge yet." />}
        {selected ? <RepoBrowser repo={selected} onNotice={setNotice} /> : null}
        <form className="forge-create" onSubmit={submitRepo}>
          <h3>Found a repository</h3>
          <label>Name<input value={repoForm.name} onChange={(event) => setRepoForm({ ...repoForm, name: event.target.value })} required maxLength={64} placeholder="my-project" /></label>
          <label>Description<input value={repoForm.description} onChange={(event) => setRepoForm({ ...repoForm, description: event.target.value })} maxLength={500} placeholder="What this repo is for" /></label>
          <label>Visibility<select value={repoForm.visibility} onChange={(event) => setRepoForm({ ...repoForm, visibility: event.target.value })}><option value="private">Private — only you can see it</option><option value="public">Public — any member may read and clone it</option></select></label>
          <button type="submit">Create repository</button>
        </form>
      </>}
    </section>
    <section className="forge-repos">
      <header><div><span>GIT ACCESS · THIS CORE ONLY</span><h2>Git tokens</h2></div><FiKey aria-hidden="true"/></header>
      <p>A git token is a long-lived password for git alone: use your member name and the token when git asks. It opens nothing else in Macksie, and revoking it stops git access at once — your session and password are untouched. You may also limit a token to named repositories below; outside those it does not work at all.</p>
      {freshToken ? <div className="forge-fresh-token"><strong>Your new git token — copy it now, it is shown only once:</strong><code>{freshToken}</code></div> : null}
      {tokens === null ? <p>Git tokens are not answering right now.</p> : tokens.length === 0 ? <XuEmpty className="xu-empty--compact" text="No git tokens yet." /> : (
        <ul className="forge-repo-list">{tokens.map((token) => (
          <li key={token.id} className="forge-token-row">
            <span><strong>{token.label || "Git token"}</strong><small>Created {new Date(token.created_at * 1000).toLocaleDateString()}{token.last_used_at ? ` · Last used ${new Date(token.last_used_at * 1000).toLocaleDateString()}` : " · Never used"}</small><small>{token.repos?.length ? `Only for ${token.repos.join(", ")}` : "For all your repositories"}</small></span>
            <button type="button" onClick={() => revoke(token.id)}>Revoke</button>
          </li>
        ))}</ul>
      )}
      <form className="forge-create" onSubmit={submitToken}>
        <label>Label<input value={tokenLabel} onChange={(event) => setTokenLabel(event.target.value)} maxLength={80} placeholder="e.g. Laptop git" /></label>
        {repos?.mine?.length ? (
          <fieldset className="forge-token-scope">
            <legend>Limit to repositories — optional; leave every box unticked and the token works on all your repositories</legend>
            {repos.mine.map((repo) => (
              <label key={repo.id}>
                <input type="checkbox" checked={tokenRepos.includes(repo.name)} onChange={(event) => setTokenRepos(event.target.checked ? [...tokenRepos, repo.name] : tokenRepos.filter((name) => name !== repo.name))} />
                {repo.owner}/{repo.name}
              </label>
            ))}
          </fieldset>
        ) : null}
        <button type="submit">Create git token</button>
      </form>
    </section>
    <footer className="forge-boundary">Extension signing, capability enforcement, sandboxing, user submissions, installation, updates, and rollback still need implementation. No extension is installed or executed from this page. Repositories and git tokens above are served by your own Core.</footer>
  </MacksieShell>;
}
