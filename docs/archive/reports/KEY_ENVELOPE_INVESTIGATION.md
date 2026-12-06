# Investigation: "Encrypted key payload is missing the exchange key"

**Bug flagged in:** commit `63a30d3` (`feat(linux-app): shared palette + the nine doors`)
**Commit message extract:**

> the app exited after the embedded Core failed on a pre-existing key
> problem in the real state dir ('Encrypted key payload is missing the
> exchange key'), which is unrelated to this change.

**Date:** 2026-08-02
**Scope:** research only — no fix, no commit.

---

## 1. Where is the "encrypted key payload"?

The file is `keys.json` in the Core state directory. On a standalone Linux
desktop the state directory is `~/.config/macksie/` (resolved by
`paths::state_dir`, `core/src/paths.rs:117`); in the Tauri linux-app it is
Tauri's `app.path().app_data_dir()` — typically
`~/.local/share/com.macksie.desktop/`. These are **two separate state
directories** holding independent key files.

`keys.json` has three on-disk formats:

| Version | Shape | Wrapping |
|---------|-------|----------|
| 1 | Plaintext `StoredDeviceKey` | None (0600 file) |
| 2 | `EncryptedDeviceKey` — AES-256-GCM, single passphrase slot | Legacy (test-only) |
| 3 | `EncryptedDeviceKeyV3` — AES-256-GCM data key, multi-slot key-wrap | Production |

The struct that is serialised inside the ciphertext (all versions) is:

```rust
// core/src/crypto.rs:37-42
struct StoredDeviceKey {
    version: u8,
    algorithm: String,
    private_key: String,
    #[serde(default)]
    exchange_private_key: Option<String>,
}
```

`exchange_private_key` is the field that is supposed to hold the X25519
exchange private key (base64-encoded, 32 bytes). It is `Option<String>`
with `#[serde(default)]`, so a v1 plaintext file written before the
exchange key existed deserialises with this field as `None`.

The error message is emitted by `device_keys_from_stored`:

```rust
// core/src/crypto.rs:489-492
let exchange = stored
    .exchange_private_key
    .ok_or_else(|| "Encrypted key payload is missing the exchange key".to_string())?;
```

This function is called from the v2 and v3 loading paths inside
`load_or_create_device_keys_for_kind` (lines 355 and 363), but **never**
from the v1 plaintext path — the v1 path has its own inline exchange-key
generation logic (lines 382-398).

---

## 2. What is the expected shape?

The code expects `StoredDeviceKey` inside the encrypted payload to always
have `exchange_private_key: Some(base64_encoded_32_bytes)`.

`device_keys_from_stored` (line 478) is called after decryption and treats
a missing exchange key as fatal. It is the only path that enforces this —
the v1 plaintext loader at lines 382-398 generates a missing exchange key
on the fly and is tolerant.

### What the code finds on Maxwell's existing `~/.config/macksie/keys.json`

```json
{
  "version": 1,
  "algorithm": "ed25519",
  "private_key": "VyGlwfSv7uBKpyL0JUX9nuWG67SGTgkR1ymfaDXbJdg=",
  "exchange_private_key": "EBQvRw2RZjIdLouIelWShQfElQgfRKl/+lorU0o2/Nc="
}
```

This is a v1 **plaintext** file with the exchange key present. The v1
plaintext loading path handles this correctly (line 382: `Some(enc)`
branch). The standalone `macksie-core.service` uses this directory and
starts fine.

### What the Tauri app finds in its own state directory

The Tauri app's `base_dir` (`~/.local/share/com.macksie.desktop/`) holds
an independently created `keys.json`. Claude's earlier investigation
confirmed it is v3 encrypted, decrypts successfully, but the inner
`StoredDeviceKey` has no `exchange_private_key` field. This was written
by an older build of the encryption code that did not include the exchange
key.

### What the code would find on a theoretical pre-exchange-key v1 file

A v1 plaintext file created before commit `2dbe054`:

```json
{
  "version": 1,
  "algorithm": "ed25519",
  "private_key": "VyGlwfSv7uBKpyL0JUX9nuWG67SGTgkR1ymfaDXbJdg="
}
```

No `exchange_private_key` field. Thanks to `#[serde(default)]`, this
deserialises as `StoredDeviceKey { exchange_private_key: None }`.

---

## 3. Why is it missing? — tracing the three buggy code paths

There are **three** code paths that encrypt a v1 plaintext (or v2
encrypted) file to v3 without ensuring the exchange key is present. All
three are in `core/src/crypto.rs`.

### Path A: `encrypt_device_key_file` (line 852)

```rust
// core/src/crypto.rs:852-866
pub fn encrypt_device_key_file(path: &Path, passphrase: &str) -> AppResult<()> {
    let text = fs::read_to_string(path)?;
    let value: serde_json::Value = serde_json::from_str(&text)?;
    // ... reject if already v2/v3 ...
    let stored: StoredDeviceKey = serde_json::from_value(value)?;
    let encrypted = encrypt_stored_key_v3(&stored, passphrase, None)?;
    write_encrypted_v3(path, &encrypted)
}
```

This reads the file, deserialises it into `StoredDeviceKey`, and encrypts
it as-is via `encrypt_stored_key_v3`. If the file lacks
`exchange_private_key`, the v3 ciphertext will contain a `StoredDeviceKey`
with `exchange_private_key: None`. When this v3 is later loaded,
`device_keys_from_stored` fails.

Called from:
- `protect_device_keys_with_platform_store`, catch-all branch (line 192)
  — this is the path the linux-app calls at startup
- `backup.rs` test helper (line 409)

### Path B: `protect_device_keys_with_platform_store`, v2→v3 migration (line 183)

```rust
// core/src/crypto.rs:183-189
Some(2) => {
    let encrypted: EncryptedDeviceKey = serde_json::from_value(value)?;
    let stored = decrypt_stored_key(&encrypted, secret.as_str())?;
    let migrated = encrypt_stored_key_v3(&stored, secret.as_str(), None)?;
    return write_encrypted_v3(&path, &migrated);
}
```

If the decrypted `StoredDeviceKey` from a v2 file lacks the exchange key,
the migrated v3 will also lack it. The decrypted stored is passed directly
to `encrypt_stored_key_v3` with no exchange-key check.

### Path C: `enable_device_key_recovery_with_secret`, v2 branch (line 253)

```rust
// core/src/crypto.rs:253-256
Some(2) => {
    let legacy: EncryptedDeviceKey = serde_json::from_value(value)?;
    let stored = decrypt_stored_key(&legacy, platform_secret)?;
    encrypt_stored_key_v3(&stored, platform_secret, Some(recovery_secret))?
}
```

Same pattern: re-encrypts the decrypted stored without checking for or
generating the exchange key.

### The v1 plaintext loader is NOT affected

The v1 plaintext loading path inside `load_or_create_device_keys_for_kind`
(lines 382-425) correctly handles missing exchange keys. It generates a
fresh one when `exchange_private_key` is `None`:

```rust
// core/src/crypto.rs:392-398
} else {
    let mut rng = UnwrapErr(SysRng);
    let mut key = [0u8; 32];
    rng.fill_bytes(&mut key);
    exchange_private = key;
    needs_save = true;
};
```

And then constructs a `complete` `StoredDeviceKey` with the exchange key
included before encrypting to v3 (lines 400-406):

```rust
// core/src/crypto.rs:400-406
if let Some(passphrase) = passphrase {
    let complete = StoredDeviceKey {
        version: 1,
        algorithm: "ed25519".to_string(),
        private_key: private_key_str,
        exchange_private_key: Some(STANDARD.encode(exchange_private)),
    };
    let encrypted = encrypt_stored_key_v3(&complete, passphrase, None)?;
    write_encrypted_v3(path, &encrypted)?;
```

This is correct. The bug is **not** in the loading path — it is in the
three encryption/migration paths that bypass it.

---

## 4. Migration bug or fresh-state bug?

**This is a migration bug.** Evidence:

### Fresh state works correctly

When no `keys.json` exists, `load_or_create_device_keys_for_kind` (lines
437-459) generates both the signing key and the exchange key and writes
them to disk:

```rust
// core/src/crypto.rs:437-450
let mut rng = UnwrapErr(SysRng);
let signing_key = SigningKey::generate(&mut rng);
let mut exchange_private = [0u8; 32];
rng.fill_bytes(&mut exchange_private);

let stored = StoredDeviceKey {
    version: 1,
    algorithm: "ed25519".to_string(),
    private_key: STANDARD.encode(signing_key.to_bytes()),
    exchange_private_key: Some(STANDARD.encode(exchange_private)),
};
```

A brand-new state directory always gets a `keys.json` with the exchange
key — in both the plaintext creation path (line 452-457) and the
encrypted creation path (line 449-451).

### The v1 plaintext loader self-heals

When a v1 plaintext file without the exchange key is loaded by the
standalone daemon (no passphrase), the loader generates one and writes it
back (the `needs_save = true` branch at line 413). Any v1 plaintext file
that has ever been loaded by the post-`2dbe054` standalone daemon has
been healed.

### The encryption paths don't self-heal

`encrypt_device_key_file` and the v2→v3 migration in
`protect_device_keys_with_platform_store` bypass the self-healing loader.
They read the raw file (or decrypt the v2 payload) and re-encrypt
directly — freezing the gap into v3 format where `device_keys_from_stored`
treats it as fatal.

### Git history confirms the timeline

The `StoredDeviceKey` struct at commit `0893130` ("Make macksie-core a
portable, embeddable library") and all prior commits had only three
fields:

```rust
// git show 0893130:core/src/crypto.rs
struct StoredDeviceKey {
    version: u8,
    algorithm: String,
    private_key: String,
}
```

The `exchange_private_key: Option<String>` field was added in commit
`2dbe054` ("Commit the overnight protocol implementation work"). Any
`keys.json` created before that commit is a v1 plaintext without the
exchange key.

### The triggering scenario

1. The Tauri linux-app's `base_dir` (`~/.local/share/com.macksie.desktop/`)
   contains a `keys.json` that was created by an older build — either a
   v1 plaintext without `exchange_private_key`, or a v3 that was encrypted
   from such a v1 via `protect_device_keys_with_platform_store`.
2. On the next launch, `protect_device_keys_with_platform_store` is called
   again (`linux-app/src/main.rs:299`). If the file is v1 plaintext, it
   hits the catch-all branch (line 192) and calls
   `encrypt_device_key_file`, which encrypts the gap to v3.
3. `start()` calls `load_device_keys_with_secret()` → decrypts the v3 →
   `device_keys_from_stored()` → **fatal error**: "Encrypted key payload
   is missing the exchange key".

Alternatively, if the v3 was already written by a previous launch of the
same buggy code, step 2 is skipped and step 3 fires immediately.

---

## 5. What is the minimum fix?

The minimum fix is in `encrypt_device_key_file` (`core/src/crypto.rs`,
line 852). After deserialising the plaintext `StoredDeviceKey`, check
whether `exchange_private_key` is `None`. If it is, generate a fresh
X25519 private key (32 random bytes via the existing `UnwrapErr(SysRng)`
pattern) and set it on the `StoredDeviceKey` before passing it to
`encrypt_stored_key_v3`. The same check-and-fill must be applied to the
v2→v3 migration in `protect_device_keys_with_platform_store` (line 186)
and the v2 branch of `enable_device_key_recovery_with_secret` (line 254)
— anywhere a `StoredDeviceKey` from an older source is re-encrypted
without going through the tolerant v1 loader.

Additionally, `device_keys_from_stored` (line 478) should be made
self-healing for v3 files that were already written with the gap: instead
of returning a fatal error when `exchange_private_key` is `None`, it
should generate a fresh exchange key and return a `DeviceKeys` with it.
This heals existing broken v3 files without rotating the signing identity.

---

## 6. What would a migration look like?

Existing state directories fall into three categories:

### (a) Already-correct state

v1 plaintext with exchange key present, or v3 whose inner payload has the
exchange key. No migration needed — these load correctly today. Maxwell's
`~/.config/macksie/keys.json` is in this category.

### (b) v1 plaintext without exchange key

Pre-`2dbe054` file, never loaded by a post-`2dbe054` standalone daemon.
No explicit migration needed — the fix to `encrypt_device_key_file`
generates the exchange key at encryption time, so the next call to
`protect_device_keys_with_platform_store` produces a correct v3 file.

### (c) v3 encrypted without exchange key

This is the broken state — a v3 file whose inner `StoredDeviceKey` has
`exchange_private_key: None`, created by one of the buggy encryption
paths. The Tauri app's `~/.local/share/com.macksie.desktop/keys.json`
is in this category.

The fix to `encrypt_device_key_file` alone does not heal this — the v3
file is already written with the gap frozen in. Two migration options:

1. **Self-heal in `device_keys_from_stored`:** when `exchange_private_key`
   is `None`, generate a fresh exchange key, update the `StoredDeviceKey`,
   and signal the caller to re-write the file. This preserves the signing
   identity and is a one-time heal. The v1 plaintext loader already does
   exactly this — the v3 path should match its behaviour.

2. **Delete and regenerate:** too destructive — the signing key (and
   therefore the device's identity, all pairings, grants, and signed
   history) would rotate. Not acceptable.

Option 1 is the right migration: the signing key is preserved, only the
missing exchange key is generated fresh. This is safe — the exchange key
is independent from the signing key (separate keypair, separate purpose).

---

## 7. What is the test that catches the regression?

A single test would have caught this before ship:

**Test: "encrypt_device_key_file fills in missing exchange key on legacy plaintext"**

1. Create a v1 plaintext `keys.json` **without** `exchange_private_key` —
   the exact format that existed before commit `2dbe054`:
   ```json
   {"version":1,"algorithm":"ed25519","private_key":"<base64 32 bytes>"}
   ```
2. Call `encrypt_device_key_file(&path, "test-passphrase")`.
3. Load the resulting v3 file via
   `load_or_create_device_keys_with_passphrase(&path, Some("test-passphrase"))`.
4. Assert that loading succeeds (does not error with "missing the exchange
   key").
5. Assert that the loaded `DeviceKeys` has a valid exchange public key
   (32 bytes, non-zero).

The closest existing test is
`explicit_migration_encrypts_keys_without_changing_identity` (line 1069),
but it creates keys via `load_or_create_device_keys` — which always
includes the exchange key in the v1 file — then encrypts. It never tests
the scenario where the source v1 file lacks the exchange key. A companion
test that starts from a pre-exchange-key v1 file would have caught this
bug in CI.

---

## Summary of affected code paths

| Path | File:Line | Buggy? |
|------|-----------|--------|
| `encrypt_device_key_file` | `crypto.rs:852` | **Yes** — encrypts v1 as-is, no exchange-key fill |
| `protect_device_keys_with_platform_store` v2→v3 | `crypto.rs:183` | **Yes** — re-encrypts decrypted stored as-is |
| `enable_device_key_recovery_with_secret` v2 branch | `crypto.rs:253` | **Yes** — re-encrypts decrypted stored as-is |
| `load_or_create_device_keys_for_kind` v1 loader | `crypto.rs:382` | No — correctly generates missing exchange key |
| `load_or_create_device_keys_for_kind` fresh creation | `crypto.rs:437` | No — always includes exchange key |
| `device_keys_from_stored` (v2/v3 loader) | `crypto.rs:478` | Correctly rejects, but no self-heal — could be improved |

## Conclusion

This is a **migration bug**, not a fresh-state bug. The code that creates
new keys always includes the exchange key. The code that loads v1
plaintext keys tolerates a missing exchange key and self-heals. But three
encryption/migration paths — `encrypt_device_key_file`, the v2→v3 branch
of `protect_device_keys_with_platform_store`, and the v2 branch of
`enable_device_key_recovery_with_secret` — convert v1 plaintext or v2
encrypted files to v3 format without checking for or generating a missing
exchange key, freezing the gap into a format where it becomes fatal on
the next load.

---

## Addendum (Qwen, 2026-08-02, correcting my own earlier note)

I wrote an earlier version of this document that misdiagnosed the root
cause. My earlier note said:

> "The v1 plaintext loader auto-migrates. The specific error message
> comes from the v3 decrypted loader. The affected artifact is a v3
> container with a v1 inner payload lacking an exchange key — not a
> stale v1 plaintext file."

That conclusion was half right and half wrong.

**What was right:** the specific error message `"Encrypted key payload
is missing the exchange key"` does come out of `device_keys_from_stored`
on the v3 decrypted loader (crypto.rs:489-492). That function really
does fail closed. The regression tests I added in `core/src/crypto.rs`
lock that behavior:

- `v1_payload_without_exchange_key_is_auto_migrated_and_persisted` —
  the v1 plaintext loader self-heals, persists, reloads with the same
  keys.
- `device_keys_from_stored_fails_closed_when_exchange_key_is_missing` —
  direct call with `exchange_private_key: None` returns the exact error
  the Home app reported.
- `fresh_state_directory_writes_both_signing_and_exchange_keys` — a
  fresh state directory writes both keys from the start.

**What was wrong:** I concluded that the v1 plaintext loader is the
"migration path" and that the affected artifact must be something
other than a stale v1 plaintext file. The fuller investigation above
shows the real picture: the bug is not in the v1 loader (which is
correct and self-healing); the bug is in three encryption paths
(`encrypt_device_key_file`, the v2→v3 branch, and the v2 branch of
`enable_device_key_recovery_with_secret`) that re-encrypt a
`StoredDeviceKey` without checking for or generating a missing
exchange key. The v1 loader is fine; the three encryption paths are
what freeze the gap into v3 format where it becomes fatal on the
next load.

The fix options are the same either way. Option 1 (delete the file,
regenerate both keys) works today but rotates the device identity.
Option 2 (manual migration: decrypt, add exchange key, re-encrypt)
preserves the signing identity. Option 3 (auto-migrate in
`device_keys_from_stored` for v3 files that lack the exchange key)
extends the v1 loader's self-heal behavior to v3. The protocol
question — whether an exchange key may be generated fresh for an
existing signing identity — applies to options 2 and 3.

The fuller investigation above is the authoritative version. My
earlier note is superseded by it; this addendum is the correction.
