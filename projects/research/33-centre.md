# 33 · Centre

## 1. What it is
You: your mark, your name, your keys and devices. The middle circle stands for Heaven and Hell.

## 2. How it works
- Identity and devices: `core/src/accounts.rs`, `routes/accounts.rs` (`/accounts/me`, `/me/backup`, `/devices`, `/devices/pending|approve|deny|revoke`, `/tongue`, `/layout`, `/pins`, `/iptv`, `/shop`, `/family/*`), `device_join.rs`, `pairing.rs`, `kin.rs` and `routes/kin.rs` (`/kin/people`, `/kin/revocations`, `/kin/glass`, `/kin/relationships/end`). Contacts: `routes/contacts.rs`. Notifications: `routes/notifications.rs`. The Tongue (language) is the first question at entry.
- **Heaven and Hell** (`routes/centre.rs`, `core/src/darkside.rs`): the Dark Side room where the Table casts content that is lawful but flagged. Default dark; an adult must lift the veil in Sanctuary feed preferences; child and linked-child accounts are hard-blocked and the road answers them as if the room does not exist. Everything is stamped `marked_red`. Harassment can still be flagged inside it. Public ledger road: `/api/v1/centre/ledger`.
- Safety/consent: Sentinel reports (`routes/sentinel.rs`), Sanctuary policy (`sanctuary.rs`), Chronicle private timeline (`chronicle.rs`, export with deletion tombstones).
- The Centre cell can never be re-hung or quieted (`faces.js` `resolveSpaces`).

## 3. How it looks
- Desktop: `#/` — the butterfly home with Xu at the centre ("the circle in the middle is Heaven and Hell — it is you"; `app.js` ~3455). Porch: the homepage's centre circle is a wake-touch, never a door. Red marking is a shipped safety gate; elsewhere red means errors only.
- Accent #5E2B97 on paper #FAFAF7 with ink #1D2521 (`dist/shared/palette.css`; the palette's variable names still say "gold", a legacy handle).

## 4. How it connects
- Everything: it is the account, the devices (Beacon, Files), the Table's verdicts (13), Invite (6), Kin grants for Photos and Files.

## 5. Honest state
Built and live (identity, devices, Kin, the Centre room). Device pairing and recovery guidance are listed as foundation work in the plan doc and I did not test a full two-device proof.

## 6. Gaps + smallest next step
- Gap: recovery path if all devices are lost; no member 'export everything' screen found.
- Smallest step: a plain 'what happens if I lose my devices' page on the Centre, then test restore end to end.

## Law check
No kings: identity belongs to the member. Check the Tongue list: it includes Selwa, an invented language (`accounts.rs`).
