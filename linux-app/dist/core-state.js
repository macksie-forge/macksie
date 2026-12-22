"use strict";

/**
 * Applies one all-settled Core refresh without mixing endpoint positions or
 * retaining stale data after a failed request. Kept pure so offline behavior
 * can be proven without a browser or a running Core.
 *
 * The brain remembers. Even when the mesh goes dark, the node holds its
 * signed state — nothing is lost, only waiting.
 */
const CORE_UNREACHABLE_WORDS = "Macksie is not answering on this computer yet, so this part is waiting. It fills in once Macksie is running.";

/** A failed Core request in plain words. A request that never reached the
 *  Core (the browser's "Failed to fetch", WebKit's "Load failed", the Rust
 *  bridge's "Core request failed: …", or a bare string rejection with no
 *  words) reads as the Core not answering; the Core's own words stand. */
function coreErrorWords(reason) {
  const words = typeof reason === "string" ? reason : reason?.message;
  if (!words || /^(Failed to fetch|Load failed|NetworkError\b|Core request failed\b)/i.test(words)) {
    return CORE_UNREACHABLE_WORDS;
  }
  return words;
}

function applyCoreResults(target, requests, results) {
  if (requests.length !== results.length) {
    throw new Error("Core refresh request/result count mismatch");
  }

  const errors = {};
  results.forEach((result, index) => {
    const [key] = requests[index];
    if (result.status === "fulfilled") {
      target[key] = result.value;
    } else {
      target[key] = null;
      errors[key] = coreErrorWords(result.reason);
    }
  });
  target.errors = errors;
  return errors;
}

if (typeof window !== "undefined") {
  window.applyCoreResults = applyCoreResults;
  window.coreErrorWords = coreErrorWords;
}
if (typeof module !== "undefined" && module.exports) {
  module.exports = { applyCoreResults, coreErrorWords, CORE_UNREACHABLE_WORDS };
}
