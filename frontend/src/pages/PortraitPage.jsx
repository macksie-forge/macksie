import { useEffect, useState } from "react";
import {
  FiAward, FiCamera, FiCheck, FiEdit3, FiEye, FiHeart, FiImage, FiLock,
  FiMapPin, FiMusic, FiPhone, FiPlus, FiShield, FiUsers, FiX,
} from "react-icons/fi";
import MacksieShell from "../components/MacksieShell";
import { useManorState } from "../hooks/useManorState";
import { usePortraitProfile } from "../hooks/usePortraitProfile";
import { getMyBackupStatus, backupWords } from "../api/backup";
import { addCopyPlace, getCopies, libraryWords, removeCopyPlace, verifyCopies } from "../api/copies";
import { addPhone, fetchPhone, removePhone, verifyPhone } from "../api/phone";
import { PIC_ALBUM_READ_CAPABILITY, usePortraitGallery } from "../hooks/usePortraitGallery";
import "../styles/PortraitPage.css";
import { XuMark } from "../components/XuEmpty";

const AUDIENCE_LABELS = {
  public: "Public profile",
  kin: "Trusted Kin",
  private: "Only me",
};

function formatCopied(bytes) {
  const n = Number(bytes) || 0;
  if (n < 1024) return `${n} bytes`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / (1024 * 1024)).toFixed(1)} MB`;
}

function PortraitPanel({ icon: Icon, title, meta, children, className = "" }) {
  return (
    <section className={`portrait-panel ${className}`.trim()}>
      <header><span><Icon />{title}</span>{meta && <small>{meta}</small>}</header>
      {children}
    </section>
  );
}

function ProfileEditor({ initial, onSave, onClose }) {
  const [draft, setDraft] = useState(initial);
  const update = (field) => (event) => setDraft((current) => ({ ...current, [field]: event.target.value }));
  return (
    <form className="portrait-editor" onSubmit={(event) => { event.preventDefault(); onSave(draft); onClose(); }}>
      <div className="portrait-editor-heading"><strong>Edit Portrait</strong><button type="button" onClick={onClose} aria-label="Close profile editor"><FiX /></button></div>
      <label>Display name<input value={draft.displayName} onChange={update("displayName")} maxLength={80} /></label>
      <label>Headline<input value={draft.headline} onChange={update("headline")} maxLength={160} placeholder="Say what this place is for" /></label>
      <label>About<textarea value={draft.about} onChange={update("about")} maxLength={1200} rows={5} placeholder="Write in your own words" /></label>
      <label>Location<input value={draft.location} onChange={update("location")} maxLength={120} placeholder="Optional" /></label>
      <label>Default audience<select value={draft.audience} onChange={update("audience")}><option value="public">Public profile</option><option value="kin">Trusted Kin</option><option value="private">Only me</option></select></label>
      <p><FiShield /> Saves to this identity’s local Core. The audience is a preference; publication and Kin grants remain separate actions.</p>
      <button className="portrait-save" type="submit"><FiCheck />Save to Core</button>
    </form>
  );
}

function GalleryPanel({ gallery }) {
  const [selection, setSelection] = useState(null);
  const [visibility, setVisibility] = useState("private");
  const [notice, setNotice] = useState(null);

  async function submit(event) {
    event.preventDefault();
    if (!selection) return;
    setNotice(null);
    try {
      await gallery.upload(selection, visibility);
      setSelection(null);
      event.currentTarget.reset();
      setNotice({ kind: "ok", text: visibility === "public" ? "Published on this Portrait." : "Stored privately in Vault; not published." });
    } catch (error) {
      setNotice({ kind: "error", text: error.message });
    }
  }

  return (
    <PortraitPanel icon={FiImage} title="Gallery" meta={gallery.files == null ? "State unknown" : `${gallery.published.length} published`} className="portrait-gallery">
      {gallery.published.length > 0 ? <div className="portrait-gallery-grid">{gallery.published.map((file) => gallery.images[file.file_id] ? <figure key={file.file_id}><img src={gallery.images[file.file_id]} alt={file.file_name} /><figcaption>{file.file_name}</figcaption></figure> : <div className="portrait-image-unavailable" key={file.file_id}><FiImage /><span>{file.file_name}</span></div>)}</div> : <div className="portrait-empty"><XuMark /><strong>{gallery.files == null ? "Gallery unavailable" : "No pictures published"}</strong><p>{gallery.error || "Private Vault images remain hidden until you explicitly publish them."}</p></div>}
      <form className="portrait-upload" onSubmit={submit}><label><FiCamera /><span>{selection?.name || "Choose an image"}</span><input type="file" accept="image/*" onChange={(event) => setSelection(event.target.files?.[0] || null)} /></label><select value={visibility} onChange={(event) => setVisibility(event.target.value)} aria-label="Image visibility"><option value="private">Keep private in Vault</option><option value="public">Publish on Portrait</option></select><button type="submit" disabled={!selection || gallery.uploading}>{gallery.uploading ? "Storing…" : visibility === "public" ? "Publish" : "Store privately"}</button>{notice && <p className={notice.kind}>{notice.text}</p>}</form>
      <small className="portrait-gallery-boundary"><FiLock />Publishing is separate from private Kin album grants. No private Vault image appears here automatically.</small>
    </PortraitPanel>
  );
}

function PrivateAlbumsPanel({ gallery, relationships, ownerIdentity }) {
  const [title, setTitle] = useState("");
  const [selectedFiles, setSelectedFiles] = useState([]);
  const [share, setShare] = useState({ albumId: "", audience: "", device: "" });
  const [notice, setNotice] = useState(null);
  const privateImages = Array.isArray(gallery.files) ? gallery.files.filter((file) => file.visibility === "private" && file.content_type?.startsWith("image/")) : [];
  const active = Array.isArray(relationships) ? relationships.filter((item) => String(item.state).toLowerCase() === "active") : [];
  const revoked = new Set((gallery.revocations || []).map((item) => item.grant_id));
  const albumGrants = (gallery.grants || []).filter((grant) => grant.capability === PIC_ALBUM_READ_CAPABILITY && grant.resource_id?.startsWith("pic.album/"));

  async function create(event) {
    event.preventDefault();
    setNotice(null);
    try {
      await gallery.createAlbum(title, selectedFiles);
      setTitle("");
      setSelectedFiles([]);
      setNotice({ kind: "ok", text: "Private album created. No one else has access until an exact Kin grant is issued." });
    } catch (error) { setNotice({ kind: "error", text: error.message }); }
  }

  async function grant(event) {
    event.preventDefault();
    setNotice(null);
    try {
      const result = await gallery.grantAlbum(share.albumId, share.audience, share.device);
      setNotice({ kind: "ok", text: result.delivered === "remote" ? "Receiving Core accepted the signed grant." : result.delivered === "local" ? "Local exact-resource grant recorded." : "Signed grant recorded; delivery is queued until the other Core reconnects." });
    } catch (error) { setNotice({ kind: "error", text: error.message }); }
  }

  function otherParty(relationship) {
    return relationship.party_a_identity === ownerIdentity ? relationship.party_b_identity : relationship.party_a_identity;
  }

  return (
    <PortraitPanel icon={FiLock} title="Private albums" meta={gallery.albums == null ? "State unknown" : `${gallery.albums.length} local`} className="portrait-private-albums">
      <form className="portrait-album-create" onSubmit={create}>
        <label>Album title<input value={title} onChange={(event) => setTitle(event.target.value)} maxLength={256} placeholder="Album title" /></label>
        <div>{privateImages.length ? privateImages.map((file) => <label key={file.file_id}><input type="checkbox" checked={selectedFiles.includes(file.file_id)} onChange={(event) => setSelectedFiles((current) => event.target.checked ? [...current, file.file_id] : current.filter((id) => id !== file.file_id))} />{file.file_name}</label>) : <small>Store a private image in the Gallery first.</small>}</div>
        <button type="submit" disabled={!title.trim() || selectedFiles.length === 0}><FiPlus />Create private album</button>
      </form>

      {gallery.albums?.map((album) => <article className="portrait-album" key={album.album_id}><div><strong>{album.title}</strong><span>{album.file_ids.length} private file reference{album.file_ids.length === 1 ? "" : "s"}</span></div><code>pic.album/{album.album_id}</code></article>)}

      <form className="portrait-album-share" onSubmit={grant}>
        <strong>Grant exact read access</strong>
        <label>Album to share<select required value={share.albumId} onChange={(event) => setShare((current) => ({ ...current, albumId: event.target.value }))}><option value="">Choose album</option>{gallery.albums?.map((album) => <option value={album.album_id} key={album.album_id}>{album.title}</option>)}</select></label>
        <label>Share with<select required value={share.audience} onChange={(event) => setShare((current) => ({ ...current, audience: event.target.value }))}><option value="">Choose active Kin relationship</option>{active.map((relationship) => { const identity = otherParty(relationship); return <option value={identity} key={relationship.relationship_id}>{identity}</option>; })}</select></label>
        <label>Device ID (optional)<input value={share.device} onChange={(event) => setShare((current) => ({ ...current, device: event.target.value }))} placeholder="Device ID (optional)" /></label>
        <button type="submit" disabled={!share.albumId || !share.audience}><FiShield />Issue signed grant</button>
      </form>

      {albumGrants.length > 0 && <div className="portrait-album-grants">{albumGrants.map((grant) => <div key={grant.grant_id}><span><strong>{grant.audience_identity}</strong><small>{grant.resource_id} · {revoked.has(grant.grant_id) ? "Revoked for future access" : "Future access allowed"}</small></span>{!revoked.has(grant.grant_id) && grant.issuer_identity === ownerIdentity && <button type="button" onClick={() => gallery.revokeGrant(grant.grant_id).then(() => setNotice({ kind: "ok", text: "Revocation recorded. Future access is denied; copies already received cannot be erased remotely." })).catch((error) => setNotice({ kind: "error", text: error.message }))}>Revoke</button>}</div>)}</div>}
      {notice && <p className={`portrait-album-notice ${notice.kind}`}>{notice.text}</p>}
      <small className="portrait-gallery-boundary"><FiShield />An album grant authorizes its metadata resource exactly. It does not turn storage permission into content or recovery permission, and revocation cannot erase a copy already received.</small>
    </PortraitPanel>
  );
}

function BackupPanel() {
  const [status, setStatus] = useState(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    let live = true;
    getMyBackupStatus()
      .then((answer) => { if (live) setStatus(answer); })
      .catch(() => { if (live) setFailed(true); });
    return () => { live = false; };
  }, []);

  const words = backupWords(status);
  return (
    <PortraitPanel icon={FiShield} title="Backup" meta="Automatic — once a day" className="portrait-backup">
      {failed || status == null ? (
        <div className="portrait-empty compact"><XuMark /><strong>{failed ? "Backup state unavailable" : "Reading backup state…"}</strong><p>Your Core keeps this standing; reconnect to read it.</p></div>
      ) : (
        <>
          <ul className="portrait-state-list">
            <li><span>Last run</span><b>{words.last.replace("Last backup: ", "")}</b></li>
            <li><span>Next run</span><b>{words.next.replace("Next backup: ", "")}</b></li>
            <li><span>Copied today</span><b>{formatCopied(status.bytes_copied_today)}</b></li>
            <li><span>Held copy</span><b>{status.holder_copy_current ? "Current" : status.last_run_at ? "Still catching up" : "None yet"}</b></li>
          </ul>
          <p>{words.last}. {words.next}.</p>
          <small className="portrait-gallery-boundary"><FiLock />Backups run on their own, a little each day. The copy is sealed — the member who holds it cannot read it.</small>
        </>
      )}
    </PortraitPanel>
  );
}

function CopiesPanel() {
  const [report, setReport] = useState(null);
  const [failed, setFailed] = useState(false);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState("");
  const [adding, setAdding] = useState(false);
  const [form, setForm] = useState({ library: "pictures", name: "", path: "" });

  const load = (action) => {
    setBusy(true);
    setNotice("");
    return action()
      .then((answer) => { setReport(answer); setFailed(false); })
      .catch((error) => { if (!report) setFailed(true); setNotice(String(error?.message || error)); })
      .finally(() => setBusy(false));
  };
  useEffect(() => { load(getCopies); }, []);

  const save = (event) => {
    event.preventDefault();
    addCopyPlace(form.library, form.name, "backup_drive", form.path)
      .then(() => { setAdding(false); setForm({ ...form, name: "", path: "" }); return load(verifyCopies); })
      .catch((error) => setNotice(String(error?.message || error)));
  };

  const now = report?.now ?? Math.floor(Date.now() / 1000);
  return (
    <PortraitPanel icon={FiShield} title="Copies" meta="How many times your things are kept" className="portrait-copies">
      {failed || report == null ? (
        <div className="portrait-empty compact"><XuMark /><strong>{failed ? "Copies unavailable" : "Counting your copies…"}</strong><p>Your Core keeps this count; reconnect to read it.</p></div>
      ) : (
        <>
          <ul className="portrait-state-list">
            {report.libraries.map((library) => {
              const words = libraryWords(library, now);
              return (
                <li key={library.id}>
                  <span>{words.headline}</span>
                  <b>{words.last}</b>
                  {words.caveats.map((line) => <small key={line} role="status">{line}</small>)}
                  {library.copies.filter((copy) => copy.id).map((copy) => (
                    <button key={copy.id} type="button" disabled={busy} onClick={() => load(() => removeCopyPlace(copy.id).then(getCopies))}>
                      Stop counting {copy.where}
                    </button>
                  ))}
                </li>
              );
            })}
          </ul>
          <button type="button" disabled={busy} onClick={() => load(verifyCopies)}>{busy ? "Checking…" : "Check copies now"}</button>
          <button type="button" onClick={() => setAdding(!adding)}>{adding ? "Cancel" : "Add a backup drive"}</button>
          {adding && (
            <form onSubmit={save}>
              <select aria-label="Which of your things" value={form.library} onChange={(e) => setForm({ ...form, library: e.target.value })}>
                {report.libraries.map((library) => <option key={library.id} value={library.id}>{library.label}</option>)}
              </select>
              <input aria-label="Name of the drive" placeholder="Name, like “backup drive”" value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} />
              <input aria-label="Folder on the drive" placeholder="Folder on the drive" value={form.path} onChange={(e) => setForm({ ...form, path: e.target.value })} />
              <button type="submit" disabled={busy}>Save and check</button>
            </form>
          )}
          {notice && <p role="alert">{notice}</p>}
          <small className="portrait-gallery-boundary"><FiLock />A copy only counts once it has been checked and found complete. Anything behind, unplugged or not checked lately is listed, but not counted.</small>
        </>
      )}
    </PortraitPanel>
  );
}

function PhonePanel() {
  const [view, setView] = useState(null);
  const [number, setNumber] = useState("");
  const [code, setCode] = useState("");
  const [note, setNote] = useState("");

  useEffect(() => { let live = true; fetchPhone().then((v) => { if (live) setView(v); }); return () => { live = false; }; }, []);

  return (
    <PortraitPanel icon={FiPhone} title="Your phone number" meta={view ? view.state === "verified" ? "Proved" : view.state === "pending" ? "Code sent" : view.state === "off" ? "Not switched on" : "Not added" : "Loading"}>
      {!view ? <p>Loading…</p> : <>
        <p>{view.words}</p>
        {(view.state === "none" || view.state === "verified") && <>
          <label className="phone-label" htmlFor="portrait-phone-number">Phone number</label>
          <input id="portrait-phone-number" type="tel" autoComplete="tel" value={number} onChange={(event) => setNumber(event.target.value)} placeholder="For example 555 010 0142" />
          <small className="phone-hint">Macksie texts a code to this number. The code proves the number is yours; nothing is saved as proved until the code comes back.</small>
          <button type="button" onClick={async () => { if (!number.trim()) { setNote("Type your phone number first."); return; } setNote(""); setView(await addPhone(number)); }}>{view.state === "verified" ? "Change my number" : "Add my number"}</button>
        </>}
        {view.state === "pending" && <>
          <label className="phone-label" htmlFor="portrait-phone-code">Code from the text</label>
          <input id="portrait-phone-code" type="text" inputMode="numeric" autoComplete="one-time-code" value={code} onChange={(event) => setCode(event.target.value)} placeholder="The code in the text message" />
          <small className="phone-hint">Type the code exactly as it arrived. Codes go stale — if it does not work, add the number again to get a fresh one.</small>
          <button type="button" onClick={async () => { if (!code.trim()) { setNote("Type the code from the text first."); return; } setNote(""); setView(await verifyPhone(code)); }}>Prove this number is mine</button>
        </>}
        {(view.state === "verified" || view.state === "pending") && <button type="button" onClick={async () => { setNote(""); setView(await removePhone()); }}>Remove my number</button>}
        {view.state === "off" && <small className="phone-hint">The boxes stay shut until phone numbers are switched on — there is nowhere for a code to come from yet.</small>}
        {note && <small role="alert" className="phone-hint">{note}</small>}
      </>}
    </PortraitPanel>
  );
}

export default function PortraitPage() {
  const { data, errors, refresh } = useManorState();
  const { profile, save, savedAt, error: profileError, loading: profileLoading } = usePortraitProfile(data.identity);
  const gallery = usePortraitGallery();
  const [editing, setEditing] = useState(false);
  const online = data.health?.status === "ok";
  const relationships = Array.isArray(data.relationships) ? data.relationships : null;
  const activeRelationships = relationships?.filter((item) => item.state === "Active").length;

  useEffect(() => { document.title = "Portrait — Macksie"; }, []);

  return (
    <MacksieShell activeWard="portrait" className="portrait-page" identity={data.identity} nodeName={data.identity?.node_name || data.device?.device_name} online={online} peerCount={Array.isArray(data.mesh) ? data.mesh.length : 0} onRefresh={refresh} title="Portrait">
      <div className="portrait-banner">
        <div className="portrait-banner-grid" />
        <div className="portrait-avatar" aria-label={`${profile.displayName || "Your"} profile mark`}><span>{(profile.displayName || "M").slice(0, 1).toUpperCase()}</span><button type="button" disabled title="Photo upload is in development" aria-label="Profile photo upload is in development"><FiCamera /></button></div>
        <div className="portrait-intro">
          <small>PORTRAIT · {AUDIENCE_LABELS[profile.audience]}</small>
          <h1>{profile.displayName || data.identity?.display_name || "Your profile"}</h1>
          <p>{profile.headline || "This Portrait is ready for its owner’s words."}</p>
          <span>{data.identity?.identity || "Identity unavailable"}</span>
        </div>
        <div className="portrait-actions"><button type="button" onClick={() => setEditing(true)}><FiEdit3 />Edit Portrait</button><span className={`portrait-core-state ${online ? "online" : "offline"}`}><i />{online ? "Core identity verified" : "Core identity unavailable"}</span></div>
      </div>

      {editing && <ProfileEditor initial={profile} onSave={save} onClose={() => setEditing(false)} />}

      <div className="portrait-grid">
        <PortraitPanel icon={FiHeart} title="About" meta={`Audience preference: ${AUDIENCE_LABELS[profile.audience]}`} className="portrait-about">
          <p>{profile.about || "No biography has been written yet."}</p>
          <dl><div><dt><FiMapPin />Location</dt><dd>{profile.location || "Not shared"}</dd></div><div><dt><FiEye />Audience</dt><dd>{AUDIENCE_LABELS[profile.audience]}</dd></div><div><dt><FiLock />Publication</dt><dd>Not published</dd></div></dl>
          {profileLoading && <small className="portrait-saved">Loading saved profile from Core…</small>}
          {savedAt && <small className="portrait-saved"><FiCheck />Saved to local Core</small>}
          {profileError && <small role="alert" className="portrait-saved">Profile save unavailable: {profileError}</small>}
        </PortraitPanel>

        <GalleryPanel gallery={gallery} />

        <BackupPanel />

        <CopiesPanel />

        <PhonePanel />

        <PrivateAlbumsPanel gallery={gallery} relationships={relationships} ownerIdentity={data.identity?.identity} />

        <PortraitPanel icon={FiUsers} title="People" meta={activeRelationships == null ? "State unknown" : `${activeRelationships} active`}>
          <div className="portrait-empty compact"><XuMark /><strong>{activeRelationships ? `${activeRelationships} trusted relationships` : "No relationships shown"}</strong><p>Private relationship names are never exposed in this overview.</p></div>
        </PortraitPanel>

        <PortraitPanel icon={FiAward} title="Badges" meta="Verified evidence only">
          {online && data.identity ? <div className="portrait-badge"><FiShield /><div><strong>Owned identity</strong><span>Verified by this local Core</span></div></div> : <div className="portrait-empty compact"><XuMark /><strong>No verified badges available</strong><p>Reconnect Core to evaluate local evidence.</p></div>}
        </PortraitPanel>

        <PortraitPanel icon={FiMusic} title="Now playing" meta="Harp">
          <div className="portrait-empty compact"><XuMark /><strong>Nothing playing</strong><p>Portrait will only show music you explicitly publish.</p></div>
        </PortraitPanel>

        <PortraitPanel icon={FiShield} title="Identity state" meta="Honest local evidence">
          <ul className="portrait-state-list"><li><span>Core</span><b>{online ? "Available" : "Offline"}</b></li><li><span>Address</span><b>{data.identity?.identity || "Unknown"}</b></li><li><span>Device</span><b>{data.device?.device_name || "Unknown"}</b></li><li><span>Profile errors</span><b>{Object.keys(errors).length || "None"}</b></li></ul>
        </PortraitPanel>
      </div>
    </MacksieShell>
  );
}
