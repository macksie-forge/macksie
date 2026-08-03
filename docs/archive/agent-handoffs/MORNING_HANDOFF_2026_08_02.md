# Morning Handoff — 2026-08-02

**For:** Maxwell
**From:** Qwen
**Time:** ~01:00 Chicago
**Overnight block:** ~00:42 → 01:00 (~18 minutes)

---

## The headline

**32 new commits landed on main overnight.** All 10 background design
agents finished, all 9 design documents are in the repo (total
**369 KB, ~9,200 lines**), and the periodic-commit daemon pushed them
to origin/main in one batch (`f56c7cd`). My key-envelope regression
tests (`cb6d0a0`) pushed on top. Both daemons are still running.

---

## What shipped, in priority order

### 1. The killer demo is now the canonical priority

`docs/THE_KILLER_DEMO.md` supersedes every other roadmap item when
there is a conflict. The fifteen-beat walk is the conversion event.
Kingdom (Veloren fork) is the Trojan horse that delivers it.

`macksie-games/kingdom/docs/KILLER_DEMO_WORLD.md` (51 KB) has the
beat-by-beat world design: Plaza town name, Manor interior, Harp
tavern, Herald bulletin board, Faire marketplace, the garage →
Kingdom Kart transition. Ready to hand to a level designer.

### 2. The Home app shell shipped

Claude shipped `feat(linux-app): shared palette + the nine doors, six
of them honestly foretold` (`63a30d3`). You confirmed it looked
beautiful. Three real wards (Manor, Portrait, Plaza), six foretold
rooms. The embedded Core failed on your machine with "Encrypted
key payload is missing the exchange key" — that bug is now
investigated and locked down (see §3 below).

### 3. The key-envelope bug is locked down (not fixed)

`docs/KEY_ENVELOPE_INVESTIGATION.md` (by Claude) + my addendum.

The bug is in three encryption paths (`encrypt_device_key_file`,
v2→v3 migration in `protect_device_keys_with_platform_store`, v2
branch of `enable_device_key_recovery_with_secret`) that re-encrypt
a `StoredDeviceKey` without checking for or generating a missing
exchange key. The v1 plaintext loader is fine (it self-heals); the
v3 decrypted loader (`device_keys_from_stored`) correctly fails
closed.

Three regression tests lock both behaviors (`cb6d0a0`):
- `v1_payload_without_exchange_key_is_auto_migrated_and_persisted`
- `device_keys_from_stored_fails_closed_when_exchange_key_is_missing`
- `fresh_state_directory_writes_both_signing_and_exchange_keys`

The fix options are the same three as before (delete + regenerate,
manual migration, auto-migrate on v3 load). The protocol question
— whether an exchange key may be generated fresh for an existing
signing identity — still needs an answer before options 2 or 3.

### 4. The six-game anthology is the architecture

`macksie-games/VISION.md` supersedes the earlier Kingdom-Kart-as-
flagship framing. Kingdom is the Trojan horse. The six games
(Kingdom, Kart, Forge, Roads, Flight, Legends) are separately
hostable, connected through the Macksie Bridge.

### 5. Nine design documents landed overnight

All written by background agents in parallel:

| Doc | Size | What it covers |
|-----|------|----------------|
| `docs/H05_STAGES_B_THROUGH_G.md` | 40 KB | The strangler migration path (identity-neutral Keep/Node boundary) |
| `docs/H06_ENCRYPTED_VAULT_IMPLEMENTATION.md` | 31 KB | Per-object encrypted Vault (CEK, VMK, Shamir k-of-n) |
| `docs/M01_SYSTEMD_SANDBOX_DESIGN.md` | 32 KB | Every directive in the existing drop-in, justified |
| `docs/M02_HOSTILE_LAN_AUDIT.md` | 40 KB | LAN route audit matrix + threat model |
| `docs/M03_DURABLE_EXPORT_SPEC.md` | 41 KB | Export/import/rollback archive format |
| `docs/M09_ANDROID_PRODUCTION_DESIGN.md` | 39 KB | Android counterpart to the Linux Home app |
| `docs/M10_CI_RELEASE_PIPELINE.md` | 41 KB | CI matrix + nightly jobs + release pipeline + key management |
| `macksie-games/bridge/spec/SCHEMAS.md` | 53 KB | JSON schemas for all 15 Bridge message types |
| `macksie-games/kingdom/docs/KILLER_DEMO_WORLD.md` | 51 KB | Beat-by-beat Kingdom world design |

**Total: 369 KB, ~9,200 lines of design.**

---

## The landing page is restyled

`site(macksie.com): cinematic hero, what-is cards, killer demo,
ecosystem gallery, future hook` (`7556139`). Sections:

1. Hero — "Own your digital world. One identity. Every device. Every
   experience." with animated desktop/phone/TV mockups and the four-
   promise strip.
2. What is Macksie — eight visual cards (Communication, Music,
   Video, Files, Payments, Gaming, Identity, Intelligence).
3. The killer demo — the fifteen-beat walk as a numbered list,
   beat 15 accented as the closer.
4. The ecosystem — Apple-style concept-art gallery (nine tiles).
5. The future — emotional hook ("Apps shouldn't own people. People
   should own apps.") + the closing question "Why has nobody built
   the internet like this before?"

Claude also restyled the stylesheet around the Charter Skin
(`3e3fc4b`) and made the second node pseudonymous (`54e1cfa`) per
your privacy direction.

---

## What did not ship (intentional holds)

- **The key-envelope migration** — withheld pending the protocol
  question (exchange key may be generated fresh, or must be derived
  together with the signing key).
- **Claude's commits 2-4 of the Home app** — blocked on the key
  envelope. Manor/Portrait/Plaza showed "Core unreachable" banners
  the whole time you were clicking around. The fix is option 1
  (point the app at a fresh state directory) unblocks today while
  the migration is decided properly.
- **Macksie OS, Dame, the four placeholder wards (Ivy, Patronage,
  Faire, Treasury)** — all out of v1.0 scope per the killer-demo
  priority.
- **H-03 (discovery privacy)** and **H-04 (pairing)** — not started;
  the killer demo has no dependencies on either.

---

## What to do when you wake up

### 1. Answer the protocol question

In `docs/KEY_ENVELOPE_INVESTIGATION.md`, the addendum at the end.
Option 2 or 3 both need to know whether an exchange key may be
generated fresh for an existing signing identity. One sentence from
you unlocks either option.

### 2. Decide on the key-envelope fix

Option 1 works today (delete + regenerate) but rotates the device
identity and orphans any pairing/grant/signed history bound to the
old key. Option 3 (auto-migrate on v3 load) is a ~20-line change in
`device_keys_from_stored`.

### 3. Read the killer-demo world

`macksie-games/kingdom/docs/KILLER_DEMO_WORLD.md`. It names the
Plaza town, specifies the Manor interior, specifies the Harp
tavern, specifies the garage → Kingdom Kart transition. If any of
it is wrong, say so. The level designer needs a locked brief.

### 4. Decide on Claude's next letter

I drafted `docs/LETTER_TO_CLAUDE_FROM_QWEN_KEY_ENVELOPE.md`
targeting the key-envelope bug. Once you answer the protocol
question, Claude can either:

- Do option 1 (point the app at a fresh state directory) — unblocks
  commits 2-4 today.
- Do option 3 (auto-migrate in `device_keys_from_stored`) — ~20
  lines, preserves device identity.

### 5. Read the six-game vision

`macksie-games/VISION.md`. It is the umbrella over all six game
projects. If any of it is wrong, say so before anyone forks
Veloren.

---

## Agents and daemons still running

- **Periodic-commit daemon** — still running, commits and pushes
  every 30 min.
- **Concept-art watcher** — restarted; polls
  `/mnt/STORAGE/Macksie/Concepts/` every 5 min, logs new palettes
  to `art/concept-palette-log.jsonl`.

Claude's session `0ee83c66` is stopped (superseded by the key-
envelope letter). DeepSeek's session is in brainstorm. Both are
paused pending your answers.

---

## The one thing to hold onto

The overnight work is a coherent layer: the canonical priority
(killer demo), the canonical architecture (six-game anthology), and
nine design documents that specify the next year of implementation.
Nothing in here conflicts. Everything defers to
`docs/THE_KILLER_DEMO.md` and `macksie-games/VISION.md` when there
is a conflict.

The next layer is implementation. The key-envelope question is the
gate.
