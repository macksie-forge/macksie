# Macksie UI Redesign — Ten-Step Implementation Plan

**Status:** active implementation contract  
**Source:** six concept boards in `/mnt/STORAGE/Macksie/Concepts/`  
**Spec authority:** `docs/MACKSIE_FINAL_VISION_V1.md` and `docs/MACKSIE_UI_REFERENCE_SPEC_V1.md`  
**Date:** 2026-08-01  
**Surfaces:** React web app, Android Compose app, Linux/Tauri desktop app, Macksie OS shell

---

## Visual contract (from the boards — non-negotiable)

Every surface, every step, must conform to these tokens. They are already
in `frontend/src/styles/tokens.css` and must be ported identically to Android
and the Linux app.

| Token | Value | Usage |
|---|---|---|
| Base black | `#050606` | Canvas background everywhere |
| Raised panel | `#0b0d0d` – `#141412` | Cards, sidebar, topbar |
| Flag gold | `#f5b916` | Borders, active states, the only primary action color |
| Bright gold | `#ffd44a` | Focus rings, hover, pressed |
| Parchment | `#eee4ca` | Body text, subtitles |
| Parchment ink | `#17140e` | Text on light surfaces |
| Muted | `#8d8674` | Secondary labels, timestamps |
| Green | `#68d477` | Verified / healthy / online |
| Amber | `#dc922a` | Pending / degraded / queued |
| Red | `#b7594b` | Failed / revoked / error |
| Serif | Georgia / Times New Roman | Ward names, proclamation headers ONLY |
| Monospace | IBM Plex Mono / Roboto Mono | Protocol data, addresses, timestamps, status labels |
| Sans | Inter / system-ui | Conversational / body content |
| Border radius | 0–6 px (never soft bubble) | Panels, cards, buttons |
| Border | 1 px gold at 25–58% opacity | All panel edges |

Layout rules:
- Desktop (≥ 1180 px): persistent 204 px left Ward rail + 64 px topbar + content workspace.
- Phone (< 700 px): single-column, 66 px five-destination bottom dock, no rail.
- Tablet (700–1179 px): collapsible drawer, 2–3 column grid.
- No layout jumps between states — empty/offline/error use same geometry as live.

---

## The five permanent shell destinations (all surfaces)

1. **Home** → Manor
2. **Modules** → 18-Ward launcher + last active Ward
3. **Macksie mark** (center) → owner's local front door
4. **Messages** → Com / Herald
5. **Profile** → Portrait

---

## Step 1 — Design token audit and shell hardening  ·  Week 1

**Goal:** Every surface has one canonical token file. The shell skeleton is pixel-perfect on web.

**Web (`frontend/`):**
- Audit `src/styles/tokens.css` against the spec table above. Fix any drift.
- `MacksieShell.jsx` already has the rail, topbar, mobile dock, and 18-Ward navigation. Harden it:
  - Replace placeholder smiley mark with the proper crest SVG already in `App.jsx`.
  - Enforce gold border on every panel via `tokens.css` utility classes.
  - Lock the 5-destination mobile dock exactly to spec (Home / Modules / Mark / Messages / Profile).
  - Ward rail: serif Ward names, monospace status labels, 1 px gold border-right.
  - Topbar: node name, connection state (green/amber/red + text), search, bell, identity.
  - Offline banner: shows when `online === false`; never hidden.

**Android (`android/`):**
- Create `ui/theme/MacksieTokens.kt` — all color/typography/shape values from the table above.
- Wire into `MaterialTheme` in `MainActivity.kt`.
- Implement the 5-destination `NavigationBar` with the same labels as web.
- Implement the persistent top `TopAppBar` with node name and connection indicator.

**Linux app (`linux-app/`):**
- `dist/styles.css` must import from the same token table.
- Tauri webview renders the web frontend; confirm `dist/` bundle matches the hardened shell.

**Acceptance:** Screenshot at 1440×1000 (desktop) and 390×844 (phone) matches the concept boards — near-black canvas, gold rail border, serif Ward names, correct dock.

---

## Step 2 — All Modules / Ward launcher  ·  Week 1–2

**Goal:** The 18-Ward grid is the definitive entry point and works on all surfaces.

**`ModulesPage.jsx` (web):**
- Render all 18 Wards in canonical order (from `web/maxwell-profile/site/assets/wards-data.js`).
- Each card: Ward icon, serif name, monospace subtitle/tagline, implementation-state badge (Live / In Development / Foretold).
- 5-column dense grid on desktop, 2-column on tablet, single-column on phone.
- Gold hairline border on every card. 8–12 px gaps.
- Ward search bar (functional — filter by name/tagline).
- Keyboard and touch navigation.
- Foretold Wards: navigable explanation page, never fabricated live data.
- Ward accent colors in rail hover only (Manor violet, Plaza green, Herald ochre, Portrait rose, Court steel, Vault blue, Sanctuary teal, Beacon cyan, Treasury gold, Guild teal).

**Android (`ModulesScreen.kt`):**
- Lazy grid matching the same 18-Ward structure.
- Same badge states. Same search.

**`WardDetailScreen.kt` / `WardPage.jsx`:**
- Generic Ward landing with honest state (Live / In Development / Foretold).
- Navigation back to modules.

**Acceptance:** All 18 Wards present, badges honest, search works, matches concept grid.

---

## Step 3 — Manor (Home)  ·  Week 2

**Goal:** Manor is the owner's home base — not a demo, not a placeholder.

**Screens/pages:** `ManorScreen.kt` (Android), `DashboardPage.jsx` → rename to `ManorPage.jsx` (web).

**Required panels (from the concept boards):**
- **Owner banner:** display name, identity address, avatar placeholder, roles.
- **Node status:** this device's name, Core connection state (green/amber/red + honest text).
- **Sync status:** last synced timestamp, peer count, pending/queued/delivered breakdown.
- **Recent activity:** last 5–10 signed events from Chronicle, typed and honest (no fabricated data).
- **Quick launch:** editable shortcut tiles deep-linking into Wards. Persisted per-identity.
- **Storage allocation:** Vault usage by type (files, media, vault). Honest numbers from Core.
- **Media player strip:** persistent mini-player (offline-capable, references Harp tracks).

All panels use the shared state vocabulary: `local`, `queued`, `delivered`, `synced`, `verified`,
`degraded`, `offline`, `revoked`, `unknown`, `failed`. Never invent synonyms.

When Core is unavailable: show "Core unavailable" in the node status panel, keep cached data visible,
never show "online" or "synced."

**Acceptance:** Manor renders with real Core data at 390×844 and 1440×1000. Empty/offline/error states match live geometry.

---

## Step 4 — Portrait (Identity & Profile)  ·  Week 2–3

**Goal:** Portrait is the owner's public and private identity surface.

**Screens/pages:** `PortraitScreen.kt` (Android — already exists, harden it), `PortraitPage.jsx` (web).

**Required panels:**
- Owner portrait banner, display name, address, biography, location, verified links.
- Evidence-backed badges (no fabricated counts or scores).
- Follower / following / post counts (honest — 0 is fine, never fake).
- Gallery grid: photos/albums linked from Vault with explicit Kin grants.
- Recent posts: from Plaza, honest empty state if none.
- Audience selector before any private asset exposure.

**Hard rules:**
- Protected-child status is never a public badge.
- No audience sees more than they have a Kin grant for.
- Example identity is Maxwell.

**Acceptance:** Portrait renders Maxwell's real identity data. No concept-art usernames or counts.

---

## Step 5 — Com / Herald (Messaging)  ·  Week 3

**Goal:** Com is the global communication surface — the Messages shell destination.

**Screens/pages:** `ComPage.jsx` (web — already exists, harden it), Android `ComScreen.kt`.

**Required panels (from the concept boards):**
- Conversation list: contacts/groups, last message snippet, timestamp, unread count.
- Active conversation: encrypted message thread, sent/pending/delivered/read states (gold/amber/green icons, never just color).
- Composer: text, attachments, offline outbox indicator.
- Offline outbox: visible queue with honest state for each message.
- Voice room entry (placeholder Foretold state is acceptable initially).
- Group membership indicator.

**Honest state requirements:**
- "Waiting to send" when queued.
- "Delivered" only after the remote Core accepted it.
- "Read" only if the remote surface reported it.
- Never: "Sent" when the message is still in the outbox.

**Acceptance:** Send a message between two nodes; state transitions are honest at each step. UI matches concept conversation layout.

---

## Step 6 — Vault, Sanctuary, Beacon  ·  Week 3–4

Three Wards that require Core integration and have distinct UI patterns.

### Vault
- Storage allocation bar by type.
- Folder/file browser with Kin-grant indicators.
- Upload/download actions.
- Explicit share action: triggers a Kin grant dialog — storage, content access, and recovery are always shown as separate permissions.
- Import/export.
- Never implies backup = decryption access.

### Sanctuary
- Lock state indicator (on-device encryption, green/amber/red + text).
- Encrypted notes and journal (local-only; Core stores encrypted blobs).
- Safe contacts and private circles.
- Continuity/recovery state linked from here, not stored here.

### Beacon
- Mesh topology map: this node, nearby devices, last-seen, online/offline distinction.
- Pairing entry: trust ceremony UI — intentional, not automatic.
- Broadcast and sync state.
- On-device data state: exact honest summary of what is locally stored vs synced.

**Acceptance:** Each Ward renders at both viewports. Beacon shows real nearby-device data from Core. Vault lists real files. Sanctuary shows lock state.

---

## Step 7 — Court, Guild, Sentinel, Chronicle  ·  Week 4

Four Wards with rich structured data requirements.

### Court
- Overview / proposals / cases / archive tabs.
- Proposal cards: title, for/against/abstain counts, duration, participation, eligibility.
- Cast vote action (Foretold state acceptable if governance not yet wired).
- No unknown fields inferred.

### Guild
- Guild identity, membership role, channels, presence, shared tasks, events, group chat, files.
- Guild roles become scoped Kin grants — shown explicitly.
- Project progress bars.

### Sentinel
- Security posture: overall score with evidence (never "secure" if checks unknown).
- Device trust list with last-verified timestamps.
- Backup evidence: last backup date, confirmed state, not assumed.
- Alerts: actionable items only, no noise.
- Last scan date and "Run scan" action.

### Chronicle
- Timeline / memories / legacy / archive tabs.
- Signed event list: type, source Ward, timestamp, verification state.
- Filter by Ward, date, type.
- Private entry toggle.
- Continuity state: Merkle root, last checkpoint, honest redundancy level.
- Portable export action.

**Acceptance:** Each Ward renders with real Core data where available; Foretold states display explanation pages, never fabricated data.

---

## Step 8 — Android app full-pass  ·  Week 4–5

**Goal:** Android app matches the web surface on all implemented Wards.

**Work:**
- All screens from Steps 3–7 built as Compose screens.
- `MacksieTokens.kt` applied everywhere — no raw color literals.
- 5-destination `NavigationBar` permanent on all screens.
- `TopAppBar` with node name, sync state, notifications.
- Ward grid in `ModulesScreen.kt` — all 18 Wards, same honest state badges.
- Deep-link navigation: `macksie://ward/<slug>`.
- Foreground service keeps Core alive; honest "Core unavailable" shown when service is stopped.
- Offline outbox for Com.
- Kin grant acceptance UI (relationship proposals, grant confirmation, revocation notice).

**CI gate:**
- `./gradlew assembleDebug` green.
- `PairingInstrumentedTest.kt` green on emulator.
- Screenshot at 390×844 for each implemented Ward.

**Acceptance:** Android app and web app show identical Kin decisions and honest state wording.

---

## Step 9 — Linux app and Macksie OS shell  ·  Week 5–6

### Linux / Tauri app (`linux-app/`)
- `dist/` bundle is the hardened web frontend from Steps 1–7.
- Tauri shell: tray icon, quit stops embedded Core cleanly, system notifications.
- Reuses running `macksie-core.service` when present; starts embedded Core if not.
- Package targets: `.deb` + AppImage.
- Screenshot at 1440×1000 for each implemented Ward.

### Macksie OS (`os/`)
- `macksie-firstboot` wizard: identity create / import, key backup, pairing.
- `macksie-core.service` hardened unit (from P3 security hardening).
- Desktop session launches the Tauri app or a browser pointing at `127.0.0.1:7331`.
- Firewall opens only port 7332 for LAN/Tailscale.
- First-boot UI matches the web shell's design tokens exactly.
- Update / rollback: signed OTA, honest redundancy state in Sentinel.

**Acceptance:**
- Clean VM boots, runs first-boot wizard, pairs with a desktop node, shows honest sync state.
- `.deb` and AppImage build in CI.
- Protocol-level indistinguishable from any other Core node.

---

## Step 10 — Cross-surface interop, screenshots, and public launch gate  ·  Week 6–7

**Goal:** One identity, three surfaces, identical behavior — then ship.

**Interop lab:**
- Bring up: OS node (VM) + Linux desktop app + Android emulator (or phone) on one identity.
- Kin grants flow every direction: propose → accept → grant album read → revoke.
- Com messages delivered across surfaces with honest state transitions.
- Continuity drill: fragment, replicate, offline, mutate, restore, prove repair, no resurrection.
- Beacon discovery: each surface finds the others without manual IP entry.

**Screenshot matrix (release gate):**
For each implemented Ward, on each surface, produce:
- 390×844 (phone)
- 1440×1000 (desktop)
- Each honest state: Live / empty / offline / pending / error / revoked

**Visual acceptance against the concept boards:**
- Near-black canvas confirmed.
- Gold borders on all panels.
- Serif Ward names, monospace metadata.
- 18-Ward grid present.
- 5-destination dock on phone.
- No concept-art data shipped as live content.

**Security gate (from P3):**
- Local bearer token active, 0600 permissions.
- LAN auth middleware active.
- TLS on node-to-node.
- `chmod 700 ~/.config/macksie/`, all keys at 0600.
- Zero HIGH findings from independent security review.

**Launch checklist:**
- [ ] CI green (fmt, clippy, test, release, FFI, Android debug, Linux packaging).
- [ ] `prime-directive.sh` 26+ passed, 0 failed, 0 gaps on a normal network host.
- [ ] Ward count reconciled: 18 in `wards-data.js`, 18 in all launchers.
- [ ] No concept-only data in any released build.
- [ ] Secrets checklist: no hardcoded keys, no plaintext secrets in repo.
- [ ] Backup/restore drill: identity export, import on a fresh node, data survives.
- [ ] Dame protocol boundary confirmed: Dame's state never enters Core or Kin.
- [ ] Announcement draft ready.
- [ ] `prime-directive.sh` renamed or clearly labeled as internal readiness test.

---

## File ownership map

| Step | Web paths | Android paths | Linux/OS paths |
|---|---|---|---|
| 1 | `frontend/src/styles/tokens.css`, `MacksieShell.jsx`, `MacksieShell.css` | `ui/theme/MacksieTokens.kt` | `linux-app/dist/styles.css` |
| 2 | `ModulesPage.jsx`, `WardPage.jsx` | `ModulesScreen.kt`, `WardDetailScreen.kt` | via dist bundle |
| 3 | `ManorPage.jsx` (rename DashboardPage) | `ManorScreen.kt` | via dist bundle |
| 4 | `PortraitPage.jsx` | `PortraitScreen.kt` | via dist bundle |
| 5 | `ComPage.jsx` | `ComScreen.kt` | via dist bundle |
| 6 | `VaultPage.jsx`, `SanctuaryPage.jsx`, `BeaconPage.jsx` | corresponding screens | via dist bundle |
| 7 | `CourtPage.jsx`, `GuildPage.jsx`, `SentinelPage.jsx`, `ChroniclePage.jsx` | corresponding screens | via dist bundle |
| 8 | — | all Android screens, CI | — |
| 9 | — | — | `linux-app/`, `os/` |
| 10 | interop lab, screenshots | interop lab, screenshots | interop lab, screenshots |

---

## Non-negotiable rules (apply at every step)

- **Honest state over comforting UI.** Never show "online," "synced," or "secure" when it isn't.
- **No fabricated data.** Concept art usernames, balances, counts, and media never ship as live state.
- **Identical Kin decisions.** The same event produces the same authorization result on web, Android, and OS.
- **Dame is outside the system.** Her private state never enters Core, Kin, or any Ward.
- **18 Wards, canonical order.** `wards-data.js` is the source of truth. Never add or rename without updating it first.
- **Gold is the only primary action color.** No blue buttons, no purple CTAs.
- **Borders are always visible.** 1 px gold at 25–58% opacity. Never "flat" or borderless.
- **Foretold Wards are never populated with fictional data.** They are navigable explanations only.
