'use strict';
/* SITE CONFIG — the ONE place the entrance reads its site-wide values.
   Run #14 (2026-12-06): the founder's Bitcoin receive address lives
   here and ONLY here. The Bank page, the /api/v1/bank endpoint and
   every tip line on the free-content pages all read this one value
   (through the Bank engine in bank.js, which server.js builds from
   this constant). Ship it EMPTY: with no address set, the Bank page
   honestly says the wallet is coming and tip lines point at /bank.
   When the founder has set up his own wallet (his hands, his seed,
   never on any server), he sets MACKSIE_BANK_ADDRESS in the server's
   environment and every surface lights up from this one slot.
   Receive-only: this is a public address string, never a key. */
const BITCOIN_ADDRESS = String(process.env.MACKSIE_BANK_ADDRESS || '').trim();

module.exports = { BITCOIN_ADDRESS };
