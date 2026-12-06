# THE KILLER DEMO

**Author:** Maxwell
**Recorded by:** Qwen
**Date:** 2026-08-02
**Status:** Canonical — the one demo that sells the whole vision

This document supersedes every other roadmap, build plan, and
priority list when there is a conflict. If something does not
serve the killer demo, it waits.

---

## The one sentence

A user-owned digital world you can walk around inside.

That is the sentence nobody has heard before. It invites curiosity
without claiming the internet is already replaced. It is the thing
a YouTuber puts on a thumbnail:

> **"This guy turned an open-source RPG into the personal internet of the future."**

Or:

> **"Wait... this game IS his social network?"**

That is what gets attention.

---

## The killer demo — fifteen beats

1. Open Macksie.
2. Click Kingdom.
3. Spawn in Plaza.
4. Walk to your Manor.
5. Your desktop photos are hanging on the walls.
6. Walk upstairs.
7. Open a chest. It's your Vault.
8. Open a book. It's Chronicle.
9. Walk to a music room. It's Harp.
10. Walk outside.
11. Meet another player.
12. Add them as a friend. Not a game friend — a **Macksie friend**.
13. Walk to a bulletin board. It's Herald.
14. Walk into a marketplace. It's Faire.
15. Walk into a garage. Drive away in Kingdom Kart.

No menus. No app switching. No separate logins.

That is memorable.

---

## What makes people go "holy shit"

Not dragons. Not graphics. Not combat.

The moment is:

> **"Wait... this isn't just an RPG."**

It is your entire digital life represented as a world.

---

## The reframing

Do not make "a game."

Do not say "we're making another MMORPG."

Do not market it as "your digital home."

Say: **"we're replacing the desktop with a world."**

That is a completely different idea.

---

## Veloren is the Trojan horse

The Kingdom fork of Veloren is not the product. It is the Trojan
horse that delivers the product. The thing inside the horse is the
killer demo above. If the demo works, the whole Macksie universe
walks out of the horse and people understand it in ten minutes of
walking around.

The six-game anthology (`macksie-games/VISION.md`) still holds. But
the order of operations changed. Kingdom is not one of six — it is
the one that makes the other five legible.

---

## The narrowed build priority

Everything bends toward the killer demo.

### Priority 1 — the killer demo

Kingdom + Manor + the nine in-world Ward surfaces (Plaza, Harp,
Herald, Faire, Vault, Chronicle, Portrait, Kingdom Kart, friend
adding). Every surface must be reachable by walking to it. Every
surface must reveal itself as the matching Macksie module when
entered.

Even if five of the nine are placeholder rooms, each placeholder
must be a beautiful room with the sigil, the name, and the
one-sentence pitch — so the demo still has the "holy shit" beat
when the player walks into each one.

### Priority 2 — the landing page

The landing page mirrors the demo. The hero is not a screenshot of
the app; it is a ten-second loop of the killer demo. The nine-ward
preview section shows the same nine doors in the same order. The
"help us build" CTA points at the first GitHub issue for the first
placeholder that is not yet beautiful.

### Priority 3 — the nine-door Home app

The Tauri app (the letter to Claude from earlier today) remains
scoped as a complementary surface. The Home app is the 2D menu
version of the Kingdom world — same nine doors, same three real
wards, same six placeholders. The killer demo lives in Kingdom;
the Home app is what you open when you want to click directly to a
door without walking to it.

### Priority 4 — everything else

The rest of the v1.0 finish-line plan
(`docs/V1_FINISH_LINE_ENGINEERING_PLAN.md`) waits. It is still the
roadmap for H-03 through H-12, M-01 through M-09. None of it is
cancelled. None of it ships before the killer demo.

---

## The acceptance test

The killer demo is done when a stranger can:

1. Download Macksie on a fresh Linux box.
2. Click Kingdom.
3. Spawn in Plaza.
4. Walk the fifteen beats above without a single menu, modal, or
   "coming soon" screen that breaks the illusion.
5. At beat 15, think "wait, this isn't just an RPG" out loud.

A 10-minute video of that walk, unedited, is the demo reel.

---

## Architecture overview

The demo is a single continuous session. The player never sees a
login screen, a launcher menu, or an app switcher after beat 1.

```
Tauri app (Manor dashboard)
       │
       │  localhost:7331 (Keep HTTP API)
       ▼
  The Keep (Macksie Core)
       │
       │  Macksie Bridge (session grant + adapter calls)
       ▼
  Kingdom (Veloren fork, running as child process)
       │
       │  In-world portals and interactive objects
       ▼
  Ward surfaces (Plaza, Manor, Vault, Chronicle, Harp,
                 Herald, Faire, Kingdom Kart)
```

**Session lifecycle:** The Tauri app launches the Keep (or connects
to an already-running Keep on port 7331). The Keep loads the
player's identity from `~/.config/macksie/`. When the player clicks
Kingdom (beat 2), the Keep issues a `bridge/session/grant` with
narrow capabilities for the game. Kingdom launches as a child
process and authenticates via `bridge/session/request`. From that
moment, every in-world interaction is a Bridge call back to the
Keep — the game never touches the master key, identity files, or
unrelated private data.

**The Bridge is the seam.** The game does not know about Kin,
grants, Ed25519, or the continuity ledger. It asks the Keep for
portrait data, publishes Chronicle events, saves to Vault, and
reads Sanctuary policy — all through the Bridge envelope format
(`bridge/spec/SCHEMAS.md`). The Keep enforces authorization on
every call.

---

## Per-beat technical requirements

Each beat lists what the player experiences, what the Keep and game
must do, the Bridge messages involved, and what must exist before
the beat can be built.

**Status key:**
- **EXISTS** — the protocol/code is working and tested today
- **PARTIAL** — some pieces exist, others need building
- **DESIGN** — spec exists, no code
- **NOT STARTED** — needs design and implementation

---

### Beat 1: Open Macksie

**Experience:** The player double-clicks Macksie. A fullscreen
window opens — the Manor dashboard. Identity is loaded. The Keep
is running.

**Keep operations:**
- Keep starts (or is already running via systemd)
- Loads identity from `~/.config/macksie/identity.json`
- Loads device keys from `~/.config/macksie/keys.json`
- Local API available at `127.0.0.1:7331`
- Health check: `GET /health` → `{"status":"ok"}`

**App operations:**
- Tauri app launches, connects to Keep on port 7331
- Reads identity, renders Manor dashboard
- Shows the player's name, crest, device status
- Presents "Kingdom" as the central entrance

**Bridge messages:** None yet — the Tauri app talks to the Keep
directly via the local HTTP API, not through the Bridge.

**Dependencies:** Keep HTTP API (**EXISTS**), Tauri shell
(**PARTIAL** — `linux-app/dist/` exists, needs Manor dashboard UI)

**Status: PARTIAL**

---

### Beat 2: Click Kingdom

**Experience:** The player clicks Kingdom. The world loads. No
separate launcher, no login screen.

**Keep operations:**
- Receives `bridge/session/request` from Kingdom process
- Verifies device fingerprint against device registry
- Issues `bridge/session/grant` with capabilities:
  `portrait.read`, `guild.read`, `chronicle.publish`,
  `chronicle.read`, `vault.save`, `vault.load`,
  `beacon.list`, `sanctuary.policy`
- Grant is time-limited (2-hour TTL, renewable)

**App operations:**
- Tauri app spawns Kingdom (Veloren fork) as a child process
- Passes device session key to Kingdom via stdin or IPC
  (never the master identity key)
- Kingdom calls `bridge/session/request` on startup
- Kingdom receives signed session grant, stores it

**Bridge messages:**
- `bridge/session/request` (game → Keep)
- `bridge/session/grant` (Keep → game)

**Dependencies:** Bridge session protocol (**EXISTS** in spec,
**NOT STARTED** in code), Kingdom fork (**NOT STARTED**),
process spawning from Tauri (**NOT STARTED**)

**Status: NOT STARTED**

---

### Beat 3: Spawn in Plaza

**Experience:** The player's character materializes in a town
square — the Plaza. Other players may be visible. A bulletin
board, a fountain, shops.

**Keep operations:**
- `bridge/portrait/read` → returns display name, avatar hash,
  crest so Kingdom can render the character nameplate
- `bridge/beacon/list` → returns discoverable Kingdom servers
  (the Plaza is hosted on a local or community server)
- `bridge/sanctuary/policy` → returns voice/chat/visibility
  restrictions for this identity (no reason disclosed)

**Game operations:**
- Veloren server spawns the player character in the Plaza zone
- Character nameplate shows the Macksie display name
- Crest appears on the character's shield or banner
- Sanctuary policy determines whether public voice chat is
  enabled (the game does not know why it might be restricted)

**Bridge messages:**
- `bridge/portrait/read` → `bridge/portrait/record`
- `bridge/beacon/list`
- `bridge/sanctuary/policy`

**Dependencies:** Kingdom Plaza zone (**NOT STARTED**), Bridge
portrait/beacon/sanctuary adapters (**DESIGN** — schemas exist
in `bridge/spec/SCHEMAS.md`)

**Status: NOT STARTED**

---

### Beat 4: Walk to your Manor

**Experience:** The player walks from the Plaza to a building
with their crest on the door. Inside is their persistent personal
home — trophies, photos, furniture, doorways to other Wards.

**Keep operations:**
- `bridge/chronicle/read` → returns recent events so the Manor
  can display trophies, books, and records
- `bridge/vault/load` → loads the Manor manifest (furniture
  placement, wall decorations, room configuration)
- The Manor is a private server instance — only the owner and
  explicitly granted visitors can enter

**Game operations:**
- Player walks through the Manor door (a zone transition)
- Kingdom loads the private Manor instance
- Reads the Manor manifest from Vault
- Renders furniture, decorations, and Ward doorways according
  to the manifest

**Bridge messages:**
- `bridge/chronicle/read`
- `bridge/vault/load` (Manor manifest)

**Dependencies:** Manor instance system (**NOT STARTED**),
Manor manifest format (**DESIGN**), Vault save/load
(**EXISTS** in protocol, **NOT STARTED** in Bridge)

**Status: NOT STARTED**

---

### Beat 5: Desktop photos on the walls

**Experience:** Framed photographs hang on the Manor walls.
They are the player's real photos from Vault — family pictures,
landscapes, screenshots.

**Keep operations:**
- `bridge/vault/load` with visibility filter → returns only
  photos the player has marked as "gallery-worthy" (a Vault
  visibility tag, not a separate album)
- Each photo is decrypted per-object (AES-256-GCM, H-06) —
  the Keep unwraps the CEK and returns plaintext to the game
- Photo metadata includes orientation, aspect ratio, and the
  Vault file_id

**Game operations:**
- Kingdom renders each photo as a textured frame on the Manor
  walls, positioned according to the Manor manifest
- Frames use the Macksie visual language (gold on black,
  medieval styling)
- Approaching a photo shows the date and a one-line caption

**Bridge messages:**
- `bridge/vault/load` (photo objects, filtered by tag)

**Dependencies:** H-06 Vault encryption (**EXISTS**),
gallery-worthy visibility tag (**DESIGN** — needs a Vault
metadata field), photo rendering in Veloren (**NOT STARTED**)

**Status: NOT STARTED**

**H-06 compatibility note:** The encrypted vault design
(`docs/archive/old-roadmaps/H06_ENCRYPTED_VAULT_IMPLEMENTATION.md`)
explicitly requires this beat to work — the demo object (a
photograph) must decrypt cleanly to reveal the image.

---

### Beat 6: Walk upstairs

**Experience:** The player walks up a staircase within the
Manor. The upper floor contains the private Wards — Vault,
Chronicle, Harp.

**Keep operations:** None — this is pure navigation within
the Manor instance.

**Game operations:**
- Veloren zone transition to the Manor upper floor
- Upper floor layout: hallway with labeled doors
- Each door bears the Ward sigil and name
- No loading screens — the transition is continuous

**Bridge messages:** None

**Dependencies:** Manor upper floor zone (**NOT STARTED**)

**Status: NOT STARTED**

---

### Beat 7: Open a chest — it's your Vault

**Experience:** The player opens a chest. Inside are documents,
photos, and files — their real Vault contents, browsable as
objects in a treasure chest.

**Keep operations:**
- `bridge/vault/load` → lists the player's Vault files with
  metadata (name, type, size, visibility, encryption status)
- Selecting a file triggers decryption: the Keep unwraps the
  CEK with the VMK, decrypts AES-256-GCM, returns plaintext
- File access is logged to the security audit trail

**Game operations:**
- The chest opens a 3D inventory UI styled as a medieval chest
- Files appear as scrolls, books, gems, or bundled packages
- Opening a file shows it in a viewer (image viewer, text
  reader, etc.)
- The "holy shit" moment: the player realizes this chest
  contains their actual files, not game items

**Bridge messages:**
- `bridge/vault/load` (file listing)
- `bridge/vault/load` (individual file decryption)

**Dependencies:** Vault file listing API (**EXISTS**),
per-object decryption (**EXISTS**), chest UI in Kingdom
(**NOT STARTED**), in-world file viewer (**NOT STARTED**)

**Status: PARTIAL** (protocol exists, game UI does not)

---

### Beat 8: Open a book — it's Chronicle

**Experience:** The player opens a book on a desk. The pages
show their history — signed events, achievements, milestones,
timestamps. "Built the Beacon Castle. Won the Keeper's Cup.
First message from Scarlett."

**Keep operations:**
- `bridge/chronicle/read` → returns the player's Chronicle
  entries, paginated, most recent first
- Entries are signed and append-only — the game cannot modify
  or delete them
- Visibility filtering: private entries only shown to the owner

**Game operations:**
- A leather-bound book opens with animated page-turning
- Each page shows one Chronicle event: title, date,
  description, participants, tags
- Events are rendered in medieval calligraphy style
- The book is the player's real history — not fabricated lore

**Bridge messages:**
- `bridge/chronicle/read`

**Dependencies:** Chronicle ledger (**EXISTS**, 10-step drill
tested), Bridge chronicle/read (**EXISTS** in spec), book UI
in Kingdom (**NOT STARTED**)

**Status: PARTIAL** (protocol and ledger exist, game UI does not)

---

### Beat 9: Walk to a music room — it's Harp

**Experience:** The player enters a room with instruments, a
stage, and a music player. Songs play — these are real tracks
from the Harp Ward, not game soundtrack.

**Keep operations:**
- Harp music library is served via the Keep's media routes
- `GET /api/v1/harp/tracks` → returns the player's uploaded
  tracks with metadata (title, artist, duration, license)
- Streaming audio is served from Vault (decrypted on the fly)

**Game operations:**
- The music room contains interactive instruments (visual only
  for v1 — lute on a stand, drums, a harp)
- A jukebox or gramophone plays the player's Harp library
- Approaching an instrument shows track info
- The room ambience is the player's actual music

**Bridge messages:** Custom — Harp does not yet have Bridge
schemas. For the demo, Kingdom can call the Keep HTTP API
directly for track listing and streaming.

**Dependencies:** Harp Ward HTTP routes (**PARTIAL** —
`core/src/harp.rs` exists), music streaming from Vault
(**PARTIAL**), music room zone (**NOT STARTED**)

**Status: NOT STARTED**

---

### Beat 10: Walk outside

**Experience:** The player exits the Manor back into the shared
world. The transition from private to public space.

**Keep operations:**
- Session grant remains active — no re-authentication needed
- `bridge/guild/read` → loads the player's Guild memberships
  so the shared world can show Guild buildings, banners, etc.

**Game operations:**
- Zone transition from private Manor instance back to the
  shared Plaza/overworld server
- The world is now populated with other players (if online)
- Guild castles and community buildings are visible on the
  horizon

**Bridge messages:**
- `bridge/guild/read`

**Dependencies:** Shared world server (**NOT STARTED**),
Guild building visualization (**NOT STARTED**)

**Status: NOT STARTED**

---

### Beat 11: Meet another player

**Experience:** Another character approaches. Their nameplate
shows a real Macksie identity — "Scarlett" with her crest.
This is not an NPC.

**Keep operations:**
- Both players' Keeps exchange signed presence events via
  the Kin protocol
- `bridge/portrait/read` for the other player → returns their
  public display identity (name, crest, avatar hash)
- The Keep checks the relationship status: are they strangers,
  pending contacts, or existing Kin?

**Game operations:**
- The other player's character renders with their real
  nameplate and crest
- A subtle indicator shows relationship status (stranger =
  grey outline, contact = blue, Kin = gold)
- Proximity triggers a "meet" interaction prompt

**Bridge messages:**
- `bridge/portrait/read` (other player)
- Kin presence events (signed, exchanged between Keeps)

**Dependencies:** Kin presence/presence (**EXISTS**),
multiplayer server (**EXISTS** in Veloren), nameplate
rendering (**PARTIAL** — Veloren has nameplates, needs
Macksie portrait integration)

**Status: PARTIAL**

---

### Beat 12: Add them as a Macksie friend

**Experience:** The player initiates a friend request. This is
not a game friend — it is a Kin relationship proposal. When
accepted, both identities are cryptographically linked.

**Keep operations:**
- Player A's Keep creates a Kin relationship proposal:
  signed event with `relationship_type: "contact"`,
  proposed capabilities (ComMessageSend, PresenceRead,
  PicAlbumRead)
- Proposal is delivered to Player B's Keep (via mesh, LAN,
  or Directory relay)
- Player B's Keep presents the proposal in-world as a
  scroll or messenger notification
- Player B accepts → both Keeps sign the relationship
- Grants are issued bidirectionally

**Game operations:**
- Player A clicks "Add Friend" on the other player
- A Kin-styled proposal UI appears (medieval scroll with
  wax seal, listing what permissions are offered)
- Player B receives an in-world notification (a messenger
  arrives, or a scroll appears in their inventory)
- On acceptance, both players see a confirmation animation
  (crest exchange, golden glow)
- The relationship is now real — it exists in the Kin
  protocol, not just in the game

**Bridge messages:** Custom — Kin relationship operations
currently go through the Keep HTTP API
(`POST /api/v1/kin/relationships/propose`,
`POST /api/v1/kin/relationships/respond`). For the demo,
Kingdom calls these routes directly. A future Bridge
message type (`bridge/kin/relationship/*`) may formalize this.

**Dependencies:** Kin relationships (**EXISTS**, tested with
real Keeps), in-world proposal UI (**NOT STARTED**),
in-world acceptance notification (**NOT STARTED**)

**Status: PARTIAL** (protocol is proven, game integration is not)

**This is the emotional peak of the demo.** The player realizes
they just formed a real, portable, cryptographically verified
relationship — not a game buddy that disappears when the
server shuts down.

---

### Beat 13: Walk to a bulletin board — it's Herald

**Experience:** A town bulletin board with pinned notices.
These are real Herald posts — articles, announcements,
newsletters — written by people the player follows.

**Keep operations:**
- Herald posts are signed content objects stored in the Keep
- `GET /api/v1/herald/feed` → returns posts from identities
  the player has Kin relationships with, filtered by grant
- Each post carries the author's Kin signature — verifiable

**Game operations:**
- The bulletin board is a 3D interactive object in the Plaza
- Posts appear as pinned scrolls or notices with the author's
  name and crest
- Clicking a post opens a readable in-world document (the
  actual article text, rendered in medieval style)
- The "write" action lets the player compose a new post
  (opens a simple text editor styled as a quill and parchment)

**Bridge messages:** Custom — Herald does not yet have Bridge
schemas. For the demo, Kingdom calls the Keep HTTP API
directly.

**Dependencies:** Herald Ward routes (**PARTIAL** — basic
publishing exists in `core/src/routes/`), bulletin board
3D object (**NOT STARTED**), in-world text reader
(**NOT STARTED**)

**Status: NOT STARTED**

---

### Beat 14: Walk into a marketplace — it's Faire

**Experience:** A market with stalls. Each stall is a seller's
storefront — digital goods, physical products, services.
Prices are in sats (Lightning).

**Keep operations:**
- Faire listings are signed marketplace objects
- `GET /api/v1/faire/listings` → returns available listings
  (filtered by the player's location/relationship scope)
- `bridge/treasury/request` → initiates a Lightning payment
  if the player purchases something
- `bridge/treasury/receipt` → signed payment confirmation

**Game operations:**
- Market stalls are 3D structures in a Faire district
- Each stall shows the seller's name, crest, and wares
- Items display with sat prices
- Approaching an item shows details (description, seller
  reputation from Chronicle, purchase count)
- Purchasing triggers a Treasury flow (animated Lightning
  bolt, signed receipt)

**Bridge messages:**
- `bridge/treasury/request` → `bridge/treasury/receipt`

**Dependencies:** Faire Ward routes (**PARTIAL** — listing
and purchase flows exist in spec), Treasury/Lightning
integration (**DESIGN** — Treasury routes exist but no
real Lightning channel connected), market 3D zone
(**NOT STARTED**)

**Status: NOT STARTED**

---

### Beat 15: Walk into a garage — drive away in Kingdom Kart

**Experience:** The player's Manor has a garage. Inside is a
kart. The player gets in, and the game transitions seamlessly
into Kingdom Kart — same identity, same party, same crest on
the vehicle.

**Keep operations:**
- The current Kingdom session grant is extended or a new
  `bridge/session/grant` is issued for Kingdom Kart with
  kart-specific capabilities
- `bridge/guild/party/temporary` → if the player has a party,
  the same party carries over to Kart
- `bridge/chronicle/publish` → after the race, a signed
  result is published ("Entered Kingdom Kart — first race")

**Game operations:**
- The garage door opens (zone transition)
- Kingdom Kart (SuperTuxKart fork) launches as a new child
  process, inheriting the Macksie session
- The player's kart displays their crest and colors
- If in a party, party members appear in the race lobby
- The transition is the final "holy shit" — the player
  realizes the entire experience is one connected world,
  not separate apps

**Bridge messages:**
- `bridge/session/grant` (new grant for Kart)
- `bridge/guild/party/temporary` (party carryover)
- `bridge/chronicle/publish` (race entry/result)

**Dependencies:** Kingdom Kart fork (**NOT STARTED**),
cross-game session handoff (**DESIGN** — Bridge spec covers
session grants but cross-game transition UX is unwritten),
SuperTuxKart integration (**NOT STARTED**)

**Status: NOT STARTED**

---

## Placeholder room specification

For the initial demo, not every Ward surface will be fully
functional. A placeholder room must still deliver the emotional
beat. The minimum for each placeholder:

| Element | Requirement |
|---------|-------------|
| **Sigil** | The Ward's crest, rendered in-world on the door and inside the room (gold on dark, Macksie visual language) |
| **Name** | The Ward name displayed prominently — "VAULT", "CHRONICLE", "HARP" |
| **One-sentence pitch** | A readable inscription inside the room explaining what the Ward does (e.g., "Your files, encrypted, synced across your own devices. Nobody else can read them.") |
| **Ambient detail** | The room should feel alive — a chest for Vault, books for Chronicle, instruments for Harp, stalls for Faire. Even empty, it should be beautiful. |
| **Interactive object** | At least one clickable object that demonstrates the concept — a chest that opens, a book that shows a sample page, a jukebox that plays a tone. |
| **No "coming soon"** | The illusion must not break. The room is not a placeholder — it is a Ward that happens to be quiet today. |

---

## The demo dependency graph

What must exist before the fifteen beats can be walked end to end:

```
Keep HTTP API ─────────────────── EXISTS
  │
  ├── Kin protocol ────────────── EXISTS
  │     └── Relationships ─────── EXISTS (tested with real Keeps)
  │
  ├── Vault encryption (H-06) ─── EXISTS
  │     └── Per-object CEK ────── EXISTS (11 tests)
  │
  ├── Chronicle ledger ────────── EXISTS (10-step drill)
  │
  ├── Bridge spec ─────────────── DESIGN (schemas written, no code)
  │     ├── bridge/session/* ──── DESIGN
  │     ├── bridge/portrait/* ─── DESIGN
  │     ├── bridge/vault/* ────── DESIGN
  │     ├── bridge/chronicle/* ── DESIGN
  │     └── bridge/treasury/* ─── DESIGN
  │
  ├── Kingdom (Veloren fork) ──── NOT STARTED
  │     ├── Plaza zone ────────── NOT STARTED
  │     ├── Manor instance ────── NOT STARTED
  │     ├── Ward rooms ────────── NOT STARTED
  │     └── Multiplayer ──────── EXISTS (Veloren native)
  │
  ├── Kingdom Kart (STK fork) ─── NOT STARTED
  │
  ├── Tauri app (Manor shell) ─── PARTIAL
  │     └── Dashboard UI ──────── NOT STARTED
  │
  └── Process orchestration ───── NOT STARTED
        (Tauri → Keep → Kingdom → Kart spawning)
```

**Critical path:** Bridge implementation → Kingdom fork → Manor
instance → Ward rooms → placeholder content → Kart transition.

The protocol is ready. The game is not. The demo is a game
engineering project sitting on top of a finished protocol.

---

## The one thing to hold onto

The killer demo is the conversion event for everything that comes
after. The GitHub, the contributors, the YouTubers, the press,
the funding conversations — they all come from a stranger
downloading Macksie and spending ten minutes simply exploring
their Manor, walking through Plaza, and discovering how the
modules connect.

Build the demo. Ship the demo. Everything else follows.
