# Doctrine 5 — Vehicles and property are signed Kin objects

Every in-game object — kart, car, shirt, house, trophy — is a
Kin-signed record. Ownership travels with the player, not the
server.

## Object record

```json
{
  "v": 1,
  "type": "kk/object",
  "object_id": "obj-7a3f91e2...",
  "object_type": "vehicle",
  "subtype": "kart",
  "name": "Crimson Drift",
  "creator": "forge-builder@macksie.com",
  "owner": "maxwell@macksie.com",
  "license": "CC-BY-4.0",
  "manifest_hash": "sha256:a1b2c3...",
  "created_at": 1753900000,
  "transferred_at": null,
  "key_epoch": 1,
  "sig": "base64-ed25519-by-creator",
  "ownership_sig": "base64-ed25519-by-owner"
}
```

### Field rules

- `object_id` is a content-addressed hash of the initial manifest.
  It never changes, even through transfers.
- `creator` signs the object into existence. The creator's signature
  covers `object_type`, `subtype`, `name`, `license`, and
  `manifest_hash`.
- `owner` signs to accept ownership. The ownership signature covers
  the full record including `owner`.
- `license` is a SPDX identifier or a custom Macksie license string.
  It determines where the object can be used (any server that
  recognizes the license).
- `manifest_hash` points to the content package (geometry, textures,
  scripts). The package is fetched separately and verified against
  this hash.

## Creator attribution and signed manifests

The creator publishes a manifest alongside the object:

```
manifest.json
├── geometry/
│   ├── chassis.mesh (format-specific)
│   └── wheels.mesh
├── textures/
│   ├── body.png
│   └── detail.png
├── physics.json
├── preview.png
├── manifest.json       ← content hash covers all files
└── creator.sig         ← Ed25519 over manifest.json hash
```

The manifest hash in the object record is the SHA-256 of
`manifest.json`, which itself contains hashes of every file in the
package. A server verifying the object:

1. Fetches the package (from the creator's Forge, a mirror, or a
   CDN).
2. Hashes each file and compares against `manifest.json`.
3. Hashes `manifest.json` and compares against the object record's
   `manifest_hash`.
4. Verifies the creator's signature on the manifest hash.
5. Verifies the owner's signature on the object record.

If any step fails, the object is rejected.

## Transfers

Ownership transfer is a two-signature event:

1. Current owner creates a transfer event:
   ```json
   {
     "type": "kk/transfer",
     "object_id": "obj-7a3f...",
     "from": "maxwell@macksie.com",
     "to": "scarlett@macksie.com",
     "at": 1754093200,
     "sig": "ed25519-by-from"
   }
   ```
2. Recipient signs to accept:
   ```json
   {
     "type": "kk/transfer-accept",
     "object_id": "obj-7a3f...",
     "new_owner": "scarlett@macksie.com",
     "at": 1754093210,
     "sig": "ed25519-by-to"
   }
   ```
3. Both signatures are recorded in Chronicle. The object's `owner`
   field is updated.

Transfers may be conditional on payment (Lightning invoice attached
and settled before the accept signature is valid). See doctrine 7.

## Lending

A temporary grant of use without transfer of ownership:

```json
{
  "type": "kk/lend",
  "object_id": "obj-7a3f...",
  "owner": "maxwell@macksie.com",
  "borrower": "scarlett@macksie.com",
  "expires_at": 1754180000,
  "restrictions": ["no-transfer", "no-modify"],
  "sig": "ed25519-by-owner"
}
```

The borrower can use the object until expiry or revocation. The
borrower cannot transfer, lend, or modify it. The owner revokes
with a signed revocation event that propagates through Kin.

## Revocation of fraudulent objects

If an object is found to contain stolen content or violate a
license:

1. The original creator (or a Court judgment) publishes a revocation
   event referencing the object ID.
2. Servers that receive the revocation stop simulating the object.
3. The object record is not deleted from Chronicle (the history
   remains for dispute resolution), but it is marked invalid.
4. The current owner is notified. If they acquired it in good faith,
   they may have a claim against the seller (through Court).

## Server-independent inventories

A player's inventory is the set of all object records where
`owner` equals their identity, as recorded in the Kin timeline.
This is not stored on any game server. Any server can reconstruct
the inventory by querying the player's Keep (or a trusted replica)
for objects of type `kk/object` owned by that identity.

When a player connects to a new server, the server fetches the
inventory and verifies each object. Objects that fail verification
(unknown creator, invalid license, revoked) are excluded from
simulation but remain in the player's inventory record.

## Complete object types

| Type | Subtypes | Notes |
|------|----------|-------|
| Vehicle | kart, car, truck, motorcycle, boat | Drivable. Physics defined in manifest. |
| Clothing | shirt, pants, shoes, helmet, suit, accessory | Worn by the player avatar. Cosmetic only. |
| House | manor, apartment, cabin, tower | Personal property in Manor. Not placeable in public districts. |
| Garage | standard, large, custom | Extends Manor garage capacity. |
| Trophy | race-win, championship, community, achievement | Display-only. Created by the server or Guild that awarded it. |
| Track piece | straight, curve, ramp, loop, obstacle, decoration | Used in Forge track editor. |
| Music | track, album, radio-show | Published through Harp. Carries value block. |
| District decoration | lamp, tree, fountain, sign, billboard, sculpture | Placed by district operators in public spaces. |
| Race ticket | entry, spectator, vip | Grants access to a specific race event. May carry a Lightning price. |

## Open questions

- Whether object versioning (creator publishes v2 of "Crimson
  Drift") creates a new `object_id` or updates the existing one.
  Leaning toward new ID; versions are separate objects.
- Whether district decorations should be signed by the operator
  (not the creator) since they are part of the server's world state.
