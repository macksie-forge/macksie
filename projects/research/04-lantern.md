# 04 · Lantern

## 1. What it is
Macksie's built-in way to open links and search: it opens a page in the safest way available and searches Macksie itself.

## 2. How it works
- Core: `core/src/lantern.rs`, `core/src/routes/lantern.rs` (`/api/v1/lantern/proxy`). Desktop logic: `linux-app/dist/lantern.js` (face at `#/lantern`, tests in `tests/lantern.test.js`).
- **Opening order** (founder canon, `lantern.js` header): 1) native app window, 2) opt-in remote-browser stream, 3) allowed iframe, 4) the public-pages proxy, only for public logged-out pages.
- **Proxy rules, enforced again server-side:** http/https only; no sign-in-looking addresses; no Macksie addresses; no localhost, `.local` or private/loopback/link-local/reserved IPs (IPv4 and IPv6, including IPv4-in-IPv6); a public name that resolves to any private address is refused whole; DNS-rebinding closed by pinning the resolved addresses; each redirect re-checked; `.onion` refused; nothing of the member's is forwarded.
- **Search:** Macksie's own search only (desktop unified search plus the Commons directory index at `/api/v1/directory/search`). No web crawler exists.
- **Tor:** opt-in per window, separate and signed-out. **There is no Tor transport**; the face says so in `TOR_HONESTY` and never falls back to a direct connection.

## 3. How it looks
- Desktop: `#/lantern`. Not a numbered tile in the clone: the clone's space 4 is "Know" (boards), so Lantern has no hexagon there. Porch: nothing named Lantern (the porch's tile 4 is "Know" with `boards.html`).
- Tokens: shared palette. I did not open the Lantern screen's CSS.

## 4. How it connects
- Fed by: Commons directory (14) for search. Feeds: nothing back.
- Related: IPTV/Ivy channels open through the same ranking idea.

## 5. Honest state
Built partial. The proxy road and plan code are real and tested. Tor transport is a named gap. **Stale-name flag / canon conflict:** canonical #4 is Lantern, but both clones still carry #4 as "Know" (discussion boards, `routes/boards.rs`). The brief calls for Lantern at #4, so either the boards moved elsewhere or the clone is stale. I could not tell which from this tree.

## 6. Gaps + smallest next step
- Gap: where the boards ("Know") live under the canonical set is unresolved.
- Gap: no Tor transport.
- Smallest step: ask the founder where Know's boards go, then hang Lantern on #4 through the arrangement table.

## Law check
No tracking: the proxy forwards nothing of the member's. Search is not ranked by engagement.
