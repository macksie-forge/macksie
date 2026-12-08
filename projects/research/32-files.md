# 32 · Files

## 1. What it is
Everything you keep, named, findable, and kept in step across your own machines.

## 2. How it works
- Desktop face `#/sync` (`renderSyncFace`, `linux-app/dist/app.js` ~5335): it **only reads**. Sections: Syncthing on this machine (folders with state idle/error, files still to come, errors, other machines; button "Open Syncthing" at 127.0.0.1:8384), Member backup (who holds it, who this member holds for, last run), Mesh peers.
- Core: `core/src/files.rs`, `routes/sanctuary.rs` (`/api/v1/files/list|upload|download`, `/files/{id}/content`, `/api/v1/sync/pull`), `core/src/sync.rs` (same-identity multi-device sync of messages, trusted devices, contacts, planner and saves, every 45 s), `core/src/vault_crypto.rs`, `routes/vault.rs` (`/vault/files/{id}/share|shares`, `/vault/shared-with-me`), `core/src/backup.rs`, `member_backup.rs`.
- The library's roots (pictures, files, music) are plain folders; the node's own sync carries uploads onward ("the app is a face over the sync, never a second silo").
- Automatic daily backups go to the member's chosen holders (status doc).
- Game saves: newest wins, replaced copy kept (Melee).
- Sharing: explicit, signed grants.

## 3. How it looks
- Desktop: the Sync page. In the clone the Files browse appears inside the Portrait face; space 32's `face` text says "your files also browse inside Portrait (space 7)". Porch: tile "Members only: Files lives in the app".

## 4. How it connects
- Photos (7) and Library (9) share its folders; Melee saves; Beacon/mesh peers; Fair (held backups); Centre (devices).

## 5. Honest state
Built partial. The sync and backup face is real but read-only and depends on Syncthing being installed and reachable (the face says so in words when it is not). A dedicated file browser of its own is not there. The vault client-side-encryption/key-recovery story in the plan is not verified.

## 6. Gaps + smallest next step
- Gap: file browse, search and upload as their own screen.
- Smallest step: lift the Portrait face's Files section into its own `#/files` page.

## Law check
Data stays on the member's machines. Backup holders are other members: keep their view encrypted (sealed envelopes, per `member_backup`).
