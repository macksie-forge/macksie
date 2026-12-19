import { coreRawPost, coreRequest } from "./coreClient";

const json = (body) => ({ method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });

function toBase64(blob) {
  return new Promise((resolve, reject) => {
    const r = new FileReader();
    r.onload = () => resolve(String(r.result).split(",")[1] || "");
    r.onerror = () => reject(new Error("That file could not be read."));
    r.readAsDataURL(blob);
  });
}

/** Put a clip on the member's Ivy shelf. Small Glimpses go in one piece;
 *  bigger clips go up in resumable chunks. `onProgress(percent)` is told
 *  how far along a chunked upload is. Returns the stored clip. */
export async function uploadIvyClip(file, fileName, meta, onProgress) {
  if (file.size <= 16 * 1024 * 1024 || meta.format === "short") {
    return coreRequest("/api/v1/ivy/mine", json({ ...meta, file_name: fileName, file_base64: await toBase64(file) }));
  }
  let up = await coreRequest("/api/v1/ivy/mine/uploads", json({ file_name: fileName, format: meta.format, size_bytes: file.size }));
  const id = encodeURIComponent(up.upload_id);
  let tries = 0;
  while (up.received < up.size_bytes) {
    const end = Math.min(up.received + up.chunk_bytes, up.size_bytes);
    try {
      up = await coreRawPost(`/api/v1/ivy/mine/uploads/${id}?offset=${up.received}`, file.slice(up.received, end));
      tries = 0;
      onProgress?.(Math.round((up.received * 100) / up.size_bytes));
    } catch (error) {
      if (++tries > 4) throw error;
      await new Promise((r) => setTimeout(r, 1500 * tries));
      up = await coreRequest(`/api/v1/ivy/mine/uploads/${id}`);
    }
  }
  return coreRequest(`/api/v1/ivy/mine/uploads/${id}/finish`, json(meta));
}
