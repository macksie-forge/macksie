# 15 · Shops

## 1. What it is
Every member's own shop, plus Pulse: announcements from shops you follow, newest first.

## 2. How it works
- Core: `core/src/shop.rs`, `routes/shops.rs` (`/api/v1/shops`, `/shops/order`, `/order/answer`, `/mine`, `/announce`, `/api/v1/pulse`). The shop itself (sign, door, listings) rests on the member's account record (`accounts.rs`, `/accounts/shop`, `/accounts/pulse-follows`). Orders and announcements rest in `shops.json` (0600).
- An order is **an ask, not a till**: buyer asks, seller answers (agreed / declined / in time done). Payment is between buyer and seller directly; the ledger never touches money and says so on its face. A print listing's private fulfilment note goes to the seller only; the buyer's view never carries it.
- Pulse is the follow list of shop announcements: newest first, "nothing boosted".
- The Ledger (`ledger.rs`, space 19 neighbour) shows a shop's orders beside invoices to the keeper.

## 3. How it looks
- Desktop: `#/shops` ("every open shop, and Pulse"). Porch: `public/` has a shops face (`test/shopsface.test.js`); the homepage says every member's shop and Pulse.

## 4. How it connects
- Fed by: accounts (shop record), Contacts. Feeds: Workbench Ledger (orders), Talk (not verified).
- Fair (21) is the storage/compute market; Shops is for goods and services.

## 5. Honest state
Built partial. Listings, orders, announcements exist. **No payment path** by design. Checkout with refunds and tax is explicitly out until a payee-direct processor is chosen (plan doc).

## 6. Gaps + smallest next step
- Gap: no way to pay inside Macksie; no refund/dispute flow beyond Talk.
- Smallest step: show the seller's own payment words (plain text they write) on the order the buyer sees after 'agreed'.

## Law check
Platform takes no cut and boosts nothing: consistent. Watch that sellers' fees never appear.
