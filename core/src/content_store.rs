//! In-process implementation of [`ContentStore`].
//!
//! Wraps [`FileStore`] and translates between its types and the
//! trait's protocol-level types. This is the v0 adapter — identical
//! behavior, behind the trait boundary.

use std::sync::Arc;

use crate::files::FileStore;
use macksie_node_api::{
    ContentDeleteRequest, ContentError, ContentId, ContentMetadata, ContentReadRequest,
    ContentStore, ContentWriteRequest, PrivateObjectBytes, TombstoneId,
};

/// A [`ContentStore`] backed by the in-process [`FileStore`].
pub struct InProcessContentStore {
    files: Arc<FileStore>,
}

impl InProcessContentStore {
    pub fn new(files: Arc<FileStore>) -> Self {
        Self { files }
    }

    /// Access the underlying `FileStore` for operations not yet behind
    /// the trait (signed request replay check, direct read for pic albums).
    pub fn files(&self) -> &FileStore {
        &self.files
    }
}

#[async_trait::async_trait]
impl ContentStore for InProcessContentStore {
    async fn read_private_object(
        &self,
        request: ContentReadRequest,
    ) -> Result<PrivateObjectBytes, ContentError> {
        let (stored, bytes) = self.files.read(&request.file_id).map_err(|e| {
            if e.contains("Unknown file") {
                ContentError::NotFound(request.file_id)
            } else {
                ContentError::Storage(e)
            }
        })?;

        Ok(PrivateObjectBytes {
            file_id: stored.file_id,
            bytes,
            content_type: stored.content_type,
            content_hash_sha256_hex: stored.content_hash,
        })
    }

    async fn write_private_object(
        &self,
        request: ContentWriteRequest,
    ) -> Result<ContentId, ContentError> {
        let visibility = match request.visibility.as_str() {
            "private" => crate::files::Visibility::Private,
            "public" => crate::files::Visibility::Public,
            other => {
                return Err(ContentError::Storage(format!(
                    "unknown visibility: {other}"
                )));
            }
        };

        let stored = self
            .files
            .save(
                request.file_name,
                request.content_type,
                &request.bytes,
                None,
                visibility,
                request.uploaded_by_device_id,
            )
            .map_err(ContentError::Storage)?;

        Ok(ContentId {
            file_id: stored.file_id,
            content_hash_sha256_hex: stored.content_hash,
        })
    }

    async fn delete_private_object(
        &self,
        _request: ContentDeleteRequest,
    ) -> Result<TombstoneId, ContentError> {
        // FileStore does not yet support deletion. Return NotFound so the
        // caller knows the operation is not supported rather than silently
        // succeeding. This will be implemented when H-06 (encrypted Vault)
        // adds delete semantics.
        Err(ContentError::Storage(
            "delete not yet implemented".to_string(),
        ))
    }

    async fn list_metadata(&self) -> Result<Vec<ContentMetadata>, ContentError> {
        let files = self.files.list().map_err(ContentError::Storage)?;

        Ok(files
            .into_iter()
            .map(|f| ContentMetadata {
                file_id: f.file_id,
                file_name: f.file_name,
                content_type: f.content_type,
                size_bytes: f.size_bytes,
                visibility: format!("{:?}", f.visibility).to_lowercase(),
                is_encrypted: false,
            })
            .collect())
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn temp_file_store() -> Arc<FileStore> {
        let suffix = uuid::Uuid::new_v4();
        let dir = std::env::temp_dir().join(format!("macksie-content-test-{suffix}"));
        let index = dir.join("vault_index.json");
        let files = dir.join("vault_files");
        Arc::new(FileStore::load_from_paths(index, files).expect("test file store"))
    }

    #[tokio::test]
    async fn write_then_read_round_trip() {
        let content_store = InProcessContentStore::new(temp_file_store());

        let content = b"hello content store";
        let write_result = content_store
            .write_private_object(ContentWriteRequest {
                file_name: "test.txt".into(),
                content_type: "text/plain".into(),
                bytes: content.to_vec(),
                visibility: "private".into(),
                uploaded_by_device_id: "d-test-1".into(),
            })
            .await
            .expect("write");

        assert!(!write_result.file_id.is_empty());
        assert!(!write_result.content_hash_sha256_hex.is_empty());

        let read_result = content_store
            .read_private_object(ContentReadRequest {
                file_id: write_result.file_id.clone(),
                caller_identity: "alice.macksie.com".into(),
                caller_device_id: "d-test-1".into(),
            })
            .await
            .expect("read");

        assert_eq!(read_result.file_id, write_result.file_id);
        assert_eq!(read_result.bytes, content);
        assert_eq!(read_result.content_type, "text/plain");
    }

    #[tokio::test]
    async fn list_metadata_returns_written_files() {
        let content_store = InProcessContentStore::new(temp_file_store());

        content_store
            .write_private_object(ContentWriteRequest {
                file_name: "photo.jpg".into(),
                content_type: "image/jpeg".into(),
                // Run #9: the Vault sniffs — a claimed JPEG must
                // be one, so the fixture wears a real JPEG shape.
                bytes: vec![
                    0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x07, b'J', b'F', b'I', b'F', 0x00, 0xFF, 0xDA,
                    0x00, 0x08, 1, 2, 3, 0xFF, 0x00, 9, 0xFF, 0xD9,
                ],
                visibility: "private".into(),
                uploaded_by_device_id: "d-test-1".into(),
            })
            .await
            .expect("write");

        let metadata = content_store.list_metadata().await.expect("list");
        assert_eq!(metadata.len(), 1);
        assert_eq!(metadata[0].file_name, "photo.jpg");
        assert_eq!(metadata[0].size_bytes, 23);
    }

    #[tokio::test]
    async fn read_nonexistent_returns_not_found() {
        let content_store = InProcessContentStore::new(temp_file_store());

        let err = content_store
            .read_private_object(ContentReadRequest {
                file_id: "nonexistent".into(),
                caller_identity: "alice.macksie.com".into(),
                caller_device_id: "d-test-1".into(),
            })
            .await
            .unwrap_err();

        assert!(matches!(err, ContentError::NotFound(_)));
    }

    /// Proves the "object bytes never enter Keep memory" invariant:
    /// when the ContentStore is accessed through the trait, the caller
    /// only sees `PrivateObjectBytes` — the actual file I/O happens
    /// inside the store implementation. In this in-process adapter the
    /// bytes do pass through memory (they must, for now), but the trait
    /// boundary means a future UDS implementation can enforce true
    /// isolation. This test verifies the trait contract is sound.
    #[tokio::test]
    async fn trait_boundary_is_sound_for_byte_isolation() {
        let content_store =
            Arc::new(InProcessContentStore::new(temp_file_store())) as Arc<dyn ContentStore>;

        let data = b"secret bytes that should only live in the node";
        let write_result = content_store
            .write_private_object(ContentWriteRequest {
                file_name: "secret.bin".into(),
                content_type: "application/octet-stream".into(),
                bytes: data.to_vec(),
                visibility: "private".into(),
                uploaded_by_device_id: "d-test-1".into(),
            })
            .await
            .expect("write");

        // The trait returns the bytes — the contract is that a future
        // UDS implementation would serialize them over the socket rather
        // than sharing memory. The test verifies the round-trip works
        // through the trait interface.
        let read_result = content_store
            .read_private_object(ContentReadRequest {
                file_id: write_result.file_id,
                caller_identity: "test".into(),
                caller_device_id: "d-test-1".into(),
            })
            .await
            .expect("read");

        assert_eq!(read_result.bytes, data);
    }
}
