import { coreRequest } from "./coreClient.js";

/* The Vault sharing roads on this computer: the owner shares one
 * private Vault item with one named member, sees who an item
 * is shared with, takes a share back, and every member can
 * list and open what was shared with them. Everything stays
 * on the member's own Core — no vault function sends a member
 * to an outside host. */

export function listVaultFiles() {
  return coreRequest("/api/v1/files");
}

export function shareVaultFile(fileId, recipient) {
  return coreRequest(`/api/v1/vault/files/${encodeURIComponent(fileId)}/share`, {
    method: "POST",
    body: JSON.stringify({ recipient }),
  });
}

export function listVaultShares(fileId) {
  return coreRequest(`/api/v1/vault/files/${encodeURIComponent(fileId)}/shares`);
}

export function revokeVaultShare(fileId, shareId) {
  return coreRequest(
    `/api/v1/vault/files/${encodeURIComponent(fileId)}/shares/${encodeURIComponent(shareId)}/revoke`,
    { method: "POST" },
  );
}

export function listSharedWithMe() {
  return coreRequest("/api/v1/vault/shared-with-me");
}

export function openSharedFile(fileId) {
  return coreRequest(`/api/v1/vault/shared-with-me/${encodeURIComponent(fileId)}`);
}
