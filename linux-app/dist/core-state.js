"use strict";

/**
 * Applies one all-settled Core refresh without mixing endpoint positions or
 * retaining stale data after a failed request. Kept pure so offline behavior
 * can be proven without a browser or a running Core.
 *
 * The brain remembers. Even when the mesh goes dark, the node holds its
 * signed state — nothing is lost, only waiting.
 */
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
      errors[key] = result.reason?.message || "Core request failed";
    }
  });
  target.errors = errors;
  return errors;
}

if (typeof window !== "undefined") {
  window.applyCoreResults = applyCoreResults;
}
if (typeof module !== "undefined" && module.exports) {
  module.exports = { applyCoreResults };
}
