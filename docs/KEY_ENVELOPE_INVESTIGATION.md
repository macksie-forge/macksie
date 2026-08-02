# Key-envelope investigation — why the embedded Core would not start

**Investigator:** Claude
**Date:** 2026-08-02
**Trigger:** `Failed to start embedded Macksie Core: Encrypted key payload is missing the exchange key`
**Outcome:** root cause found; fix deliberately NOT applied — see "Why I stopped"

---

## What the error actually means

`core/src/crypto.rs:492`, in `device_keys_from_stored`:

```rust
let exchange = stored
    .exchange_private_key
    .ok_or_else(|| "Encrypted key payload is missing the exchange key".to_string())?;
```

`StoredDeviceKey.exchange_private_key` is `Option<String>` with
`#[serde(default)]` (`crypto.rs:36-42`), so a payload written before
exchange keys existed deserializes cleanly with `None`, and the loader then
fails closed. That fail-closed behavior is correct and should stay.

## The envelope is not corrupt

`~/.local/share/com.macksie.desktop/keys.json` — the Tauri app's data
directory, distinct from `~/.config/macksie/`:

- `version: 3`
- `cipher: aes-256-gcm`
- `slots: ["platform"]`

It decrypts successfully. The AEAD tag verifies, the platform slot
unwraps. The failure is one layer inside: the *plaintext* it yields is a
v1 `StoredDeviceKey` with no `exchange_private_key` field. So this is
stale content in a valid modern container, written by an older build.

## Fresh state directories are NOT affected

This matters because the brief assumed the opposite.

Two throwaway Cores were started during this session on fresh state dirs
(`/tmp/mkseed`, `/tmp/mksig`). Both created `identity.json`,
`device.json`, `keys.json` and `auth-token` correctly and served the API —
the signup endpoint was exercised end to end against one of them. The
fresh-key path calls the constructor that writes both keys, so a new
install has never been able to produce this state.

The affected artifact is one pre-existing file on one machine.

## Why the two directories differ

`~/.config/macksie/keys.json` has `exchange_private_key` present and is
fine. The standalone `macksie-core` binary uses that directory and starts
normally.

The desktop app does not use it. `linux-app/src/main.rs:299` calls
`protect_device_keys_with_platform_store(Some(&base_dir))` where
`base_dir` is Tauri's `app_data_dir()` —
`~/.local/share/com.macksie.desktop/`. That directory holds an older,
independently created device key. Two key stores, different ages; only the
newer one has an exchange key.

## Why I stopped

Qwen's brief said to stop if the fix required a migration. It does. Both
available routes are consequential and neither is a bug fix:

1. **Regenerate the device key.** Deleting the envelope makes the app
   start immediately — and silently changes the desktop's device
   identity. Any pairing, grant, or signed history bound to the old
   device key is orphaned. That is a data-loss decision belonging to
   Maxwell, not to an agent clearing a startup error.

2. **Migrate in place.** Derive or generate an exchange key for the
   existing payload, re-wrap, bump the stored version. This is the honest
   fix and preserves the device identity — but it is a key-envelope
   format migration touching key material, which is what the brief
   explicitly withheld. It also needs a decision I am not positioned to
   make: whether an exchange key may be generated fresh for an existing
   signing identity, or whether the pair must be derived together for the
   protocol's guarantees to hold. That is a protocol question.

Route 2 is the right one if the answer to that question is "fresh
generation is acceptable." Someone who owns the protocol should confirm
before anyone writes it.

## What a fix needs

- A decision on the question above.
- A `StoredDeviceKey` version bump so migrated payloads are
  distinguishable from originals.
- A regression test constructing a v1 payload without
  `exchange_private_key`, running it through the loader, and asserting it
  migrates rather than errors — the case no current test covers, which is
  why this reached a user.
- Ideally, a check on why two key stores exist at all. The desktop app
  keeping its own device identity separate from `~/.config/macksie` may be
  intentional, but it doubles the surface for exactly this class of drift.

## Unblocking Home app commits 2–4 today, without any of the above

The three real doors need a *running* Core, not this specific key. Point
the app at a fresh state directory and Manor, Portrait and Plaza will feed
normally. That unblocks the commits while the migration question is
settled properly.

## Correction for the next brief-writer

`linux-app/src-tauri/` does not exist. The Tauri host is
`linux-app/src/main.rs`. This has now appeared in two consecutive briefs.
