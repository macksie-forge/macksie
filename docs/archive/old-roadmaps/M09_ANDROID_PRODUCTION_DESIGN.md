# M-09 · Android Production Design

**Status:** Design — not yet implemented.  
**Counterpart:** Linux desktop app, commit `63a30d3` (Claude, 2026-08-02).  
**Companion docs:** `LETTER_TO_QWEN_FROM_CLAUDE_HOME_APP.md`, `THE_KILLER_DEMO.md`, `MACKSIE_POSITIONING.md`, `MACKSIE_SHARED_PALETTE.md`.

---

## 1 · Architecture

### 1.1 Overview

The Android app is a **full Macksie node** — not a thin client. It embeds the same Rust Core that runs on the Linux desktop, communicates with it over loopback HTTP, and presents a Jetpack Compose UI that mirrors the desktop app's nine-door shell and honest-state discipline.

```mermaid
graph TB
    subgraph "Android App Process"
        direction TB
        UI["Jetpack Compose UI<br/>(MacksieApp)"]
        REPO["MacksieRepository<br/>(observable state)"]
        CLIENT["MacksieClient<br/>(HTTP → loopback)"]
        FFI["core-ffi (UniFFI)<br/>startCore / stopCore / localAuthToken"]
        CORE["macksie-core (Rust)<br/>embedded library"]
    end

    UI --> REPO
    REPO --> CLIENT
    CLIENT -- "HTTP 127.0.0.1:7331<br/>Bearer token" --> CORE
    UI -- lifecycle --> FFI
    FFI -- "block_on(tokio)" --> CORE

    subgraph "External"
        LAN["LAN / Tailscale<br/>port 7332"]
        PEER["Peer Macksie Node"]
    end

    CORE -- "Ed25519-signed Kin events" --> LAN
    LAN --> PEER
```

### 1.2 The Android equivalent of `linux-app/src/main.rs`

The Linux desktop host lives in a single file: `linux-app/src/main.rs` (Tauri). The Android equivalent is split across three Kotlin files and one foreground service:

| Linux `main.rs` responsibility | Android equivalent |
|-------------------------------|--------------------|
| Embed and start the Core | `MacksieCoreForegroundService.kt` — calls `startCoreWithKeySecret()` via UniFFI |
| Discover a running Core (TCP probe) | `MacksieCoreForegroundService.waitForEmbeddedHealth()` — polls `/api/v1/health` 10× |
| Read bearer token from disk | `localAuthToken()` via UniFFI — reads `<state-dir>/auth-token` |
| Validate API paths (`/api/v1/*`, no traversal) | `MacksieClient.validateApiPath()` — **new**, mirrors the desktop's allowlist |
| Transport selection (Unix socket vs TCP) | `MacksieClient` — TCP loopback only (see §3) |
| Notification polling loop | `MacksieRepository.pollNotifications()` — 8 s interval, deduplicates by ID |
| Tauri IPC bridge (`core_request`) | Not needed — Compose calls `MacksieRepository` directly |
| Tray icon / window hide | `MacksieCoreForegroundService` foreground notification |
| Graceful Core shutdown | `MacksieCoreForegroundService.onDestroy()` — calls `stopCore()` |

### 1.3 Process layout

```
┌──────────────────────────────────────────────┐
│  Android app process (com.macksie.home)       │
│                                                │
│  ┌──────────────┐  ┌──────────────────────┐   │
│  │ Compose UI   │  │ Foreground Service    │   │
│  │ (Activity)   │  │ (owns Core lifecycle) │   │
│  └──────┬───────┘  └──────────┬───────────┘   │
│         │                     │                │
│         ▼                     ▼                │
│  ┌──────────────────────────────────────────┐  │
│  │  macksie-core (Rust, in-process)         │  │
│  │  • Tokio runtime (OnceLock<Runtime>)     │  │
│  │  • HTTP server on 127.0.0.1:7331        │  │
│  │  • LAN router on 0.0.0.0:7332           │  │
│  └──────────────────────────────────────────┘  │
└──────────────────────────────────────────────┘
```

The Core runs **in the same process** as the UI. This is intentional: the phone is one node. The foreground service ensures the OS does not kill the process while the Core is doing useful work (continuity ledger advancement, outbox delivery, mesh participation).

### 1.4 Module dependency graph

```mermaid
graph LR
    APP["android/app"] --> FFI["core-ffi"]
    FFI --> CORE["core (macksie-core)"]
    APP --> BOUNCY["BouncyCastle (Ed25519 software)"]
    APP --> JNA["JNA (UniFFI runtime)"]
    APP --> ZXING["ZXing (QR pairing)"]
```

No new modules are introduced. The existing `core-ffi` crate already produces `libmacksie_core_ffi.so` for `arm64-v8a` and `x86_64`.

---

## 2 · Key Storage

### 2.1 Key inventory and residence

| Key | Purpose | Residence | Protection |
|-----|---------|-----------|------------|
| **Identity signing key** (Ed25519) | Signs all Kin events (relationships, grants, revocations, messages) | `keys.json` v3 envelope, data-key wrapped with platform secret | Platform secret in Android Keystore; data-key never plaintext in process memory |
| **Exchange key** (X25519) | Diffie-Hellman key agreement for pairwise encryption | `keys.json` v3 envelope, same slot as identity key | Same as identity key — co-wrapped in the v3 envelope |
| **Device key** (Ed25519) | Proves this specific device in pairing and LAN auth | `keys.json` v3 envelope, same slot | Same as identity key |
| **Platform wrapping secret** (AES-256) | Unwraps the data-key from `keys.json` at Core startup | **Android Keystore** (`AndroidKeySecretStore`) | Non-exportable; never leaves the TEE; AES-256-GCM with randomized IV |
| **Recovery passphrase** (user-chosen) | Second slot in v3 envelope; allows rebinding to a new device | User's memory only; never stored on-device | N/A |
| **Session grants** (signed JSON) | Cached proof that a peer authorized an operation | App private storage (`filesDir/kin/grants/`) | File-mode 0600; readable only by the app's UID |
| **Recipient public keys** (Ed25519) | Verify incoming signed events from peers | App private storage (`filesDir/kin/peers/`) | File-mode 0600; not secret, but integrity-checked |
| **Bearer token** (256-bit random) | Authenticates the UI to the embedded Core's loopback API | `filesDir/auth-token`, mode 0600 | Process-private; never sent over the network |

### 2.2 The exchange-key fix (shared with Linux)

Claude's handoff letter identifies the blocker:

> "Encrypted key payload is missing the exchange key"

This is a **v3 envelope migration issue**, not an Android-specific bug. The existing `keys.json` predates the exchange key becoming mandatory. The fix belongs in `core/src/crypto.rs` (the `load_device_keys_with_secret` path), not in the FFI layer, so both platforms benefit:

1. **`validate_key_slots`** must check for the exchange key in every slot. If a slot contains only the signing key, the function returns a specific error: `KeyEnvelopeMissingField("exchange_key")`.
2. **Migration path:** A new function `macksie_core::crypto::migrate_v2_to_v3_with_exchange(base_dir, secret)` generates a fresh X25519 exchange keypair, adds it to the envelope, and writes v3. This is called once, on first launch after the upgrade, with explicit user consent (a "Migrate keys" button in the Manor recovery card).
3. **Android-specific avoidance:** `AndroidKeySecretStore.secretForCoreStart()` already returns `null` for legacy plaintext v1 files and throws for v2 encrypted files without a Keystore secret. After the migration, all three key types are present and the Core starts cleanly.

### 2.3 Hard constraint: no plaintext identity key in process memory

The identity signing key is **never** held as a plaintext byte array in the Kotlin/Java heap. The flow:

1. `AndroidKeySecretStore.secretForCoreStart()` decrypts the wrapping secret via Android Keystore (the plaintext `String` is returned).
2. The wrapping secret is passed to `startCoreWithKeySecret(basePath, "android", keySecret)` — a UniFFI call into Rust.
3. Inside Rust, `Zeroizing<String>` wraps the secret. After `load_device_keys_with_secret` extracts the data-key, the wrapping secret is zeroed.
4. The data-key is held inside the Core's Rust heap, behind the Tokio runtime. It is never exposed back to Kotlin.
5. The Kotlin-side `String` returned by `secretForCoreStart()` should be explicitly cleared after the FFI call returns. The `MacksieCoreForegroundService` must overwrite the `CharArray` backing the `String` (best-effort on the JVM, but better than nothing).

---

## 3 · Network

### 3.1 Transport: loopback TCP with bearer token

**Decision:** The Android app talks to the embedded Core over **TCP loopback** (`127.0.0.1:7331`). Unix domain sockets are not used.

**Rationale:**

- Android's `LocalSocket` API supports abstract-namespace Unix sockets, but the Core's Unix socket implementation (in `core/src/server.rs`) writes the socket to a filesystem path (`<state-dir>/macksie-core.sock`) with strict permission checks (`0600`, uid-matched). On Android, the app's `filesDir` is already process-private, so the filesystem socket would work — but the `SO_PEERCRED` peer-uid verification used on Linux is not available on Android's Bionic libc.
- The Linux desktop app's `transport.rs` deliberately avoids silent TCP fallback because of the **port-binding attack**: any local process can bind port 7331 before the Core does. On Android, this attack is **mitigated by the application sandbox** — each app runs under a unique UID, and only the Macksie app's process can bind to its own loopback address. Other apps on the same device cannot bind to the Macksie app's loopback port.
- Therefore, TCP loopback on Android is safe without the socket-validation ceremony that Linux requires.

### 3.2 Auth model

The auth model is identical to the Linux desktop:

1. The Core writes a 256-bit random bearer token to `<state-dir>/auth-token` (mode `0600`).
2. The Kotlin UI reads it via `localAuthToken()` (UniFFI).
3. Every HTTP request includes `Authorization: Bearer <token>`.
4. The Core verifies with constant-time comparison and rate-limits after 10 failures per 60 seconds.

No additional auth layer is needed because the token never leaves the device, and the loopback transport is not accessible to other apps.

### 3.3 TLS story: not needed

**Threat model for loopback without TLS:**

| Threat | Applicable? | Mitigation |
|--------|-------------|------------|
| Eavesdropping on loopback traffic | No — loopback never leaves the device | N/A |
| MITM on loopback | No — requires root or kernel exploit | N/A |
| Other apps sniffing loopback | No — Android sandbox isolates per-UID | N/A |
| DNS rebinding to loopback | No — the UI hardcodes `127.0.0.1`, not a hostname | N/A |

**Conclusion:** TLS on loopback would add latency (TLS handshake per connection), complexity (certificate generation, pinning, renewal), and no measurable security benefit. The bearer token is sufficient authentication. TLS is reserved for the LAN router (port 7332), where it is already required by the Kin protocol.

---

## 4 · The Nine-Door UI

### 4.1 Door inventory

The Android app mirrors the Linux desktop's nine-door rail. The doors are defined in a new constant `NINE_DOORS` in `KinModels.kt`, mirroring `DOORS` from `app.js`:

| # | Door | Slug | Sigil | Rail tag | Status on Android at ship |
|---|------|------|-------|----------|---------------------------|
| 1 | Manor | `manor` | ⌂ | Digital Estate | **REAL** — `ManorScreen` (exists, functional) |
| 2 | Portrait | `portrait` | ☺ | Identity & Gallery | **REAL** — `PortraitScreen` (exists, functional) |
| 3 | Plaza | `plaza` | ☰ | Social Square | **REAL** — `PlazaScreen` (new, renders feed from `/api/v1/plaza/feed`) |
| 4 | Harp | `harp` | ♫ | Create & Share | **FORETOLD** — `ForetoldDoorScreen` with pitch |
| 5 | Ivy | `ivy` | ▶ | Clips & Culture | **FORETOLD** — `ForetoldDoorScreen` with pitch |
| 6 | Kingdom | `kingdom` | ♞ | The Living World | **FORETOLD** — `ForetoldDoorScreen` with pitch |
| 7 | Kingdom Kart | `kingdom-kart` | ⚑ | The Racing Universe | **FORETOLD** — `ForetoldDoorScreen` with pitch |
| 8 | Treasury | `treasury` | ⚡ | Funds & Balance | **FORETOLD** — `ForetoldDoorScreen` with pitch |
| 9 | Chronicle | `chronicle` | ▤ | News & Ranking | **FORETOLD** — `ForetoldDoorScreen` with pitch |

### 4.2 DOOR_PITCHES (honest-state audit surface)

A new `DOOR_PITCHES: Map<String, DoorPitch>` constant in `KinModels.kt`, mirroring `app.js`:

```kotlin
data class DoorPitch(val pitch: String, val visionDoc: String)

val DOOR_PITCHES: Map<String, DoorPitch> = mapOf(
    "harp"          to DoorPitch("Music belongs to musicians. No publishing empire required.", "docs/MACKSIE_CANONICAL_VISION.md"),
    "ivy"           to DoorPitch("Video on the viewer's time. Short, medium, long, or an evening.", "docs/MACKSIE_CANONICAL_VISION.md"),
    "kingdom"       to DoorPitch("A living medieval-fantasy world built from Veloren, connected through Macksie.", "docs/MACKSIE_CANONICAL_VISION.md"),
    "kingdom-kart"  to DoorPitch("An open-world social racing universe where your identity, your vehicle, and your creations travel with you.", "kingdom-kart/docs/PRIOR_VISION_SUPERTUXKART.md"),
    "treasury"      to DoorPitch("Your money, your keys. Lightning-native, no fake currency, no pay-to-win.", "docs/MACKSIE_CANONICAL_VISION.md"),
    "chronicle"     to DoorPitch("The memory of every room. Signed history that cannot be unilaterally erased.", "docs/MACKSIE_CANONICAL_VISION.md"),
)
```

**Rule:** A slug appears in `DOOR_PITCHES` if and only if it has no backend. When a Ward gets a real implementation, its entry is deleted from this map. The `ForetoldDoorScreen` renders only for slugs present in `DOOR_PITCHES`.

### 4.3 Navigation model

The existing five-destination `MacksieNavigationBar` is preserved. The nine doors are reachable from the **Modules** destination (the `ModulesScreen` 3×6 grid). Tapping a door slug routes to:

- If the slug is in `DOOR_PITCHES` → `ForetoldDoorScreen(ward, pitch)` (new composable).
- If the slug has a real screen (`manor`, `portrait`, `plaza`) → the existing screen composable.
- Otherwise → `WardDetailScreen(ward)` (existing honest placeholder).

A new `NineDoorRail` composable provides a horizontal scrollable rail at the top of the Modules screen, mirroring the Linux desktop's side rail. Each door is a card with the sigil, name, and a subtle status indicator (gold dot for real, muted dot for foretold).

### 4.4 ForetoldDoorScreen

A new composable, `ForetoldDoorScreen`, renders:

1. The sigil (large, gold, with a soft `MGoldDim` drop-shadow).
2. The Ward name in `MFontSerif` (Cormorant-equivalent; Android uses the system serif stack).
3. The one-sentence pitch from `DOOR_PITCHES`.
4. A plain-text line: "This room is foretold. The backend is not yet built."
5. A "Read the vision" button that opens the vision document in a WebView (or copies the path to clipboard if the doc is not bundled).

No fake data. No mock feeds. No placeholder balances. This is the honest-state discipline.

### 4.5 Door-status table

| Door | Has Compose screen | Has Core backend | In `DOOR_PITCHES` | Ship status |
|------|--------------------|--------------------|--------------------|-------------|
| Manor | ✅ `ManorScreen` | ✅ identity, relationships, devices, wards | ❌ | Real |
| Portrait | ✅ `PortraitScreen` | ✅ albums, Vault, Kin-gated interop | ❌ | Real |
| Plaza | 🔨 `PlazaScreen` (new) | ✅ `/api/v1/plaza/feed` | ❌ | Real (new) |
| Harp | ✅ `ForetoldDoorScreen` | ❌ | ✅ | Foretold |
| Ivy | ✅ `ForetoldDoorScreen` | ❌ | ✅ | Foretold |
| Kingdom | ✅ `ForetoldDoorScreen` | ❌ | ✅ | Foretold |
| Kingdom Kart | ✅ `ForetoldDoorScreen` | ❌ | ✅ | Foretold |
| Treasury | ✅ `ForetoldDoorScreen` | ❌ | ✅ | Foretold |
| Chronicle | ✅ `ForetoldDoorScreen` | ❌ | ✅ | Foretold |

---

## 5 · The Killer Demo on Android

### 5.1 The fifteen beats, adapted

The killer demo is a **desktop-first experience** (walking through a 3D world). On Android, the demo is adapted as a **guided tour through the app's nine doors**, with the same emotional arc: "this is my entire digital life, and it feels like one place."

| Beat | Desktop (Kingdom walk) | Android (app tour) | Feasible? |
|------|------------------------|--------------------|-----------| 
| 1 | Open Macksie | Launch the app; see the Manor dashboard | ✅ |
| 2 | Click Kingdom | Tap Kingdom in the nine-door rail; see the foretold door with the pitch and the sigil | ✅ |
| 3 | Spawn in Plaza | Tap Plaza; the `PlazaScreen` renders the public forum feed (signed posts, no algorithm) | ✅ |
| 4 | Walk to your Manor | Tap Manor; the dashboard shows identity, relationships, devices | ✅ |
| 5 | Photos on the walls | Tap Portrait; the screen shows private albums pulled from the user's Vault | ✅ |
| 6 | Walk upstairs | Tap Modules; the full 18-Ward grid appears | ✅ |
| 7 | Open a chest — it's your Vault | Tap Vault in the grid; `WardDetailScreen` shows the honest "in development" boundary | ✅ (foretold) |
| 8 | Open a book — it's Chronicle | Tap Chronicle; `ForetoldDoorScreen` shows the pitch | ✅ |
| 9 | Walk to a music room — it's Harp | Tap Harp; `ForetoldDoorScreen` shows the pitch | ✅ |
| 10 | Walk outside | Return to the Modules grid (the "outside") | ✅ |
| 11 | Meet another player | Beacon discovers another Macksie node on the same LAN via mDNS (`NearbyDiscovery`); shows the peer's identity | ✅ |
| 12 | Add a Macksie friend | Kin screen proposes a relationship with the discovered peer; QR pairing flow | ✅ |
| 13 | Walk to a bulletin board — Herald | Tap Herald; routes to the Messages/Com screen (Herald is the messaging Ward) | ✅ |
| 14 | Walk into a marketplace — Faire | Tap Faire; `ForetoldDoorScreen` shows the pitch | ✅ |
| 15 | Drive away in Kingdom Kart | Tap Kingdom Kart; `ForetoldDoorScreen` shows the pitch; **or**, if Kingdom Kart APK is installed, deep-link to it | ⚠️ See §5.2 |

### 5.2 Beat 15 feasibility analysis

**Kingdom Kart on Android** is the one beat that requires external software. The Android app does not embed a game engine. Two paths:

1. **Foretold door (ship path):** The Kingdom Kart door renders the foretold screen with the pitch. This is honest — the game is not built yet. The demo ends with the user seeing the vision, not playing the game. This is acceptable for the current milestone.

2. **Deep-link to Kingdom Kart APK (future path):** When the Kingdom Kart Android app ships, the Macksie app detects it via `PackageManager.getPackageInfo("com.macksie.kingdomkart", 0)` and replaces the foretold door with a "Launch Kingdom Kart" button that fires an `Intent`. The Kart app reads the user's Macksie identity from the embedded Core's loopback API (same bearer token), so the identity carries over without a separate login.

**Verdict:** Beat 15 is **feasible as a foretold door** at ship. The full "drive away" experience requires the Kingdom Kart APK, which is a separate project.

### 5.3 Beats 3, 5, 11 — detailed specifications

**Beat 3 (Plaza):** `PlazaScreen` (new composable) calls `GET /api/v1/plaza/feed` and renders a list of signed posts. Each post shows the author's identity, the content, and a "verified" chip if the signature checks out. No algorithm, no ranking — chronological order, signed by the author.

**Beat 5 (Portrait / photos on the walls):** The existing `PortraitScreen` already shows private albums. For the demo, the screen pulls from the user's Vault via `GET /api/v1/files` and renders thumbnails. The "walls" metaphor is realized as a grid of album covers with the gold-on-black palette.

**Beat 11 (meet another player via Beacon):** The existing `NearbyDiscovery` class (mDNS/DNS-SD) is wired into a new `BeaconDiscoveryCard` composable. When the user taps "Discover nearby," the app calls `NearbyDiscovery.startDiscovery()` and renders a list of `NearbyPeer` results. Tapping a peer opens the Kin pairing flow (QR code exchange).

### 5.4 Demo mode

A `DemoTour` composable wraps the nine-door navigation with a guided overlay:

- A gold-bordered card at the bottom of the screen shows the current beat number, the beat description, and a "Next" button.
- The "Next" button navigates to the correct door and advances the beat counter.
- Beat 15 ends with a full-screen card: "You just walked through your entire digital life. No menus. No app switching. No separate logins."
- The tour can be started from the Manor screen via a "Take the tour" button.

---

## 6 · Background / Foreground

### 6.1 Lifecycle states

```mermaid
stateDiagram-v2
    [*] --> Foreground: App launched
    Foreground --> Background: User backgrounds app
    Background --> Foreground: User returns
    Background --> ProcessKilled: OS reclaims memory
    ProcessKilled --> Foreground: User relaunches
    Foreground --> ProcessKilled: OS kills (extreme pressure)

    state Foreground {
        [*] --> CoreRunning
        CoreRunning: Embedded Core active
        CoreRunning: HTTP server on :7331
        CoreRunning: LAN router on :7332
        CoreRunning: Mesh listener active
    }

    state Background {
        [*] --> CoreForeground
        CoreForeground: Foreground service alive
        CoreForeground: Core still running
        CoreForeground: Notification visible
        CoreForeground: Outbox draining
    }

    state ProcessKilled {
        [*] --> CoreStopped
        CoreStopped: Continuity ledger persisted to disk
        CoreStopped: Outbox entries persisted
        CoreStopped: No in-memory state
    }
```

### 6.2 When backgrounded

The embedded Core **stays running** as long as the foreground service is alive. Android's foreground service exemption (declared with `foregroundServiceType="dataSync"`) keeps the process alive under normal memory pressure. The Core continues to:

- Advance the continuity ledger (checkpoint every 30 seconds, as configured).
- Drain the outbox (retry pending Kin events to peers).
- Listen on the LAN router (port 7332) for incoming events from peers.
- Participate in the mesh (Beacon announcements).

**Battery budget:** The foreground service's Core must not exceed a **2% battery drain per hour** when the app is backgrounded and idle. This is achieved by:

- No polling loops shorter than 30 seconds.
- Mesh announcements at 60-second intervals (configurable via `mesh_announce_port`).
- Outbox retries with exponential backoff (1 s, 2 s, 4 s, … capped at 300 s).
- The Tokio runtime uses a **single-threaded** scheduler when the app is backgrounded (detected via `ProcessLifecycleOwner`). This reduces CPU wake-ups.

### 6.3 When the OS kills the process

Android may kill the process under extreme memory pressure or when the user swipes the app from recents. In this case:

- **Continuity ledger:** Already persisted to disk (the ledger writes checkpoints to `filesDir/continuity/` on every checkpoint interval). On relaunch, the Core reads the latest checkpoint and resumes from there. No events are lost.
- **Outbox:** Entries are persisted to `filesDir/outbox/`. On relaunch, the Core re-queues any pending entries and resumes delivery.
- **In-memory state:** Lost. This is acceptable — all important state is on disk. The UI repopulates from the Core API on relaunch.
- **Mesh peer table:** Persisted to `filesDir/mesh_peers.json`. On relaunch, the Core reconnects to known peers.

**`START_STICKY`** is already set in `MacksieCoreForegroundService.onStartCommand()`, so the OS will attempt to restart the service after a kill. On restart, the Core reads all persisted state and resumes.

### 6.4 Doze mode and app standby

When the device enters Doze mode (screen off, stationary, unplugged), Android restricts network access and defers jobs. The Core's network activity is affected:

- **Loopback HTTP** is unaffected (Doze does not restrict loopback).
- **LAN traffic** (port 7332) is **restricted** during Doze maintenance windows. The Core's LAN router will not receive incoming connections outside maintenance windows.
- **Mitigation:** The app does **not** request `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS`. Instead, it accepts that LAN communication pauses during Doze. The continuity ledger still advances locally, and pending outbox entries are delivered during the next maintenance window or when the device wakes.

This is consistent with the Macksie doctrine: "The Keeper does not depend on the internet. As long as any two Macksie nodes can exchange signed events, the timeline continues." During Doze, the timeline pauses on this device but does not break.

---

## 7 · Permissions

### 7.1 Permissions table

| Permission string | Required? | Justification | Macksie functionality |
|-------------------|-----------|---------------|-----------------------|
| `android.permission.INTERNET` | **Yes** | The embedded Core binds a loopback HTTP server and a LAN router. Even loopback requires this permission on Android. | Core HTTP API, LAN peer communication, outbox delivery |
| `android.permission.ACCESS_NETWORK_STATE` | **Yes** | The Core checks network availability before attempting outbox delivery (avoids pointless retries when offline). | Honest sync state ("Waiting for network"), outbox scheduling |
| `android.permission.ACCESS_WIFI_STATE` | **Yes** | The Beacon/mesh subsystem reads the Wi-Fi SSID to scope mDNS announcements to the correct network segment. | LAN peer discovery, mesh participation |
| `android.permission.CHANGE_WIFI_MULTICAST_STATE` | **Yes** | mDNS requires multicast reception. Without this, `NsdManager` discovery silently fails on many devices. | `NearbyDiscovery` (Beat 11 of the killer demo) |
| `android.permission.FOREGROUND_SERVICE` | **Yes** | The embedded Core runs as a foreground service to survive background/foreground transitions. | Core lifecycle management |
| `android.permission.FOREGROUND_SERVICE_DATA_SYNC` | **Yes** | The foreground service type declaration (required on API 34+). | Core data synchronization |
| `android.permission.POST_NOTIFICATIONS` | **Yes** | Kin alerts (relationship proposals, grant revocations, message arrivals) are surfaced as system notifications. | `MacksieNotifications`, foreground service notification |
| `android.permission.READ_MEDIA_IMAGES` | **Yes** | The Portrait screen picks photos from the device gallery for Vault upload and album creation. | `PortraitScreen` photo picker, Beat 5 of the killer demo |

### 7.2 Permissions NOT requested (and why)

| Permission | Why not |
|------------|---------|
| `CAMERA` | Photo capture uses `ACTION_PICK_IMAGES` (system picker), which does not require the camera permission. If camera capture is added later, it will use the system camera intent (`ACTION_IMAGE_CAPTURE`), which also does not require the permission. |
| `BLUETOOTH` / `BLUETOOTH_ADMIN` | BLE mesh is a future consideration (P8). Not needed for the current LAN-only mesh. |
| `ACCESS_FINE_LOCATION` | Not needed. mDNS on Android does not require location permission (unlike Wi-Fi scanning). |
| `RECEIVE_BOOT_COMPLETED` | The Core does not auto-start on boot. The user launches the app explicitly. This may change if the "always-on node" vision matures, but it would require a separate design decision. |
| `READ_CONTACTS` | Macksie identity is cryptographic, not phone-number-based. Contacts are never imported. |
| `READ_PHONE_STATE` | No telephony integration. Macksie communication is IP-based. |
| `WRITE_EXTERNAL_STORAGE` | `minSdk 33` uses scoped storage. Vault files are stored in app-private storage (`filesDir/vault_files/`). Downloads to the shared gallery use `MediaStore` (no permission needed on API 33+). |
| `REQUEST_INSTALL_PACKAGES` | No in-app APK installation. |

### 7.3 Permission request flow

All permissions are requested at **first use**, not at app launch:

- `POST_NOTIFICATIONS` is requested in `MainActivity.onCreate()` (already implemented).
- `READ_MEDIA_IMAGES` is requested when the user taps "Upload photos" in `PortraitScreen`.
- The remaining permissions are normal-level and are auto-granted at install time.

---

## 8 · Test Suite

### 8.1 Test table

| # | Test name | Type | Description |
|---|-----------|------|-------------|
| 1 | `FreshInstallLaunchTest` | Instrumented | Installs the APK on a clean emulator (no prior state), launches `MainActivity`, and verifies the Manor screen renders with the "Starting this phone's own Macksie Core…" status message, followed by "Macksie is online" within 10 seconds. |
| 2 | `KinSessionGrantLoginTest` | Instrumented | Pre-populates a session grant in the Core's state directory, launches the app, and verifies the Manor screen shows the identity label and "paired" status from the grant. |
| 3 | `NineDoorsNavigationTest` | Instrumented | Opens the Modules screen, taps each of the nine doors in sequence, and verifies that real doors (Manor, Portrait, Plaza) render their live screens and foretold doors (Harp, Ivy, Kingdom, Kingdom Kart, Treasury, Chronicle) render `ForetoldDoorScreen` with the correct pitch text. |
| 4 | `KillerDemoBeat3_PlazaTest` | Instrumented | Navigates to the Plaza door and verifies that `PlazaScreen` renders at least one signed post from the Core's `/api/v1/plaza/feed` endpoint, with a visible "verified" chip. |
| 5 | `KillerDemoBeat5_PortraitTest` | Instrumented | Navigates to the Portrait door, uploads a test image via the Vault picker, and verifies the image appears as a thumbnail in the album grid. |
| 6 | `KillerDemoBeat11_BeaconTest` | Instrumented | Starts a second Macksie Core on the same emulator (different port), triggers `NearbyDiscovery.startDiscovery()`, and verifies that the `BeaconDiscoveryCard` renders the peer's identity. |
| 7 | `KillerDemoBeat15_KingdomKartTest` | Instrumented | Navigates to the Kingdom Kart door and verifies that `ForetoldDoorScreen` renders with the pitch "An open-world social racing universe…" and the "This room is foretold" disclaimer. |
| 8 | `BackgroundForegroundCycleTest` | Instrumented | Creates a Kin relationship, backgrounds the app (via `InstrumentationRegistry` lifecycle commands), waits 30 seconds, foregrounds the app, and verifies the relationship is still present and the continuity ledger checkpoint timestamp advanced. |
| 9 | `CoreHealthHonestStateTest` | Instrumented | Kills the embedded Core (via `stopCore()`), verifies the top bar shows "● OFFLINE" in red and the "CORE UNAVAILABLE" status strip appears, then restarts the Core and verifies recovery to "● ONLINE" in green. |
| 10 | `KeyStorageIntegrityTest` | Instrumented | Verifies that `keys.json` is v3 format with both platform and recovery slots, that the exchange key is present in both slots, and that the platform wrapping secret is stored in Android Keystore (not in SharedPreferences plaintext). |
| 11 | `GrantRevocationHonestyTest` | Instrumented | Issues a grant, revokes it, and verifies that the UI shows "REVOCATION WAITING FOR OFFLINE PEER" (amber) when the peer is unreachable and "REVOKED FOR FUTURE ACCESS" (red) after the revocation event is delivered. |
| 12 | `DemoTourCompletionTest` | Instrumented | Starts the guided demo tour from the Manor screen, walks through all 15 beats, and verifies the final card reads "You just walked through your entire digital life." |

### 8.2 Test infrastructure

- **Test runner:** `AndroidJUnitRunner` with the existing `androidx.test` dependencies.
- **Emulator:** API 34 (Android 14) x86_64 AVD, matching the `minSdk 33` floor.
- **Core state isolation:** Each test uses a unique `base_dir` under `InstrumentationRegistry.getInstrumentation().getTargetContext().getCacheDir()` to avoid cross-test contamination.
- **Network isolation:** Beat 11 (Beacon) uses two Core instances on different loopback ports (7331 and 7333) within the same emulator, connected via loopback.

### 8.3 CI integration (future)

When CI is added (`cargo test` + Android instrumented tests), the test suite runs on every push. The instrumented tests require an emulator, which is expensive in CI. A practical compromise:

- **Unit tests** (Core, FFI, client parsing) run on every push (fast).
- **Instrumented tests** run nightly or on release branches (slow, emulator required).

---

## 9 · Shared Palette Integration

The Android app already uses the canonical palette via `MacksieTokens.kt`. The token values are derived from `MACKSIE_SHARED_PALETTE.md`:

| CSS variable | Android token | Value |
|-------------|---------------|-------|
| `--macksie-bg` | `MBlack` | `#050606` (slightly cooler than the web's `#0b0d0e`) |
| `--macksie-surface` | `MPanel` | `#0B0D0D` |
| `--macksie-gold` | `MGold` | `#F5B916` (warmer than the web's `#d49a3c`) |
| `--macksie-gold-bright` | `MGoldBright` | `#FFD44A` |
| `--macksie-parchment` | `MParchment` | `#EEE4CA` |
| `--macksie-ink-dim` | `MMuted` | `#8D8674` |
| `--macksie-ok` | `MGreen` | `#68D477` |
| `--macksie-err` | `MRed` | `#B7594B` |

**Note:** The Android palette diverges slightly from the web palette (the gold is brighter, the background is darker). This is intentional — phone screens are viewed in varied lighting conditions and need higher contrast. The divergence is documented and intentional, not accidental drift.

When the shared palette is updated (via the concept-art watcher), the Android tokens should be updated to match, preserving the intentional offsets.

---

## 10 · Implementation Order

The implementation is broken into five commits, mirroring Claude's plan for the Linux desktop:

| Commit | Scope | Blocked on |
|--------|-------|-----------|
| 1 | Exchange-key fix in `core/src/crypto.rs` + `AndroidKeySecretStore` migration path | Nothing — can start immediately |
| 2 | `PlazaScreen` composable + wire `NearbyDiscovery` into Beacon card | Commit 1 (Core must start) |
| 3 | Nine-door rail (`NineDoorRail` composable) + `ForetoldDoorScreen` + `DOOR_PITCHES` | Commit 1 |
| 4 | `DemoTour` guided walkthrough composable | Commits 2, 3 |
| 5 | Instrumented test suite (12 tests from §8) | Commits 1–4 |

Each commit is independently verifiable. Commit 1 unblocks everything else. Commits 2 and 3 are independent of each other. Commit 4 depends on both. Commit 5 verifies the whole stack.

---

## 11 · Open Questions

1. **PlazaScreen backend:** Does the Core's `/api/v1/plaza/feed` endpoint exist and return signed posts? If not, Plaza is foretold until it does. The honest-state rule requires checking before claiming it is real.

2. **Kingdom Kart deep-link contract:** When the Kingdom Kart APK ships, what is the exact `Intent` action and extras contract? This should be defined in a separate Kingdom Kart design doc.

3. **Foreground service battery impact:** The 2%/hour budget is an estimate. Real-world measurement on a physical device is needed before ship. If the budget is exceeded, the Core's mesh participation interval should be increased (fewer announcements).

4. **Multi-account:** The current design assumes one identity per device. The Android app's `DeviceIdentity` class generates a single Ed25519 keypair. Supporting multiple identities on one phone (e.g., Maxwell + Scarlett sharing a tablet) requires a separate design.

5. **Home app mode:** The manifest already declares `CATEGORY_HOME`, making Macksie selectable as the Android Home app. The Manor screen does not yet implement app-drawer or widget-hosting behavior. This is a future enhancement, not in M-09 scope.

---

## Appendix A · FFI function signatures (reference)

These are the existing UniFFI exports from `core-ffi/src/lib.rs`, unchanged by this design:

```rust
#[uniffi::export]
fn start_core(base_dir: String, device_type: String) -> Result<(), CoreFfiError>;

#[uniffi::export]
fn start_core_with_key_secret(
    base_dir: String, device_type: String, key_secret: String,
) -> Result<(), CoreFfiError>;

#[uniffi::export]
fn stop_core() -> Result<(), CoreFfiError>;

#[uniffi::export]
fn is_core_running() -> bool;

#[uniffi::export]
fn local_auth_token() -> Result<String, CoreFfiError>;

#[uniffi::export]
fn enable_key_recovery(key_secret: String, recovery_secret: String) -> Result<(), CoreFfiError>;

#[uniffi::export]
fn recover_keys(
    base_dir: String, key_secret: String, recovery_secret: String,
) -> Result<(), CoreFfiError>;
```

## Appendix B · New Kotlin classes (reference)

| Class | File | Purpose |
|-------|------|---------|
| `PlazaScreen` | `PlazaScreen.kt` | Renders the Plaza feed from `/api/v1/plaza/feed` |
| `ForetoldDoorScreen` | `ForetoldDoorScreen.kt` | Renders a foretold door with sigil, pitch, and disclaimer |
| `NineDoorRail` | `NineDoorRail.kt` | Horizontal scrollable rail of nine doors on the Modules screen |
| `BeaconDiscoveryCard` | `BeaconDiscoveryCard.kt` | Wires `NearbyDiscovery` into the UI for Beat 11 |
| `DemoTour` | `DemoTour.kt` | Guided 15-beat walkthrough overlay |
| `DoorPitch` | `KinModels.kt` | Data class for foretold door pitch + vision doc path |
| `MacksieClient.validateApiPath()` | `MacksieClient.kt` | Path validation mirroring the desktop's allowlist |

## Appendix C · Architecture decision records

### ADR-1: TCP loopback over Unix domain sockets

**Context:** The Linux desktop app uses Unix domain sockets with a four-check validation ceremony (exists, is-socket, 0600, uid-matched). Android's Bionic libc does not support `SO_PEERCRED`.

**Decision:** Use TCP loopback (`127.0.0.1:7331`) on Android.

**Rationale:** Android's per-UID sandbox prevents other apps from binding to the Macksie app's loopback port. The port-binding attack that motivated Unix sockets on Linux does not apply.

**Consequence:** Simpler transport code, no socket validation ceremony, same bearer-token auth.

### ADR-2: No TLS on loopback

**Context:** The Linux desktop app considered and rejected TLS on loopback.

**Decision:** No TLS on Android loopback.

**Rationale:** Loopback traffic never leaves the device. The Android sandbox isolates per-UID. TLS adds latency and complexity with no security benefit.

**Consequence:** Bearer token is the sole authentication mechanism. TLS is reserved for the LAN router (port 7332).

### ADR-3: Foreground service over WorkManager

**Context:** Android offers `WorkManager` for deferred background work. The Core needs to run continuously, not in discrete work units.

**Decision:** Use a foreground service (`dataSync` type) for the Core lifecycle.

**Rationale:** The Core is a long-running process (HTTP server, LAN router, mesh listener). `WorkManager` is designed for deferrable, guaranteed-execution tasks, not persistent daemons. A foreground service with a visible notification is the correct Android primitive.

**Consequence:** The user sees a persistent notification ("Macksie is online"). This is acceptable — it honestly communicates that the phone is running a node.
