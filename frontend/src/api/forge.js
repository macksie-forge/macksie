import { coreRequest, optionalCoreRequest } from "./coreClient.js";

/* The Forge roads on this computer: repos and the dedicated git
 * tokens that clone and push them. Everything here stays on
 * the member's own Core — no repo function sends a member to
 * an outside host. */

export function forgeRepoPath(owner, name, suffix = "") {
  return `/api/v1/forge/repos/${encodeURIComponent(owner)}/${encodeURIComponent(name)}${suffix}`;
}

export function listForgeRepos() {
  return coreRequest("/api/v1/forge/repos");
}

export function createForgeRepo({ name, description = "", visibility = "private" }) {
  return coreRequest("/api/v1/forge/repos", {
    method: "POST",
    body: JSON.stringify({ name, description, visibility }),
  });
}

export function getForgeTree(owner, name, path = "") {
  return coreRequest(`${forgeRepoPath(owner, name, "/tree")}?path=${encodeURIComponent(path)}`);
}

export function getForgeFile(owner, name, path) {
  return coreRequest(`${forgeRepoPath(owner, name, "/file")}?path=${encodeURIComponent(path)}`);
}

/* A repo without a README answers 404; that is a plain
 * "not yet", not a failure of the page. */
export function getForgeReadme(owner, name) {
  return optionalCoreRequest(forgeRepoPath(owner, name, "/readme"));
}

export function listGitTokens() {
  return coreRequest("/api/v1/forge/git-tokens");
}

/* Mint a git token. `repos` optionally names the member's
 * own repos the token is limited to; empty means the token
 * works on every repo, exactly as tokens always have. */
export function createGitToken(label = "", repos = []) {
  return coreRequest("/api/v1/forge/git-tokens", {
    method: "POST",
    body: JSON.stringify({ label, repos }),
  });
}

export function revokeGitToken(id) {
  return coreRequest(`/api/v1/forge/git-tokens/${encodeURIComponent(id)}`, {
    method: "DELETE",
  });
}

/* The clone address for a repo, on this computer: the repo's own
 * clone_path under the Core base the app already talks to. */
export function forgeCloneUrl(coreBase, repo) {
  return `${coreBase}${repo.clone_path}`;
}
