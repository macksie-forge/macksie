import { useEffect } from "react";
import "../styles/CharterPage.css";

const articles = [
  ["I", "The Sovereignty of the Person", "No soul is a tenant in another lord’s machine.", [
    "Every person is sovereign over their identity, conscience, voice, devices, and lawful work. Macksie exists to enlarge that sovereignty, never to rent it back as a subscription.",
    "No Crown, company, moderator, algorithm, or machine intelligence may quietly become the owner of a person. Authority must be named, narrow, visible, and revocable.",
  ]],
  ["II", "The Right to Own Thy Stuff", "What is thine shall remain thine.", [
    "A person owns their keys, identity, files, photographs, messages, social graph, creative work, purchase records, and canonical publications. Hosting is stewardship, not confiscation.",
    "Every essential holding shall be exportable. A person may leave a host, move a node, cross a border, or rebuild after disaster without begging an overlord for their life back.",
  ]],
  ["III", "Speech, Attention, and Association", "Speak freely. Listen freely. Depart freely.", [
    "Macksie favors wide freedom of thought, expression, satire, dissent, belief, unbelief, art, argument, and unpopular opinion. Peaceful words do not become forbidden merely because a Crown dislikes them.",
    "Freedom to speak creates no claim upon another person’s attention, inbox, room, device, or private property. Every person may mute, block, leave, refuse, or decline association without permission.",
  ]],
  ["IV", "The Sanctity of the Private Chamber", "A locked door is not an admission of guilt.", [
    "Private messages, family photographs, keys, drafts, locations, trusted relationships, and backups are private by default. Systems shall collect as little as they reasonably can and retain it no longer than needed.",
    "A person may use a public name, a private name, or a room-scoped Troll mask. Pseudonymity is a shield for participation, not a license to threaten, exploit, stalk, or expose another person.",
  ]],
  ["V", "The Liberation of the Code", "Free the code, and no gatekeeper can bury the road.", [
    "The essential Macksie backbone shall remain open source, inspectable, self-hostable, repairable, and free for basic self-hosting. Security shall not depend upon secrecy of the machinery.",
    "People may study, adapt, fork, improve, and redistribute the open system under its licenses. Macksie shall prefer open protocols and honest adapters over cages disguised as convenience.",
  ]],
  ["VI", "Small Crowns and Local Rule", "A Crown governs a room, never the realm of all people.", [
    "A room may establish a King or Queen as founder or elected custodian. Its charter names the Crown’s powers, limits, duration, succession, emergency authority, and means of recall.",
    "Knights and Dames may moderate; Scribes keep records; Heralds announce; Wardens protect high-risk spaces; Jesters keep the court human. Every office is scoped, reviewable, and revocable.",
    "A local government may be strict, loose, strange, solemn, political, profane, or quiet. People remain free to join, leave, block, fork, or refuse federation with it.",
  ]],
  ["VII", "Blocks, Courts, and Due Process", "A boundary is personal. A punishment requires process.", [
    "Every account shall plainly show how many distinct valid accounts currently block it. The number is a safety signal, not a conviction, caste, rank, or automatic sentence. Blocker identities remain private.",
    "Personal blocks require no trial. Community punishments must cite a rule, jurisdiction, duration, and public explanation, with protected evidence and an appeal where the charter promises one.",
  ]],
  ["VIII", "The Troll’s Mask", "A mask may hide a face; it shall not erase responsibility.", [
    "A regular account may hold a separate, persistent Troll persona for public rooms. The public shall not be shown which named person owns that Troll.",
    "Trolls may speak, vote when eligible, earn room-scoped standing, report, block, appeal, and hold office where a charter permits. They are neither a lower class nor exempt from room rules.",
  ]],
  ["IX", "The Right of Exit, Fork, and Federation", "No realm shall possess the only bridge.", [
    "Nodes join voluntarily. A node may accept, limit, pause, or refuse federation. A community may fork its code or charter. A person may move without surrendering the history and identity they own.",
    "There shall be no master switch by which one ruler can silence every Macksie. Convenience may be shared; ultimate custody remains distributed among people and their chosen keepers.",
  ]],
  ["X", "The Lantern in Hard Places", "When the great roads fail, keep a smaller road alive.", [
    "Macksie shall be light enough for ordinary hardware and useful under weak bandwidth, outages, poverty, disaster, censorship, and conflict. Local actions should work first; trusted devices synchronize when a path returns.",
    "Nearby networks, temporary relays, portable nodes, store-and-forward delivery, and carried archives may preserve communication and knowledge when distant infrastructure is unavailable.",
    "Macksie shall never promise impossible range, perfect anonymity, or safety from physical seizure. It shall publish honest limits, practical defenses, and tools people can understand before danger comes.",
  ]],
  ["XI", "No Empire in the Machine", "Convenience may serve; it shall not rule.", [
    "Hosting, backup, relays, directories, and professional service may exist, but remain optional and never make central infrastructure the permanent owner of identity or private life.",
    "No hidden social-credit score shall combine blocks, wealth, beliefs, votes, friends, purchases, or machine predictions into a universal measure of human worth.",
    "Dame and every future intelligence remain servants with explicit authority. Greater intelligence never grants greater power by itself.",
  ]],
  ["XII", "The Shield of the Vulnerable", "Liberty survives only when power cannot hunt the defenseless.", [
    "Children, families, survivors, and people at unusual risk receive strong defaults, understandable controls, minimal exposure, and boundaries popularity cannot vote away.",
    "Protection shall not become an excuse for universal surveillance. Evidence access remains narrow, accountable, purpose-limited, and short-lived where practical.",
  ]],
  ["XIII", "The Voluntary Commons", "A gift compelled is tribute, not fellowship.", [
    "People may voluntarily contribute storage, bandwidth, computation, relays, moderation, code, art, money, or time. The giver chooses limits and may withdraw future participation.",
    "The Commons shall protect contributed machines from unknown execution and protect stored material with encryption, separation, verification, quotas, and repair.",
  ]],
  ["XIV", "The Amendment Ledger", "Remember the old words; add the new words in daylight.", [
    "This Genesis Charter shall never be silently edited, replaced, or erased. Its original text, date, and hash shall remain permanently readable.",
    "Amendments may clarify, extend, or supersede an article only through a numbered proposal, public deliberation, declared eligibility, meaningful notice, secret ballot, and supermajority.",
    "Every adopted amendment is appended with its full text, result, effective date, and signatures. Repeal adds another record; it does not rewrite history.",
  ]],
];

const offices = [
  ["♛", "King or Queen", "A room’s constrained custodian—not monarch of Macksie."],
  ["♞", "Knights and Dames", "Moderators who protect boundaries and answer to the charter."],
  ["✒", "Scribes and Heralds", "Keep the record, explain decisions, and announce the court’s work."],
  ["⛨", "Wardens", "Handle grave safety matters without turning protection into surveillance."],
  ["☻", "Trolls and Jesters", "Pseudonymous citizens and culture-makers, equal beneath the charter."],
];

function Brand() {
  return <a className="charter-brand" href="/"><span>M</span><b>MACKSIE</b><small>FOUNDING CHARTER</small></a>;
}

export default function CharterPage() {
  useEffect(() => {
    const old = document.title;
    document.title = "The Founding Charter of Macksie";
    return () => { document.title = old; };
  }, []);

  return (
    <main className="charter-page">
      <nav className="charter-nav">
        <Brand />
        <div><a href="#covenant">Covenant</a><a href="#articles">Articles</a><a href="#amendments">Amendments</a><a href="/">Return home</a></div>
      </nav>

      <header className="charter-hero">
        <div className="hero-sigil" aria-hidden="true"><i>♛</i><strong>M</strong><i>⚿</i></div>
        <p className="rune">PROCLAIMED IN THE YEAR 2026 // GENESIS EDITION</p>
        <h1>The Founding Charter <em>of Macksie</em></h1>
        <p className="declaration">Let every person keep their name, their keys, their work, their memories, their machines, and their right to walk away.</p>
        <p className="maxim">◆ NO OVERLORDS · SMALL CROWNS · FREE PEOPLE · OPEN CODE ◆</p>
        <a className="unroll" href="#preamble">Unroll the Charter ↓</a>
      </header>

      <section className="parchment preamble" id="preamble">
        <div className="flourish">❦</div><p className="rune dark">THE PREAMBLE</p>
        <h2>We build no new empire.</h2>
        <div>
          <p className="dropcap">We have watched the common roads of the internet become toll roads. Our letters, friendships, photographs, music, labor, identities, and histories have gathered inside distant keeps whose owners may change the rules, raise the price, sell the map, lock the gate, or banish a person from their own life.</p>
          <p>Therefore we establish Macksie: one lightweight backbone for a person’s own internet. Not a kingdom above all kingdoms, but a way for people to keep their own small keeps, cross trustworthy bridges, gather in self-governing rooms, and carry what is theirs.</p>
          <p>We choose individual liberty with personal responsibility; privacy without impunity; open code without hidden masters; local government without global dominion; voluntary cooperation without tribute; and resilient communication without dishonest promises.</p>
          <p>Let rulers be near enough to question, powers small enough to revoke, systems open enough to inspect, and doors plentiful enough to leave.</p>
        </div>
        <span className="thus">Thus is the covenant begun.</span>
      </section>

      <section className="covenant" id="covenant">
        <header className="section-head"><p className="rune">THE FOUR GREAT SEALS</p><h2>The covenant in plain speech.</h2><p>Medieval names. Modern rights. No mystery about who holds power.</p></header>
        <div className="seal-grid">
          <article><b>⚿</b><small>I · THE KEY</small><h3>Own thy identity.</h3><p>Your keys and name are not company property.</p></article>
          <article><b>⌂</b><small>II · THE KEEP</small><h3>Own thy place.</h3><p>Your node is your home, with doors you control.</p></article>
          <article><b>⚖</b><small>III · THE COURT</small><h3>Govern locally.</h3><p>Small charters, limited offices, votes, recall, and exit.</p></article>
          <article><b>⌘</b><small>IV · THE CODE</small><h3>Free the machinery.</h3><p>Inspect it, repair it, fork it, share it, improve it.</p></article>
        </div>
      </section>

      <section className="articles" id="articles">
        <header className="section-head"><p className="rune">THE GENESIS ARTICLES</p><h2>Fourteen laws against the return of the overlord.</h2><p>The original words remain visible forever. Amendments may add to the law, but history shall not be quietly rewritten.</p></header>
        <div className="article-list">
          {articles.map(([number, title, motto, text]) => (
            <article key={number}>
              <aside><small>ARTICLE</small><strong>{number}</strong></aside>
              <div><em>{motto}</em><h3>{title}</h3>{text.map((p) => <p key={p}>{p}</p>)}</div>
            </article>
          ))}
        </div>
      </section>

      <section className="court">
        <header className="section-head"><p className="rune">THE LITTLE COURTS</p><h2>Titles with duties. Never titles above rights.</h2></header>
        <div className="offices">{offices.map(([icon, title, text]) => <article key={title}><b>{icon}</b><div><h3>{title}</h3><p>{text}</p></div></article>)}</div>
        <blockquote>“The Crown may keep the room. The Crown may never own the people.”<cite>— The Rule of Small Crowns</cite></blockquote>
      </section>

      <section className="frontier">
        <div><p className="rune">THE LANTERN NETWORK</p><h2>When a distant empire turns off a road, keep a smaller road alive.</h2>
          <p>A Macksie node can keep local identity, messages, files, rooms, and knowledge useful when the cloud is unreachable. Nearby devices, temporary relays, portable servers, and store-and-forward paths can reconnect communities when ordinary infrastructure is weak or disrupted.</p>
          <p>In rural places, poor countries, disasters, censorship, and war zones, modest machines in many hands can preserve more agency than one magnificent machine behind one gate.</p>
          <aside><b>THE HONEST LIMIT</b>Macksie cannot create radio range from nothing, guarantee safety under physical capture, or defeat every censor. It can reduce single points of control and give people practical, inspectable tools before the road fails.</aside>
        </div>
        <div className="lantern" aria-hidden="true"><i /><i /><span>KEEP</span><span>RELAY</span><span>ROOM</span><span>ARCHIVE</span><strong>☼</strong><small>ONE LIGHT<br />CALLS ANOTHER</small></div>
      </section>

      <section className="parchment amendments" id="amendments">
        <p className="rune dark">THE AMENDMENT LEDGER</p><h2>The Charter remembers.</h2>
        {[["ORIGINAL", "The Genesis Charter is immutable. Its public hash and original text remain readable in every future edition."], ["PROPOSAL", "Every amendment states exactly what it changes, who may vote, the notice period, quorum, threshold, and effective date."], ["RATIFICATION", "Genesis amendments require public deliberation, a secret ballot, and at least two-thirds approval among eligible participants, with quorum declared before voting."], ["RECORD", "The full amendment, result, date, and signatures are appended. Repeal adds another record. Nothing disappears down a memory hole."]].map(([name, text]) => <article key={name}><b>{name}</b><p>{text}</p></article>)}
        <div className="ledger-empty"><span>AMENDMENTS RATIFIED</span><strong>NONE</strong><small>The Genesis text stands unaltered.</small></div>
      </section>

      <section className="proclamation">
        <div className="wax">M</div><p className="rune">THE FOUNDING PROCLAMATION</p>
        <h2>Build your keep. Light your lantern. Mind your own business. Help your neighbor. Free the code.</h2>
        <p>Let Macksie begin with Maxwell and Scarlett, then belong to every person willing to keep a node, cross a voluntary bridge, improve the commons, or defend another person’s right to do the same.</p>
        <small>FIRST PROCLAIMED BY MAXWELL · OPEN TO EVERY FUTURE KEEPER · 2026</small>
        <div><a href="/git">Build in public</a><a href="/">Enter Macksie</a></div>
      </section>

      <footer className="charter-footer"><Brand /><p>Genesis Edition · 2026 · Amendment Ledger: Empty</p><a href="#preamble">Return to the beginning ↑</a></footer>
    </main>
  );
}
