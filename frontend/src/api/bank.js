import { coreRequest } from "./coreClient.js";

/* The Bank (space 19, The Ledger — its public face) reads Core's
 * bank road:
 *   GET /api/v1/bank/bitcoin -> { address: string|null, uri: string|null }
 * `uri` is the BIP-21 form ("bitcoin:<address>"); when the road
 * leaves it null the face builds it from the address. While the
 * address is null the Bank says so in plain words — the founder's
 * address appears once he sets up his wallet; nobody invents one.
 * Tip lines on the free-content faces read the same value (content
 * payloads may carry it as `tip_btc_address`); while it is null a
 * tip line points at the Bank. The desktop shell's faces.js carries
 * the same words and the same shaping — one Bank, two surfaces. */

export const BANK_ROAD = "/api/v1/bank/bitcoin";

export const BANK_INTRO =
  "The Bank is Macksie's public Bitcoin address. Tips for the free books, music and films here go to this one address, and anyone can check it is the same address everywhere it stands.";
export const BANK_EMPTY_WORDS =
  "No Bitcoin address stands here yet. It appears once the founder sets up his wallet and puts his address in — until then, tips cannot be taken, and nothing here pretends they can.";
export const BANK_SET_WORDS =
  "Send Bitcoin tips to this address. The code picture below is the same address, for a phone camera.";
export const TIP_EMPTY_WORDS =
  "Tips go through the Bank — its Bitcoin address stands there once the wallet is set up.";

export function bankView(answer) {
  const address =
    answer && typeof answer.address === "string" && answer.address.trim() !== ""
      ? answer.address.trim()
      : null;
  if (!address) {
    return { state: "empty", address: null, uri: null, intro: BANK_INTRO, words: BANK_EMPTY_WORDS };
  }
  const uri =
    typeof answer.uri === "string" && answer.uri.trim() !== ""
      ? answer.uri.trim()
      : `bitcoin:${address}`;
  return { state: "set", address, uri, intro: BANK_INTRO, words: BANK_SET_WORDS };
}

export function tipLineView(tipBtcAddress) {
  const address =
    typeof tipBtcAddress === "string" && tipBtcAddress.trim() !== ""
      ? tipBtcAddress.trim()
      : null;
  if (address) {
    return {
      state: "set",
      address,
      text: `If this was worth something to you, tips in Bitcoin go to ${address} — the Bank's address.`,
      href: null,
    };
  }
  return { state: "empty", address: null, text: TIP_EMPTY_WORDS, href: "/treasury" };
}

export async function fetchBank() {
  return bankView(await coreRequest(BANK_ROAD));
}
