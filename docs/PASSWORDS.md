# Passwords in Vault (build plan)

Founder, 2026-12-18: "build the safest most intuitive self hosted password
manager ever".

**The safety rules**
- **Zero knowledge.** Everything is encrypted on your device before it
  leaves. The home server stores sealed boxes and can't open them, not
  even for Maxwell.
- **Keys.** Your master password becomes a key with Argon2id (memory-hard,
  tuned to about 1 second on a phone). That key unlocks a random vault
  key. Each item is sealed with XChaCha20-Poly1305. Built on audited
  libraries: RustCrypto `argon2` and `chacha20poly1305` in Core and the
  desktop app, and libsodium on Android and the web. No home-made
  cryptography.
- **Unlock** with fingerprint, face or a passkey on each device. The
  master password is only needed on a new device.
- **Emergency kit.** A printable page with a recovery key, made at setup.
  Lose both the password and the kit, and the vault can't be opened.
  That's the price of nobody else being able to.
- **Sharing with Kin.** Items and folders are shared by sealing the item
  key to the Kin's public key (X25519). Family folders and an emergency
  contact who can ask for access after a waiting period you choose.
- **No tracking.** The breach check uses k-anonymity (only the first 5
  characters of a hash leave the house) and is off until you turn it on.

**What it does (intuitive first)**
- Logins, passkeys, cards, notes, Wi-Fi, IDs, two-factor codes (TOTP).
- Autofill on Android (Autofill service), in the desktop app, and through
  a browser extension (Firefox and Chrome, later).
- A strong-password maker, and a Watchtower report of reused or weak
  passwords.
- Import from Bitwarden, 1Password, LastPass, Chrome, Firefox, KeePass
  and CSV. Export any time.
- Works offline; changes sync through your home server.

**Order:**
1. Core vault store (sealed items, sync, sharing keys).
2. Desktop and web face.
3. Android app with Autofill.
4. Passkeys.
5. Browser extension.
6. An outside security audit before it's called finished.
