import { useEffect } from "react";
import { FiArrowUpRight, FiBox, FiCode, FiLock, FiShield } from "react-icons/fi";
import MacksieShell from "../components/MacksieShell";
import { useManorState } from "../hooks/useManorState";
import { WARDS } from "../data/wards";
import { WardIcon } from "../components/MacksieShell";
import "../styles/ForgePage.css";

const BUILD_STEPS = [
  { icon: FiCode, title: "Package format", text: "A portable manifest that declares its author, version, source, and supported Macksie APIs." },
  { icon: FiShield, title: "Permission review", text: "Show the data and actions an extension requests before a person chooses to connect it." },
  { icon: FiLock, title: "Safe updates", text: "Verify signed releases, isolate extension failures, and give people a clear way to remove or roll back an app." },
];

export default function ForgePage() {
  const manor = useManorState();
  useEffect(() => { document.title = "Forge — Macksie"; }, []);
  const online = manor.data.health?.status === "ok";
  return <MacksieShell activeWard="forge" className="forge-page" identity={manor.data.identity} nodeName={manor.data.identity?.node_name || manor.data.device?.device_name} online={online} peerCount={Array.isArray(manor.data.mesh) ? manor.data.mesh.length : 0} onRefresh={manor.refresh} title="Forge">
    <header className="forge-heading"><div><span>APPS · EXTENSIONS · OPEN TOOLS</span><h1>Forge</h1><p>Discover the tools in your Macksie home and see how the open app ecosystem is taking shape.</p></div><FiBox aria-hidden="true"/></header>
    <section className="forge-status-card"><span className="forge-status-pill">EXTENSION CATALOG · IN DEVELOPMENT</span><h2>Your Wards are ready to explore.</h2><p>The built-in Wards are Macksie’s first apps. A third-party extension catalog and install flow are not connected yet, so this page does not offer downloads or run outside code.</p><a href="/modules">Browse built-in apps <FiArrowUpRight/></a></section>
    <section className="forge-apps"><header><div><span>BUILT INTO MACKSIE</span><h2>18 Wards</h2></div><a href="/modules">Open app launcher ↗</a></header><div>{WARDS.map(ward => <a href={`/${ward.slug}`} key={ward.slug} className={`forge-app forge-app--${ward.status}`}><WardIcon ward={ward.slug}/><span><strong>{ward.name}</strong><small>{ward.tagline}</small></span><i>{ward.status === "foretold" ? "PLANNED" : "IN DEVELOPMENT"}</i></a>)}</div></section>
    <section className="forge-build"><header><span>WHAT A TRUSTWORTHY CATALOG NEEDS</span><h2>Built for tools you can inspect and leave.</h2></header><div>{BUILD_STEPS.map(({ icon: Icon, title, text }) => <article key={title}><Icon/><strong>{title}</strong><p>{text}</p></article>)}</div></section>
    <section className="forge-git"><div><FiCode/><span><small>OPEN SOURCE DEVELOPMENT</small><strong>Macksie Git</strong></span></div><p>Code hosting is a separate service powered by Forgejo. Use it to browse or host repositories; Git accounts and repositories are not Macksie extensions.</p><a href="https://git.macksie.com/explore/repos" target="_blank" rel="noreferrer">Explore repositories <FiArrowUpRight/></a></section>
    <footer className="forge-boundary">Extension signing, capability enforcement, sandboxing, user submissions, installation, updates, and rollback still need implementation. No extension is installed or executed from this page.</footer>
  </MacksieShell>;
}
