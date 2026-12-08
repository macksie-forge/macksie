# 25 · Beacon

## 1. What it is
Macksie's private network between your own devices, so they can reach each other wherever they are.

## 2. How it works
- Core: `core/src/beacon.rs`, `core/src/mesh.rs`, `routes/mesh.rs` (`/api/v1/mesh/peers`), `core/src/protocol.rs` and `routes/protocol.rs` (`/protocol/discover|announce|reconcile|relay|info`), types in `macksie-node-api`; bridge route `/api/v1/bridge/beacon/list`.
- Design: WireGuard is the encrypted data plane; Macksie owns the control plane (authorization, enrolment, address assignment, peer discovery, route policy, revocation). Components: `BeaconAgent` (per device), `BeaconDirectory`, `BeaconAddressAssigner`. WireGuard keys are separate from Kin identity keys; a device authorization binds the two. The header says it replaces Tailscale.
- Known gap in code: `relayed_links` is hardcoded to 0 (`beacon.rs:447`, "TODO: track relay connections"); the status doc says so too.
- The plan doc puts Beacon on **implementation hold** ("Maxwell's long-term dream app"); no radio/mesh/privacy claims in copy meanwhile.

## 3. How it looks
- Desktop: no own face. The clone says its announcing stands in the Core's evidence on the home page, and pairing/trust sit under Kin at the Centre. Porch: tile says it lives in the app; the Manor has a "Beacon" section (`realm.html`).
- **Wording clash:** the tile describes it as "the mesh's voice: this device announcing itself", while `beacon.rs` describes a WireGuard private network. They are not the same idea.

## 4. How it connects
- Centre (Kin/devices), Files sync (mesh peers listed on the Sync face), Wake (reaching sleeping devices), vision brief house-wide sync.

## 5. Honest state
Built partial / prototype. Types and directory logic exist; relayed links untracked; on hold by the founder.

## 6. Gaps + smallest next step
- Gap: one agreed plain sentence; relay tracking; real two-device proof.
- Smallest step: pick the plain sentence, then show 'connected devices: N' on the Centre from `mesh/peers`.

## Law check
No tracking known. Do not claim anonymity or Tor-like privacy (plan doc).
