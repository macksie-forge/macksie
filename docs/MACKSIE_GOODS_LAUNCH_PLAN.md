# Macksie Goods Launch Plan

**State:** Concept shop and interest capture only. No items are in stock and no payments are accepted.

## Product direction

Macksie Goods is a small project shop, separate from **Faire**, the future peer-to-peer marketplace Ward. Goods should help a person start a more self-owned digital life, make it easier to share their public identity, or visibly support the project. They must not be required to run Macksie.

The first concept collection on `/store` is:

| Product | Who it is for | First version | Proposed order |
|---|---|---|---:|
| The Keep Kit | People who want a personal server without assembling a homelab | One supported low-power mini PC, pre-imaged with the Keep, a short setup guide, and a clear hardware spec | Later; only after install, update, backup, and support paths are reliable |
| Personal Internet Field Guide | Curious non-experts and people setting up a first domain or home node | A practical illustrated digital guide; print only after readers find it useful | Early; create the real guide before collecting payment |
| Hello, Internet profile card | Creators, makers, and event attendees | An NFC/QR card that opens a user-selected public page; no credentials, keys, or private data on the card | First physical pilot |
| Signal Pack | Early users and community supporters | Five durable project stickers, with final materials and artwork disclosed | First low-risk physical run |

Names, prices, and specifications on the concept page are not offers for sale. Confirm supplier quotes, landed cost, tax, postage, packaging, accessibility, and returns before publishing fixed prices. The current ranges are placeholders for user research, not cost-backed quotes.

## Store behavior today

`web/macksie-com/store/index.html` is a static storefront. Visitors can choose one item and submit an interest note through the existing first-party signup queue. The queue stores the source as `macksie.com/store:<product>` and forwards it to the project inbox. It does not create an order, reserve stock, charge money, or automatically send a marketing sequence. Keep that distinction visible in the interface.

## Launch sequence

1. Read the item-level interest counts from the project inbox. Do not infer demand from page views.
2. Pick one pilot product. Default: stickers for the quickest low-risk first run, then the profile card after confirming the card opens an ordinary public URL across common phones.
3. Get physical samples and test durability, packaging, accessible instructions, and actual postage cost.
4. Publish a real product page with final images, dimensions, materials, production location, price, shipping regions/timing, returns/refunds, and contact details.
5. Select a payment and fulfillment route. Prefer a provider that handles seller payouts, taxes, refunds, and shipping status. Keep provider credentials out of the repository.
6. Complete a full test order and refund with the real fulfillment process before accepting public orders.
7. Launch one small batch, track support burden and delivery time, then decide whether to repeat or discontinue it.

## Decisions and setup that will eventually need Maxwell

No action is needed for the concept shop or for collecting the current interest notes. Before the first paid order, Maxwell will need to choose or supply the product to pilot, approve a real supplier quote and price, provide a business return/shipping address, choose fulfillment and payment accounts, set shipping regions, and approve returns, tax, privacy, and support language. These are real-world operating commitments that cannot be invented by the codebase.
