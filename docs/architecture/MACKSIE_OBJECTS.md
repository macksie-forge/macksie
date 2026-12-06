# Macksie Object Manifest

> A signed, versioned manifest that every Ward object may carry — declaring
> creator identity, content protection, value mode, and buyer rights.

**Status: DESIGN ONLY** — no `MacksieObject` type exists in code yet. The
closest implemented primitive is `ValueBlock` in `core/src/value.rs`.

---

## 1. Relationship to Existing Types

Macksie already has several signed content types:

| Type | File | What it signs |
|------|------|---------------|
| `ValueBlock` | `core/src/value.rs` | Payment split manifest (creator, collaborators, amounts) |
| `SignedTrack` | `core/src/harp.rs` | A music track (title, audio ref, duration, creator) |
| `SignedPortrait` | `core/src/portrait.rs` | A photograph (title, image ref, creator) |
| Kin events | `core/src/kin.rs` | Relationships, grants, revocations |

The Macksie Object is **not a replacement** for these types. It is a
**complementary layer** that any Ward object can reference to declare its
value and access properties. A `SignedTrack` already references a
`ValueBlock` by ID — the Macksie Object extends this pattern to every Ward.

```
Ward Object (e.g. SignedTrack)
    └── references → ValueBlock (payment splits)
    └── references → Macksie Object manifest (value mode, preview, entitlement)
```

The key insight: **Ward-specific types describe the content; the Macksie
Object describes how that content participates in the value layer.**

---

## 2. Design Principles

1. **Small core, optional extensions.** The core manifest is small enough
   to serialize canonically and sign. Extensions add Ward-specific or
   value-mode-specific fields without bloating the base type.

2. **No duplicate object models.** A Macksie Object does not re-declare
   fields that already exist on the Ward object (title, duration, audio ref).
   It references the Ward object and adds value-layer metadata.

3. **Creator signature covers canonical manifest.** The Ed25519 signature
   is computed over a deterministic JSON serialization of the core plus
   whichever extensions are present. Any tampering invalidates the signature.

4. **Content hash identifies exact protected bytes.** The `content_hash`
   field binds the manifest to a specific version of the protected content.
   If the content changes, a new manifest is required.

---

## 3. Conceptual Fields

### Core (always present)

| Field | Type | Purpose |
|-------|------|---------|
| `object_id` | UUID | Unique identifier for this manifest |
| `protocol_version` | u8 | Manifest format version (starts at 1) |
| `creator_identity` | String | Kin identity (e.g. `maxwell.macksie.com`) |
| `creator_signature` | String | Ed25519 signature over canonical manifest |
| `content_hash` | String | SHA-256 of the protected content bytes |
| `media_type` | String | MIME type of the protected content |
| `ward` | String | Which Ward owns this object (`harp`, `portrait`, etc.) |
| `ward_object_id` | String | Reference to the Ward-specific signed object |
| `created_at_unix` | u64 | Creation timestamp |
| `published_at_unix` | Option<u64> | Publication timestamp (None = draft) |

### Value Extension (when `value_mode` is not FREE or absent)

| Field | Type | Purpose |
|-------|------|---------|
| `value_mode` | enum | FREE, FREE_WITH_SUPPORT, PAY_WHAT_YOU_VALUE, FIXED_PRICE, MEMBERSHIP, LICENSE, COLLECT |
| `suggested_amount_sats` | Option<u64> | Suggested payment (for support/pay-what-you-value) |
| `fixed_price_sats` | Option<u64> | Required payment (for fixed-price unlock) |
| `minimum_amount_sats` | Option<u64> | Floor for pay-what-you-value |
| `value_block_id` | Option<String> | Reference to `ValueBlock` for split routing |
| `payment_provider` | Option<String> | Treasury adapter identifier |

### Preview Extension (when protected content has a public preview)

| Field | Type | Purpose |
|-------|------|---------|
| `public_preview_reference` | String | Opaque reference to preview content (Vault ID, URL) |
| `preview_media_type` | String | MIME type of the preview |
| `preview_description` | Option<String> | Human-readable preview description |

### Entitlement Extension (what the buyer receives)

| Field | Type | Purpose |
|-------|------|---------|
| `entitlement_policy` | enum | OWN_COPY, TIME_LIMITED, MEMBERSHIP, LICENSE |
| `license_id` | Option<String> | Specific license identifier (e.g. `CC-BY-4.0`) |
| `transferable` | bool | Whether the entitlement may be transferred |
| `expiration_unix` | Option<u64> | Entitlement expiration (None = perpetual) |

### Edition Extension (for Relics / collectibles)

| Field | Type | Purpose |
|-------|------|---------|
| `edition_size` | Option<u64> | Total number in the edition |
| `edition_number` | Option<u64> | This object's number within the edition |
| `resale_policy` | Option<enum> | ALLOWED, CREATOR_APPROVAL, PROHIBITED |
| `creator_royalty_policy` | Option<struct> | Royalty percentage on resale |

---

## 4. Canonical Serialization

The signature must be deterministic. Approach:

1. Serialize the core fields as JSON with **sorted keys** and **no whitespace**.
2. Serialize each present extension as JSON with sorted keys.
3. Concatenate: `core_json + "|" + ext1_name + ":" + ext1_json + "|" + ...`
4. Sign the resulting bytes with Ed25519.

This ensures that two implementations produce the same canonical form
regardless of field ordering in their native serialization.

Extension names are sorted alphabetically in the concatenation, so the
signature is stable even if extensions are added in different orders.

---

## 5. Reconciliation with Existing Types

### ValueBlock

`ValueBlock` remains the **payment-split primitive**. The Macksie Object
references it by `value_block_id` rather than embedding it. This preserves
the existing `ValueBlock` contract and allows one split manifest to be
shared across multiple objects (e.g. an album with one split for all tracks).

### Kin Events

Kin events record relationships, grants, and revocations. When a buyer
receives an entitlement, a Kin event is created that references the Macksie
Object by `object_id`. Kin does not need to understand the object's value
mode — it only records that an entitlement was issued.

### Vault

Vault stores the protected content referenced by `content_hash`. The
`protected_content_reference` in the Macksie Object is an opaque Vault file
ID. Vault does not need to understand value modes — it enforces access
through its existing permission model (storage authority ≠ content authority).

### Chronicle

Chronicle records the lifecycle events of a Macksie Object:
- Creation (manifest signed)
- Publication (published_at set)
- Payment received (ValueEvent reference)
- Entitlement issued (Kin event reference)
- Revocation (if applicable)

Chronicle does not store the manifest itself — it records event references.

---

## 6. What This Avoids

- **No monolithic super-type.** Each Ward keeps its own signed content type.
- **No duplicate signatures.** The Ward object and Macksie Object are signed
  independently — changing value terms does not require re-signing the content.
- **No protocol lock-in.** A Ward that doesn't need value features (Plaza
  messages, Beacon announcements) simply omits the Macksie Object reference.
- **No backward compatibility break.** Existing types continue to work. The
  Macksie Object is additive.

---

## 7. Implementation Path

1. Define `MacksieObject` as a Rust struct with the core fields
2. Implement canonical serialization and Ed25519 signing
3. Add `macksie_object_id: Option<String>` to `SignedTrack` (Harp) as pilot
4. Extend to `SignedPortrait` (Portrait) for the first reference transaction
5. Add `MacksieObject` CRUD routes to the server
6. Wire into Chronicle for lifecycle recording

Each step is independently testable. No step breaks existing functionality.

---

*See also: [`UNIVERSAL_VALUE_LAYER.md`](../product/UNIVERSAL_VALUE_LAYER.md),
[`PAYMENT_AND_ENTITLEMENT_BOUNDARY.md`](PAYMENT_AND_ENTITLEMENT_BOUNDARY.md)*
