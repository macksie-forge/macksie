import { coreRequest } from "./coreClient.js";

/* The member's own phone number, wired to Core's phone roads:
 *   GET    /api/v1/accounts/phone -> { state: "none"|"pending"|"verified",
 *                                     last4: string|null }
 *   POST   /api/v1/accounts/phone { number } -> the new state
 *   POST   /api/v1/accounts/phone/confirm { code } -> the new state
 *   POST   /api/v1/accounts/phone/remove        -> the new state
 * When no live messaging provider is configured the road refuses;
 * the face shows that as an honest "not switched on yet" state and
 * never pretends a code was sent. Any other refusal keeps the
 * road's own words (the troll refusal among them). The desktop
 * shell's faces.js carries the same words — one section, two
 * surfaces. */

export const PHONE_ROAD = "/api/v1/accounts/phone";

export const PHONE_OFF_WORDS =
  "Phone numbers are not switched on yet. Macksie cannot send text messages until a messaging service is connected, so no code can be sent and no number can be proved yet. Nothing is saved when you try.";
export const PHONE_NONE_WORDS =
  "No phone number is on your account. Add one below and Macksie will text a code to it; typing the code back proves the number is yours.";

export function phoneView(answer, error) {
  if (error) {
    const text = String(error && error.message ? error.message : error);
    if (/not (switched on|configured|set up)|no provider|provider.*not/i.test(text)) {
      return { state: "off", last4: null, words: PHONE_OFF_WORDS, refusal: null };
    }
    return { state: "refused", last4: null, words: text, refusal: text };
  }
  const state = answer && typeof answer.state === "string" ? answer.state : "none";
  const last4 =
    answer && typeof answer.last4 === "string" && answer.last4 !== "" ? answer.last4 : null;
  if (state === "pending") {
    return {
      state,
      last4,
      words: `A text with a code went to the number ending ${last4 || "····"}. Type the code below to prove the number is yours.`,
      refusal: null,
    };
  }
  if (state === "verified") {
    return {
      state,
      last4,
      words: `Your number ending ${last4 || "····"} is on your account, and proved yours.`,
      refusal: null,
    };
  }
  return { state: "none", last4: null, words: PHONE_NONE_WORDS, refusal: null };
}

async function phoneCall(method, path, body) {
  try {
    const options = { method };
    if (body != null) {
      options.headers = { "Content-Type": "application/json" };
      options.body = JSON.stringify(body);
    }
    return phoneView(await coreRequest(path, options), null);
  } catch (error) {
    return phoneView(null, error);
  }
}

export function fetchPhone() {
  return phoneCall("GET", PHONE_ROAD, null);
}

export function addPhone(number) {
  return phoneCall("POST", PHONE_ROAD, { number: String(number || "").trim() });
}

export function verifyPhone(code) {
  return phoneCall("POST", `${PHONE_ROAD}/confirm`, { code: String(code || "").trim() });
}

export function removePhone() {
  return phoneCall("POST", `${PHONE_ROAD}/remove`, {});
}
