# Macksie — Android app

The phone half of the Macksie test world (knight + dame). Native Kotlin,
Jetpack Compose, per the stack verdict in
`RESEARCH-REFRESH-2026-11-27.md` §1: the phone was picked for calls, not
for UI — Telecom ringing, foreground-service types, and WebRTC are
platform-API work, so the app is native and the Rust server stays the
server.

This is the **v1 skeleton** (build step 4): structure, the door, the
butterfly, the session shape, and the encrypted on-device store. No live
server calls yet; every network-facing piece sits behind an interface
with a fake implementation.

## Layout

```
app/src/main/java/com/macksie/app/
  MacksieApp.kt            composition root (hand-rolled; no DI framework)
  MainActivity.kt          session ? butterfly : activation door
  ui/theme/                the Tablet Standard as a palette (stone/parchment/brass)
  ui/butterfly/            ButterflyGrid (33 spaces: 16 + 16 + centre 33)
                           ButterflyHomeScreen + module slots + Talk panel
  ui/activation/           the door: SECRET -> PASSWORD -> EMAIL -> DONE
  auth/                    AuthRepository (interface) + FakeAuthRepository
                           SessionManager: opaque tokens, rotation, reuse detection
                           TokenStore: refresh token, Keystore-wrapped
                           PasswordPolicy: >=12 chars, blocklist, no composition rules
  security/                KeystoreCrypto (AES/GCM wrap), DeviceKeyManager
                           (non-exportable EC keypair for device binding)
  data/db/                 Room + SQLCipher: Contact/Message entities, DAOs,
                           DbKeyProvider (32-byte key, Keystore-wrapped),
                           DatabaseFactory (SQLCipherDriver, sqlcipher-android 4.x)
  data/                    MessageRepository over the local store
```

## What is real vs stubbed

Real (works on device today):
- The activation flow's state machine and password policy.
- Session token model: 15-minute access (memory only), 30-day refresh
  (Keystore-wrapped at rest), rotation with burned-token reuse detection.
- Device keypair generation at activation (public key is what the server
  will record for refresh signing).
- The SQLCipher-encrypted Room database: contacts and messages persist
  on-device; the Talk space in the butterfly reads/writes it.

Stubbed (interface + fake, no server yet):
- `FakeAuthRepository` — any activation word of 8+ characters redeems;
  passwords are policy-checked and forgotten. The real repository calls
  `POST /activate` (single-use activation code, brief §4.2) and `/login`.
- `SessionManagerImpl.simulateExchange` — local token rotation standing
  in for the server refresh endpoint (`RefreshTransport` is the seam).
- The butterfly art: a clean geometric placeholder (flat-top hex wings +
  centre circle, numbered). The layout contract is final; the artwork
  is not.
- Talk transport: messages queue in the local store. No relay, no wake
  channel, no calls yet.

## Build

Needs: a full JDK 17+ (a JRE is not enough — AGP needs javac) and an
Android SDK with platform android-37.1 and build-tools 36+. Gradle
wrapper is pinned to 9.5.0 (AGP 9.3.3 requires Gradle >= 9.5.0),
AGP 9.3.3, Kotlin 2.4.21, compileSdk 37.1 / targetSdk 36 / minSdk 26.

```
./gradlew assembleDebug
```

Verified on megadesk 2026-11-28: BUILD SUCCESSFUL, app-debug.apk
produced. Megadesk specifics: the system Java (25) is a JRE only, so
build with the JDK 17 in the home directory:

```
JAVA_HOME=~/.local/jdk-17 ./gradlew assembleDebug
```

## What's next (in the founder's build order)

1. Messaging transport: WebSocket to the Rust server (signaling +
   store-and-forward relay), the dual wake channels (own FGS socket +
   self-hosted ntfy/UnifiedPush), missed-call/message conversion.
2. Voice + video: stream-webrtc-android, coturn on OVH (direct ports —
   TURN cannot traverse the tunnel), Telecom self-managed ringing,
   per-session TURN credentials from the server.
3. In-app mail: Dovecot stands up server-side first (IMAPS 993 + LMTP +
   submission 587), verified in K-9/Thunderbird, then Jakarta Mail in
   the app with a Room-backed cache.
4. Self-update: signed manifest polling, SHA-256 + signing-cert
   verification, system installer hand-off. One release keystore,
   generated once, backed up offline, never regenerated.
5. The door game cut on macksie.com (win -> tablet glitch -> Klaus ->
   one-time APK download token) that feeds this app's activation.
