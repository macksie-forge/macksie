# 28 · Road

## 1. What it is
Free maps and navigation that work with no signal, built from regional map packs you keep on your phone.

## 2. How it works
- Core: `core/src/nav.rs`, `routes/nav.rs` (`/api/v1/nav/packs`, `/packs/{id}`, `/traffic`, `/probes`).
- A region pack is built on the node from an OpenStreetMap extract: vector tiles, an offline routing graph the phone drives itself, and a search index of named places and roads. Pack on disk = `<id>.zip` plus `<id>.json` manifest; sizes are measured from the zip, never trusted.
- Routing and search run **on the phone, offline**. The node holds and serves packs. No Google, no cloud.
- Navigating is **not** sharing: the module never touches the location store.
- **Live traffic** (`routes/nav.rs`): `POST /api/v1/nav/probes` takes anonymous movement probes (a segment, a speed, a time bucket, a per-trip salt hash) with **no credential on purpose**, so the key cannot name the driver; it neither asks nor logs who knocked. Bounds: the pack must be on the shelf, batches are size-capped and validated, intake is globally rate-limited, raw probes live in memory only for a 15-minute window, and a segment publishes through `GET /nav/traffic` only when at least three distinct trips spoke. There is also a `/api/v1/nav/requests` route I did not read.

## 3. How it looks
- Desktop: no face ("lives in the phone app, where the road is"). Porch: tile says the same; not a door. Android: status doc says it ships; unverified here.

## 4. How it connects
- Sentry/location (deliberately separate), Field (uses the outdoors), Beacon (device reach), Commons (places tree is separate GeoNames data).

## 5. Honest state
Built (Core pack server); phone face unverified. Which regions have been built was not checked.

## 6. Gaps + smallest next step
- Gap: the probes door is unauthenticated, so abuse protection rests on the rate limit alone; and a member must be told probes are sent (I did not find where the phone asks).
- Smallest step: put one plain sentence about anonymous traffic probes, and an off switch, on the Road's settings, then read `/nav/requests`.

## Law check
Fits no-tracking by design (anonymous, in-memory, 3-trip minimum). Watch: it must be opt-out-able and explained, since "no tracking" is a promise members will hold us to.
