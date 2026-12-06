# Doctrine 6 — Tracks are portable Macksie content packages

A track is not a server feature. It is a signed, self-contained
package that any server can download, verify, and host.

## Track package layout

```
crimson-canyon-circuit/
├── track.json              ← metadata, rules, spawn points
├── geometry/
│   ├── terrain.mesh
│   ├── barriers.mesh
│   └── checkpoints.mesh
├── textures/
│   ├── ground.png
│   ├── rock.png
│   └── sky.png
├── collision/
│   └── collision.bvh
├── audio/
│   ├── ambient.ogg
│   └── checkpoints.ogg
├── preview/
│   ├── thumbnail.png
│   ├── flythrough.mp4
│   └── map.png
├── physics.json            ← surface friction, gravity, drag
├── spawn.json              ← start positions, respawn points
├── manifest.json           ← hash tree of all files
└── creator.sig             ← Ed25519 over manifest.json hash
```

## `track.json` schema

```json
{
  "v": 1,
  "track_id": "track-crimson-canyon-v1.4",
  "name": "Crimson Canyon Circuit",
  "creator": "forge-builder@macksie.com",
  "version": "1.4",
  "license": "CC-BY-SA-4.0",
  "tags": ["offroad", "medium", "desert", "3-laps"],
  "rules": {
    "laps": 3,
    "max_players": 12,
    "vehicle_classes": ["kart", "car"],
    "items_enabled": true,
    "collision_enabled": true,
    "time_limit_seconds": 300
  },
  "spawn": {
    "grid_positions": 12,
    "respawn_delay_ms": 2000,
    "respawn_mode": "last-checkpoint"
  },
  "environment": {
    "time_of_day": "sunset",
    "weather": "clear",
    "gravity": 9.81
  },
  "manifest_hash": "sha256:b4c5d6...",
  "created_at": 1753900000,
  "updated_at": 1754093000,
  "sig": "base64-ed25519-by-creator"
}
```

### Field rules

- `track_id` is a human-readable string including the version. It
  is not the content hash; it is the creator's chosen identifier.
- `license` determines redistribution terms. A server hosting a
  CC-BY-SA track must comply with share-alike. A server hosting a
  proprietary-licensed track must have a valid license grant.
- `rules` are advisory to the client but authoritative on the
  server. The server enforces lap count, player limits, and item
  rules. A client that disagrees does not get to override.
- `manifest_hash` covers every file in the package.

## Creator signature and license

The creator signs `manifest.json` with their Kin identity key. The
signature covers the hash of every file in the package. This
establishes:

- **Authorship.** The creator is who they claim to be (verifiable
  through Kin).
- **Integrity.** The package has not been modified since signing.
- **License.** The creator chose this license, and it is binding on
  anyone who downloads the package.

A server that modifies the track (e.g., adjusts barriers for its
physics engine) must re-sign with its own key and note the
modification. The original creator's signature remains on the
original package.

## Server verification and hosting

When a server decides to host a track:

1. **Fetch.** The server downloads the package from the creator's
   Forge, a mirror, or a CDN URL provided in the track record.
2. **Hash.** The server hashes every file and compares against
   `manifest.json`.
3. **Verify.** The server verifies the creator's Ed25519 signature
   on the manifest hash.
4. **License check.** The server confirms the license is compatible
   with its content policy. A server that disables custom tracks
   rejects the package at this step.
5. **Store.** The server stores the verified package locally. It
   does not stream from the creator's Forge at runtime.
6. **Register.** The server adds the track to its available tracks
   list, noting the `track_id`, version, and source.

## Versioning

The creator publishes new versions at will:

- `Crimson Canyon Circuit v1.4` → `Crimson Canyon Circuit v1.5`
- Each version is a new package with a new `manifest_hash`.
- The `track_id` changes to reflect the version.
- The creator may publish a changelog alongside the package.

Servers choose whether to accept updates:

- **Auto-update.** The server subscribes to the creator's Forge and
  pulls new versions automatically.
- **Manual.** The server operator reviews each version before
  accepting it.
- **Pinned.** The server locks to a specific version and ignores
  updates.
- **Deprecated.** The server removes the track entirely.

A race in progress uses the version that was loaded when the race
started. Mid-race version switches do not happen.

## Track discovery

Tracks are discoverable through:

- **Herald.** The creator publishes an announcement.
- **Faire.** The track is listed in the marketplace (free or paid).
- **Beacon.** Servers advertise their hosted tracks in discovery
  records.
- **Forge.** Browsing the creator's repository directly.

## Open questions

- Whether the track package format should support incremental
  updates (delta patches) or always require full-package downloads.
- Whether a track's license can be changed after publication, or
  whether the original license is permanent for that version.
