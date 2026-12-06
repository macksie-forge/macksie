# Macksie — Android app

The phone face of Macksie. Native Kotlin, Jetpack Compose: the
phone was picked for calls, not for UI — Telecom ringing,
foreground-service types, and WebRTC are platform-API work, so
the app is native and the Rust Core stays the server.

The app is live, not a skeleton. It signs in with a single-use
activation code, then works against the member's own Core node
(their computers) and the public entrance (the porch). Everything
network-facing sits behind a repository interface, with fakes kept
for tests.

## What the app does today

- **The door and the butterfly**: activation (code → password →
  backup email), then the Via Lactea home — all 33 spaces, the
  centre included.
- **Talk**: messaging with the member's people, notifications for
  messages, replies, comments, likes, and friend requests.
- **Planner (My Lists)**: lists, calendar, and habits, synced
  between the member's own machines. Reminders are armed on the
  phone itself as exact alarms where the phone allows; from
  run #16 the planner asks for the notification permission at the
  moment a reminder is saved, says in plain words when
  notifications are off, and reads back any reminder that came
  due while they were off — a reminder never fails in silence.
- **Wake**: the reminder ear over the member's locked wake
  channel.
- **Files, pictures, music, films, books**: the member's shelves,
  plus the public rooms (Library, Plaza, Commons, Herald, Harp,
  Ivy) read through the entrance.
- **Forge**: Macksie's own git hosting — on this face, the public
  window: projects, branches, the history of changes, and files,
  read-only.
- **Game saves**: wired games (Mario Kart 8 first) keep progress
  the same on all the member's own machines; the newest progress
  wins, replaced progress is kept as a restorable backup, and the
  Pretendo road is explained in plain words.
- **Bank and phone**: the Bitcoin face (address, QR, tap-to-copy)
  wired to the one address value the founder sets; phone-number
  add/confirm/remove, honestly labelled not switched on until a
  sending provider is connected.
- **Meet**: the privacy ladder — blurred (server-side mosaic)
  until the message threshold, by construction.
- **Backups and contacts**: the member's backup standing, and
  their private contacts, synced only between their own machines.

## Layout

```
app/src/main/java/com/macksie/app/
  MacksieApp.kt            composition root (hand-rolled; no DI framework)
  MainActivity.kt          session ? butterfly : activation door
  ui/                      the faces: butterfly, planner, saves,
                           wake, openworld, iptv, theme, ...
  planner/                 planner models, wire, on-device alarms
  saves/                   game-save sync face models + words
  porch/                   the entrance (public porch) repository
  ...                      one package per room or road
```

## Build

Needs: a full JDK 17 (a JRE is not enough — AGP needs javac) and
an Android SDK with platform android-37.1 and build-tools 36+.
Gradle wrapper is pinned to 9.5.0 (AGP 9.3.3), Kotlin 2.4.21,
compileSdk 37.1 / targetSdk 36 / minSdk 26.

```
./gradlew :app:testDebugUnitTest   # the unit suite
./gradlew assembleDebug            # a build
```

On the build machine (minidesk) the environment stands in
`/mnt/sdb/build/env.sh` (JDK 17, SDK, and Gradle home under
`/mnt/sdb/build/`).
