//! Kin authorization primitives.
//!
//! This module is deliberately pure and dependency-free so its authorization
//! semantics can be reviewed before it is wired into Core persistence and HTTP
//! routes. Signatures are carried by the events but must be verified by Core's
//! identity layer before calling [`KinLedger::accept_grant`] or
//! [`KinLedger::accept_revocation`].

use std::collections::{BTreeMap, BTreeSet};

pub const KIN_PROTOCOL_VERSION: u8 = 1;
const MAX_TEXT_BYTES: usize = 256;
const MAX_CONSTRAINTS: usize = 16;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Capability {
    ComMessageSend,
    ComMessageReceive,
    PresenceRead,
    PicAlbumRead,
    PicAlbumContribute,
    FilesResourceRead,
    BackupFragmentStore,
    BackupRestoreAssist,
    RecoveryGuardianParticipate,
}

impl Capability {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::ComMessageSend => "com.message.send",
            Self::ComMessageReceive => "com.message.receive",
            Self::PresenceRead => "presence.read",
            Self::PicAlbumRead => "pic.album.read",
            Self::PicAlbumContribute => "pic.album.contribute",
            Self::FilesResourceRead => "files.resource.read",
            Self::BackupFragmentStore => "backup.fragment.store",
            Self::BackupRestoreAssist => "backup.restore.assist",
            Self::RecoveryGuardianParticipate => "recovery.guardian.participate",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Grant {
    pub protocol_version: u8,
    pub grant_id: String,
    pub relationship_id: String,
    pub issuer_identity: String,
    pub audience_identity: String,
    pub capability: Capability,
    pub resource_id: String,
    pub audience_device_id: Option<String>,
    pub not_before_unix: u64,
    pub expires_at_unix: Option<u64>,
    pub constraints: BTreeMap<String, String>,
    pub issued_at_unix: u64,
    pub signature: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Revocation {
    pub protocol_version: u8,
    pub revocation_id: String,
    pub grant_id: String,
    pub revoked_by_identity: String,
    pub revoked_at_unix: u64,
    pub signature: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RequesterKind {
    Named,
    Troll,
    Anonymous,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuthorizationRequest<'a> {
    pub audience_identity: &'a str,
    pub audience_device_id: &'a str,
    pub capability: Capability,
    pub resource_id: &'a str,
    pub at_unix: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Denial {
    NoMatchingGrant,
    NotYetValid,
    Expired,
    Revoked,
    WrongDevice,
    UnsupportedConstraints,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Decision {
    Allowed { grant_id: String },
    Denied(Denial),
}

#[derive(Default)]
pub struct KinLedger {
    grants: BTreeMap<String, Grant>,
    revoked_grants: BTreeSet<String>,
    revocation_ids: BTreeSet<String>,
}

impl Grant {
    pub fn validate(&self) -> Result<(), String> {
        if self.protocol_version != KIN_PROTOCOL_VERSION {
            return Err("Unsupported Kin protocol version".to_string());
        }
        for (label, value) in [
            ("grant ID", self.grant_id.as_str()),
            ("relationship ID", self.relationship_id.as_str()),
            ("issuer identity", self.issuer_identity.as_str()),
            ("audience identity", self.audience_identity.as_str()),
            ("resource ID", self.resource_id.as_str()),
            ("signature", self.signature.as_str()),
        ] {
            validate_text(label, value)?;
        }
        if let Some(device_id) = &self.audience_device_id {
            validate_text("audience device ID", device_id)?;
        }
        if self
            .expires_at_unix
            .is_some_and(|expires| expires <= self.not_before_unix)
        {
            return Err("Kin grant must expire after it becomes valid".to_string());
        }
        if self.not_before_unix < self.issued_at_unix {
            return Err("Kin grant cannot become valid before it is issued".to_string());
        }
        if self.constraints.len() > MAX_CONSTRAINTS {
            return Err("Kin grant has too many constraints".to_string());
        }
        for (key, value) in &self.constraints {
            validate_text("constraint name", key)?;
            validate_text("constraint value", value)?;
        }
        Ok(())
    }

    /// Deterministic length-framed proof bytes for the Core signature layer.
    ///
    /// Constraints are deterministic because `BTreeMap` sorts keys. The
    /// signature itself is excluded.
    pub fn proof_bytes(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let mut proof = Vec::new();
        proof.extend_from_slice(b"MACKSIE-KIN-GRANT");
        frame(&mut proof, &[self.protocol_version]);
        frame(&mut proof, self.grant_id.as_bytes());
        frame(&mut proof, self.relationship_id.as_bytes());
        frame(&mut proof, self.issuer_identity.as_bytes());
        frame(&mut proof, self.audience_identity.as_bytes());
        frame(&mut proof, self.capability.as_str().as_bytes());
        frame(&mut proof, self.resource_id.as_bytes());
        frame(
            &mut proof,
            self.audience_device_id.as_deref().unwrap_or("").as_bytes(),
        );
        frame(&mut proof, &self.not_before_unix.to_be_bytes());
        frame(
            &mut proof,
            &self.expires_at_unix.unwrap_or(u64::MAX).to_be_bytes(),
        );
        frame(&mut proof, &self.issued_at_unix.to_be_bytes());
        frame(&mut proof, &(self.constraints.len() as u32).to_be_bytes());
        for (key, value) in &self.constraints {
            frame(&mut proof, key.as_bytes());
            frame(&mut proof, value.as_bytes());
        }
        Ok(proof)
    }
}

impl Revocation {
    pub fn validate(&self) -> Result<(), String> {
        if self.protocol_version != KIN_PROTOCOL_VERSION {
            return Err("Unsupported Kin protocol version".to_string());
        }
        for (label, value) in [
            ("revocation ID", self.revocation_id.as_str()),
            ("grant ID", self.grant_id.as_str()),
            ("revoking identity", self.revoked_by_identity.as_str()),
            ("signature", self.signature.as_str()),
        ] {
            validate_text(label, value)?;
        }
        Ok(())
    }

    pub fn proof_bytes(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let mut proof = Vec::new();
        proof.extend_from_slice(b"MACKSIE-KIN-REVOKE");
        frame(&mut proof, &[self.protocol_version]);
        frame(&mut proof, self.revocation_id.as_bytes());
        frame(&mut proof, self.grant_id.as_bytes());
        frame(&mut proof, self.revoked_by_identity.as_bytes());
        frame(&mut proof, &self.revoked_at_unix.to_be_bytes());
        Ok(proof)
    }
}

impl KinLedger {
    /// Accepts a grant only after the caller verifies its signature.
    pub fn accept_grant(&mut self, grant: Grant) -> Result<(), String> {
        grant.validate()?;
        if self.grants.contains_key(&grant.grant_id) {
            return Err("Kin grant ID already exists".to_string());
        }
        self.grants.insert(grant.grant_id.clone(), grant);
        Ok(())
    }

    /// Accepts a revocation only after the caller verifies its signature.
    ///
    /// Protocol v1 permits only the grant issuer to revoke. Delegated
    /// revocation can be added later with an explicit proof chain.
    pub fn accept_revocation(&mut self, revocation: Revocation) -> Result<(), String> {
        revocation.validate()?;
        let grant = self
            .grants
            .get(&revocation.grant_id)
            .ok_or_else(|| "Cannot revoke an unknown Kin grant".to_string())?;
        if grant.issuer_identity != revocation.revoked_by_identity {
            return Err("Only the Kin grant issuer may revoke protocol-v1 grants".to_string());
        }
        if revocation.revoked_at_unix < grant.issued_at_unix {
            return Err("Kin revocation cannot predate its grant".to_string());
        }
        if self.revocation_ids.contains(&revocation.revocation_id) {
            return Err("Kin revocation ID already exists".to_string());
        }
        self.revocation_ids.insert(revocation.revocation_id);
        self.revoked_grants.insert(revocation.grant_id);
        Ok(())
    }

    pub fn authorize(&self, request: &AuthorizationRequest<'_>) -> Decision {
        let candidates = self.grants.values().filter(|grant| {
            grant.audience_identity == request.audience_identity
                && grant.capability == request.capability
                && grant.resource_id == request.resource_id
        });

        let mut denial = Denial::NoMatchingGrant;
        for grant in candidates {
            if self.revoked_grants.contains(&grant.grant_id) {
                denial = Denial::Revoked;
                continue;
            }
            if request.at_unix < grant.not_before_unix {
                denial = Denial::NotYetValid;
                continue;
            }
            if grant
                .expires_at_unix
                .is_some_and(|expires| request.at_unix >= expires)
            {
                denial = Denial::Expired;
                continue;
            }
            if grant
                .audience_device_id
                .as_deref()
                .is_some_and(|device| device != request.audience_device_id)
            {
                denial = Denial::WrongDevice;
                continue;
            }
            // Constraint syntax is signed but no protocol-v1 evaluator exists
            // yet. Ignoring a constraint would silently grant more authority
            // than the issuer expressed, so constrained grants fail closed.
            if !grant.constraints.is_empty() {
                denial = Denial::UnsupportedConstraints;
                continue;
            }
            return Decision::Allowed {
                grant_id: grant.grant_id.clone(),
            };
        }
        Decision::Denied(denial)
    }

    pub fn active_grants(&self) -> impl Iterator<Item = &Grant> {
        self.grants
            .values()
            .filter(|grant| !self.revoked_grants.contains(&grant.grant_id))
    }
}

/// Protected accounts reject Troll and anonymous contact regardless of a
/// remote claim. Named contact still requires a valid Kin relationship grant.
pub fn protected_contact_allowed(
    requester_kind: RequesterKind,
    has_approved_relationship: bool,
) -> bool {
    requester_kind == RequesterKind::Named && has_approved_relationship
}

fn validate_text(label: &str, value: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        return Err(format!("Kin {label} cannot be empty"));
    }
    if value.len() > MAX_TEXT_BYTES {
        return Err(format!("Kin {label} exceeds {MAX_TEXT_BYTES} bytes"));
    }
    if value.chars().any(char::is_control) {
        return Err(format!("Kin {label} contains control characters"));
    }
    Ok(())
}

fn frame(destination: &mut Vec<u8>, value: &[u8]) {
    destination.extend_from_slice(&(value.len() as u32).to_be_bytes());
    destination.extend_from_slice(value);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grant(capability: Capability) -> Grant {
        Grant {
            protocol_version: KIN_PROTOCOL_VERSION,
            grant_id: format!("grant-{}", capability.as_str()),
            relationship_id: "relationship-maxwell-scarlett".to_string(),
            issuer_identity: "maxwell.macksie.com".to_string(),
            audience_identity: "scarlett.macksie.com".to_string(),
            capability,
            resource_id: "resource-family-album".to_string(),
            audience_device_id: Some("scarlett-phone".to_string()),
            not_before_unix: 100,
            expires_at_unix: Some(1_000),
            constraints: BTreeMap::new(),
            issued_at_unix: 100,
            signature: "test-only-signature".to_string(),
        }
    }

    fn request(capability: Capability) -> AuthorizationRequest<'static> {
        AuthorizationRequest {
            audience_identity: "scarlett.macksie.com",
            audience_device_id: "scarlett-phone",
            capability,
            resource_id: "resource-family-album",
            at_unix: 200,
        }
    }

    #[test]
    fn exact_content_grant_allows_only_matching_capability() {
        let mut ledger = KinLedger::default();
        ledger
            .accept_grant(grant(Capability::PicAlbumRead))
            .expect("accept grant");

        assert!(matches!(
            ledger.authorize(&request(Capability::PicAlbumRead)),
            Decision::Allowed { .. }
        ));
        assert_eq!(
            ledger.authorize(&request(Capability::PicAlbumContribute)),
            Decision::Denied(Denial::NoMatchingGrant)
        );
    }

    #[test]
    fn storage_never_implies_content_access_or_recovery() {
        let mut ledger = KinLedger::default();
        ledger
            .accept_grant(grant(Capability::BackupFragmentStore))
            .expect("accept storage grant");

        assert!(matches!(
            ledger.authorize(&request(Capability::BackupFragmentStore)),
            Decision::Allowed { .. }
        ));
        assert_eq!(
            ledger.authorize(&request(Capability::FilesResourceRead)),
            Decision::Denied(Denial::NoMatchingGrant)
        );
        assert_eq!(
            ledger.authorize(&request(Capability::RecoveryGuardianParticipate)),
            Decision::Denied(Denial::NoMatchingGrant)
        );
    }

    #[test]
    fn issuer_revocation_blocks_future_authorization() {
        let mut ledger = KinLedger::default();
        let grant = grant(Capability::PicAlbumRead);
        let grant_id = grant.grant_id.clone();
        ledger.accept_grant(grant).expect("accept grant");
        ledger
            .accept_revocation(Revocation {
                protocol_version: KIN_PROTOCOL_VERSION,
                revocation_id: "revoke-family-album".to_string(),
                grant_id,
                revoked_by_identity: "maxwell.macksie.com".to_string(),
                revoked_at_unix: 300,
                signature: "test-only-signature".to_string(),
            })
            .expect("accept revocation");

        assert_eq!(
            ledger.authorize(&request(Capability::PicAlbumRead)),
            Decision::Denied(Denial::Revoked)
        );
    }

    #[test]
    fn wrong_identity_cannot_revoke() {
        let mut ledger = KinLedger::default();
        let grant = grant(Capability::PicAlbumRead);
        let grant_id = grant.grant_id.clone();
        ledger.accept_grant(grant).expect("accept grant");

        let error = ledger
            .accept_revocation(Revocation {
                protocol_version: KIN_PROTOCOL_VERSION,
                revocation_id: "bad-revocation".to_string(),
                grant_id,
                revoked_by_identity: "mallory.macksie.com".to_string(),
                revoked_at_unix: 300,
                signature: "test-only-signature".to_string(),
            })
            .expect_err("wrong issuer must fail");
        assert!(error.contains("issuer"));
    }

    #[test]
    fn device_scope_and_time_bounds_are_enforced() {
        let mut ledger = KinLedger::default();
        ledger
            .accept_grant(grant(Capability::PicAlbumRead))
            .expect("accept grant");

        let mut wrong_device = request(Capability::PicAlbumRead);
        wrong_device.audience_device_id = "untrusted-tablet";
        assert_eq!(
            ledger.authorize(&wrong_device),
            Decision::Denied(Denial::WrongDevice)
        );

        let mut expired = request(Capability::PicAlbumRead);
        expired.at_unix = 1_000;
        assert_eq!(
            ledger.authorize(&expired),
            Decision::Denied(Denial::Expired)
        );
    }

    #[test]
    fn protected_contact_requires_named_approved_relationship() {
        assert!(protected_contact_allowed(RequesterKind::Named, true));
        assert!(!protected_contact_allowed(RequesterKind::Named, false));
        assert!(!protected_contact_allowed(RequesterKind::Troll, true));
        assert!(!protected_contact_allowed(RequesterKind::Anonymous, true));
    }

    #[test]
    fn proof_bytes_are_deterministic_and_cover_constraints() {
        let mut first = grant(Capability::PicAlbumRead);
        first.constraints.insert("history".into(), "future".into());
        first
            .constraints
            .insert("quality".into(), "original".into());
        let mut second = grant(Capability::PicAlbumRead);
        second
            .constraints
            .insert("quality".into(), "original".into());
        second.constraints.insert("history".into(), "future".into());

        assert_eq!(
            first.proof_bytes().expect("first proof"),
            second.proof_bytes().expect("second proof")
        );

        second.constraints.insert("history".into(), "all".into());
        assert_ne!(
            first.proof_bytes().expect("first proof"),
            second.proof_bytes().expect("changed proof")
        );
    }

    #[test]
    fn grant_proof_v1_matches_fixed_interop_vector() {
        let proof = grant(Capability::PicAlbumRead)
            .proof_bytes()
            .expect("proof bytes");
        let actual = proof
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();

        assert_eq!(
            actual,
            concat!(
                "4d41434b5349452d4b494e2d4752414e540000000101",
                "000000146772616e742d7069632e616c62756d2e72656164",
                "0000001d72656c6174696f6e736869702d6d617877656c6c2d736361726c657474",
                "000000136d617877656c6c2e6d61636b7369652e636f6d",
                "00000014736361726c6574742e6d61636b7369652e636f6d",
                "0000000e7069632e616c62756d2e72656164",
                "000000157265736f757263652d66616d696c792d616c62756d",
                "0000000e736361726c6574742d70686f6e65",
                "000000080000000000000064",
                "0000000800000000000003e8",
                "000000080000000000000064",
                "0000000400000000"
            )
        );
    }

    #[test]
    fn unevaluated_constraints_fail_closed() {
        let mut ledger = KinLedger::default();
        let mut constrained = grant(Capability::PicAlbumRead);
        constrained
            .constraints
            .insert("history".into(), "future".into());
        ledger.accept_grant(constrained).expect("accept grant");

        assert_eq!(
            ledger.authorize(&request(Capability::PicAlbumRead)),
            Decision::Denied(Denial::UnsupportedConstraints)
        );
    }

    #[test]
    fn revocations_cannot_predate_grants_or_reuse_event_ids() {
        let mut ledger = KinLedger::default();
        let first = grant(Capability::PicAlbumRead);
        let first_id = first.grant_id.clone();
        ledger.accept_grant(first).expect("accept first grant");

        let error = ledger
            .accept_revocation(Revocation {
                protocol_version: KIN_PROTOCOL_VERSION,
                revocation_id: "revoke-before-issuance".to_string(),
                grant_id: first_id.clone(),
                revoked_by_identity: "maxwell.macksie.com".to_string(),
                revoked_at_unix: 99,
                signature: "test-only-signature".to_string(),
            })
            .expect_err("backdated revocation must fail");
        assert!(error.contains("predate"));

        ledger
            .accept_revocation(Revocation {
                protocol_version: KIN_PROTOCOL_VERSION,
                revocation_id: "shared-revocation-id".to_string(),
                grant_id: first_id,
                revoked_by_identity: "maxwell.macksie.com".to_string(),
                revoked_at_unix: 300,
                signature: "test-only-signature".to_string(),
            })
            .expect("accept first revocation");

        let mut second = grant(Capability::PicAlbumContribute);
        second.grant_id = "second-grant".to_string();
        let second_id = second.grant_id.clone();
        ledger.accept_grant(second).expect("accept second grant");
        let error = ledger
            .accept_revocation(Revocation {
                protocol_version: KIN_PROTOCOL_VERSION,
                revocation_id: "shared-revocation-id".to_string(),
                grant_id: second_id,
                revoked_by_identity: "maxwell.macksie.com".to_string(),
                revoked_at_unix: 400,
                signature: "test-only-signature".to_string(),
            })
            .expect_err("duplicate event ID must fail");
        assert!(error.contains("already exists"));
    }

    #[test]
    fn revocation_proof_v1_matches_fixed_interop_vector() {
        let proof = Revocation {
            protocol_version: KIN_PROTOCOL_VERSION,
            revocation_id: "revoke-family-album".to_string(),
            grant_id: "grant-pic.album.read".to_string(),
            revoked_by_identity: "maxwell.macksie.com".to_string(),
            revoked_at_unix: 300,
            signature: "test-only-signature".to_string(),
        }
        .proof_bytes()
        .expect("proof bytes");
        let actual = proof
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();

        assert_eq!(
            actual,
            concat!(
                "4d41434b5349452d4b494e2d5245564f4b45",
                "0000000101",
                "000000137265766f6b652d66616d696c792d616c62756d",
                "000000146772616e742d7069632e616c62756d2e72656164",
                "000000136d617877656c6c2e6d61636b7369652e636f6d",
                "00000008000000000000012c"
            )
        );
    }
}
