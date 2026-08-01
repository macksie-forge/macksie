import { useCallback, useEffect, useMemo, useState } from "react";
import { coreBlobRequest, coreRequest } from "../api/coreClient";

export const PIC_ALBUM_READ_CAPABILITY = "PicAlbumRead";

function fileAsBase64(file) {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result).split(",", 2)[1] || "");
    reader.onerror = () => reject(new Error("Could not read the selected file"));
    reader.readAsDataURL(file);
  });
}

export function usePortraitGallery() {
  const [files, setFiles] = useState(null);
  const [images, setImages] = useState({});
  const [error, setError] = useState(null);
  const [uploading, setUploading] = useState(false);
  const [albums, setAlbums] = useState(null);
  const [grants, setGrants] = useState(null);
  const [revocations, setRevocations] = useState(null);

  const refresh = useCallback(async () => {
    try {
      const next = await coreRequest("/api/v1/files");
      setFiles(next);
      const [nextAlbums, nextGrants, nextRevocations] = await Promise.all([
        coreRequest("/api/v1/pic/albums"),
        coreRequest("/api/v1/kin/grants"),
        coreRequest("/api/v1/kin/revocations"),
      ]);
      setAlbums(nextAlbums);
      setGrants(nextGrants);
      setRevocations(nextRevocations);
      setError(null);
    } catch (nextError) {
      setFiles(null);
      setAlbums(null);
      setGrants(null);
      setRevocations(null);
      setError(nextError.message);
    }
  }, []);

  useEffect(() => { refresh(); }, [refresh]);

  const published = useMemo(() => Array.isArray(files)
    ? files.filter((file) => file.visibility === "public" && file.content_type?.startsWith("image/"))
    : [], [files]);

  useEffect(() => {
    let cancelled = false;
    const urls = [];
    Promise.all(published.map(async (file) => {
      try {
        const blob = await coreBlobRequest(`/api/v1/files/${encodeURIComponent(file.file_id)}/content`);
        const url = URL.createObjectURL(blob);
        urls.push(url);
        return [file.file_id, url];
      } catch {
        return [file.file_id, null];
      }
    })).then((entries) => { if (!cancelled) setImages(Object.fromEntries(entries)); });
    return () => { cancelled = true; urls.forEach((url) => URL.revokeObjectURL(url)); };
  }, [published]);

  const upload = useCallback(async (file, visibility) => {
    if (!file?.type.startsWith("image/")) throw new Error("Portrait accepts image files only");
    setUploading(true);
    try {
      await coreRequest("/api/v1/files", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ file_name: file.name, content_type: file.type, visibility, content_base64: await fileAsBase64(file) }),
      });
      await refresh();
    } finally {
      setUploading(false);
    }
  }, [refresh]);

  const createAlbum = useCallback(async (title, fileIds) => {
    await coreRequest("/api/v1/pic/albums", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ title, file_ids: fileIds }),
    });
    await refresh();
  }, [refresh]);

  const grantAlbum = useCallback(async (albumId, audienceIdentity, audienceDeviceId = "") => {
    const result = await coreRequest("/api/v1/kin/grants", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        audience_identity: audienceIdentity,
        audience_device_id: audienceDeviceId.trim() || null,
        capability: PIC_ALBUM_READ_CAPABILITY,
        resource_id: `pic.album/${albumId}`,
        constraints: {},
        ttl_seconds: null,
      }),
    });
    await refresh();
    return result;
  }, [refresh]);

  const revokeGrant = useCallback(async (grantId) => {
    const result = await coreRequest(`/api/v1/kin/grants/${encodeURIComponent(grantId)}/revoke`, { method: "POST" });
    await refresh();
    return result;
  }, [refresh]);

  return { files, published, images, albums, grants, revocations, error, uploading, upload, createAlbum, grantAlbum, revokeGrant, refresh };
}
