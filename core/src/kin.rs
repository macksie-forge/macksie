//! Kin authorization primitives.
//!
//! This module is deliberately pure and dependency-free so its authorization
//! semantics can be reviewed before it is wired into Core persistence and HTTP
//! routes. Signatures are carried by the events but must be verified by Core's
//! identity layer before calling [`KinLedger::accept_grant`] or
//! [`KinLedger::accept_revocation`].

use crate::{error::AppResult, paths::state_dir};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, OpenOptions},
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::Mutex,
};

// v1 — the version we arrived with. Dame says there will be others.
pub const KIN_PROTOCOL_VERSION: u8 = 1;
const MAX_TEXT_BYTES: usize = 256;
const MAX_CONSTRAINTS: usize = 16;

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub enum Capability {
    ComMessageSend,
    ComMessageReceive,
    ComKeyRead,
    PresenceRead,
    PicAlbumRead,
    PicAlbumContribute,
    FilesResourceRead,
    BackupFragmentStore,
    BackupRestoreAssist,
    RecoveryGuardianParticipate,
    // Melee Ward capabilities
    MeleeSessionCreate,
    MeleeSessionJoin,
    MeleeReplayStore,
    MeleeReplayRead,
    MeleeLeaderboardRead,
    MeleeTournamentCreate,
    MeleeTournamentJoin,
    MeleeTournamentResult,
    MeleeWorldGrant,
    MeleeWorldRead,
}

impl Capability {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::ComMessageSend => "com.message.send",
            Self::ComMessageReceive => "com.message.receive",
            Self::ComKeyRead => "com.key.read",
            Self::PresenceRead => "presence.read",
            Self::PicAlbumRead => "pic.album.read",
            Self::PicAlbumContribute => "pic.album.contribute",
            Self::FilesResourceRead => "files.resource.read",
            Self::BackupFragmentStore => "backup.fragment.store",
            Self::BackupRestoreAssist => "backup.restore.assist",
            Self::RecoveryGuardianParticipate => "recovery.guardian.participate",
            Self::MeleeSessionCreate => "melee.session.create",
            Self::MeleeSessionJoin => "melee.session.join",
            Self::MeleeReplayStore => "melee.replay.store",
            Self::MeleeReplayRead => "melee.replay.read",
            Self::MeleeLeaderboardRead => "melee.leaderboard.read",
            Self::MeleeTournamentCreate => "melee.tournament.create",
            Self::MeleeTournamentJoin => "melee.tournament.join",
            Self::MeleeTournamentResult => "melee.tournament.result",
            Self::MeleeWorldGrant => "melee.world.grant",
            Self::MeleeWorldRead => "melee.world.read",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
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

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Revocation {
    pub protocol_version: u8,
    pub revocation_id: String,
    pub grant_id: String,
    pub revoked_by_identity: String,
    pub revoked_at_unix: u64,
    pub signature: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub enum RelationshipDecision {
    Accepted,
    Declined,
}

/// The founding act of Kin: two identities independently recognizing each
/// other before any grant can reference them. A `Grant` whose
/// `relationship_id` does not resolve to an [`RelationshipState::Active`]
/// relationship between its exact issuer/audience pair is rejected — see
/// [`KinLedger::accept_grant`].
#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub enum RelationshipState {
    Proposed,
    Active,
    Declined,
    Ended,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct RelationshipProposal {
    pub protocol_version: u8,
    pub relationship_id: String,
    pub proposer_identity: String,
    pub recipient_identity: String,
    pub proposer_label: String,
    pub proposed_at_unix: u64,
    pub signature: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct RelationshipResponse {
    pub protocol_version: u8,
    pub relationship_id: String,
    pub responder_identity: String,
    pub responder_label: String,
    pub decision: RelationshipDecision,
    pub responded_at_unix: u64,
    pub signature: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct RelationshipEnding {
    pub protocol_version: u8,
    pub relationship_id: String,
    pub ended_by_identity: String,
    pub ended_at_unix: u64,
    pub signature: String,
}

/// The materialized, read-only view of a relationship's current state —
/// computed from its proposal/response/ending events, never itself signed.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct RelationshipRecord {
    pub relationship_id: String,
    pub party_a_identity: String,
    pub party_a_label: String,
    pub party_b_identity: String,
    pub party_b_label: String,
    pub created_at_unix: u64,
    pub state: RelationshipState,
}

impl RelationshipRecord {
    pub fn parties_match(&self, a: &str, b: &str) -> bool {
        (self.party_a_identity == a && self.party_b_identity == b)
            || (self.party_a_identity == b && self.party_b_identity == a)
    }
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

#[derive(Clone, Default)]
pub struct KinLedger {
    grants: BTreeMap<String, Grant>,
    revoked_grants: BTreeSet<String>,
    revocation_ids: BTreeSet<String>,
    revocations: BTreeMap<String, Revocation>,
    relationships: BTreeMap<String, RelationshipRecord>,
    relationship_proposals: BTreeMap<String, RelationshipProposal>,
    relationship_responses: BTreeMap<String, RelationshipResponse>,
    relationship_endings: BTreeMap<String, RelationshipEnding>,
}

pub struct KinStore {
    path: PathBuf,
    ledger: Mutex<KinLedger>,
}

impl Clone for KinStore {
    fn clone(&self) -> Self {
        let ledger = self
            .ledger
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default();
        Self {
            path: self.path.clone(),
            ledger: Mutex::new(ledger),
        }
    }
}

#[derive(Deserialize, Serialize)]
struct KinSnapshot {
    protocol_version: u8,
    grants: Vec<Grant>,
    revocations: Vec<Revocation>,
    #[serde(default)]
    relationship_proposals: Vec<RelationshipProposal>,
    #[serde(default)]
    relationship_responses: Vec<RelationshipResponse>,
    #[serde(default)]
    relationship_endings: Vec<RelationshipEnding>,
}

pub fn load_kin_store(base_dir: Option<&Path>) -> AppResult<KinStore> {
    let directory = state_dir(base_dir)?.join("kin");
    KinStore::load_from_path(directory.join("events.json"))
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

impl RelationshipProposal {
    pub fn validate(&self) -> Result<(), String> {
        if self.protocol_version != KIN_PROTOCOL_VERSION {
            return Err("Unsupported Kin protocol version".to_string());
        }
        for (label, value) in [
            ("relationship ID", self.relationship_id.as_str()),
            ("proposer identity", self.proposer_identity.as_str()),
            ("recipient identity", self.recipient_identity.as_str()),
            ("proposer label", self.proposer_label.as_str()),
            ("signature", self.signature.as_str()),
        ] {
            validate_text(label, value)?;
        }
        if self.proposer_identity == self.recipient_identity {
            return Err("Kin relationship cannot be proposed to oneself".to_string());
        }
        Ok(())
    }

    pub fn proof_bytes(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let mut proof = Vec::new();
        proof.extend_from_slice(b"MACKSIE-KIN-RELATIONSHIP-PROPOSE");
        frame(&mut proof, &[self.protocol_version]);
        frame(&mut proof, self.relationship_id.as_bytes());
        frame(&mut proof, self.proposer_identity.as_bytes());
        frame(&mut proof, self.recipient_identity.as_bytes());
        frame(&mut proof, self.proposer_label.as_bytes());
        frame(&mut proof, &self.proposed_at_unix.to_be_bytes());
        Ok(proof)
    }

    pub fn verify_signature(&self, trusted_proposer_public_key_base64: &str) -> Result<(), String> {
        verify_ed25519(
            &self.proof_bytes()?,
            &self.signature,
            trusted_proposer_public_key_base64,
            "Kin relationship proposal",
        )
    }
}

impl RelationshipResponse {
    pub fn validate(&self) -> Result<(), String> {
        if self.protocol_version != KIN_PROTOCOL_VERSION {
            return Err("Unsupported Kin protocol version".to_string());
        }
        for (label, value) in [
            ("relationship ID", self.relationship_id.as_str()),
            ("responder identity", self.responder_identity.as_str()),
            ("responder label", self.responder_label.as_str()),
            ("signature", self.signature.as_str()),
        ] {
            validate_text(label, value)?;
        }
        Ok(())
    }

    pub fn proof_bytes(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let mut proof = Vec::new();
        proof.extend_from_slice(b"MACKSIE-KIN-RELATIONSHIP-RESPOND");
        frame(&mut proof, &[self.protocol_version]);
        frame(&mut proof, self.relationship_id.as_bytes());
        frame(&mut proof, self.responder_identity.as_bytes());
        frame(&mut proof, self.responder_label.as_bytes());
        frame(
            &mut proof,
            match self.decision {
                RelationshipDecision::Accepted => b"accepted",
                RelationshipDecision::Declined => b"declined",
            },
        );
        frame(&mut proof, &self.responded_at_unix.to_be_bytes());
        Ok(proof)
    }

    pub fn verify_signature(
        &self,
        trusted_responder_public_key_base64: &str,
    ) -> Result<(), String> {
        verify_ed25519(
            &self.proof_bytes()?,
            &self.signature,
            trusted_responder_public_key_base64,
            "Kin relationship response",
        )
    }
}

impl RelationshipEnding {
    pub fn validate(&self) -> Result<(), String> {
        if self.protocol_version != KIN_PROTOCOL_VERSION {
            return Err("Unsupported Kin protocol version".to_string());
        }
        for (label, value) in [
            ("relationship ID", self.relationship_id.as_str()),
            ("ending identity", self.ended_by_identity.as_str()),
            ("signature", self.signature.as_str()),
        ] {
            validate_text(label, value)?;
        }
        Ok(())
    }

    pub fn proof_bytes(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let mut proof = Vec::new();
        proof.extend_from_slice(b"MACKSIE-KIN-RELATIONSHIP-END");
        frame(&mut proof, &[self.protocol_version]);
        frame(&mut proof, self.relationship_id.as_bytes());
        frame(&mut proof, self.ended_by_identity.as_bytes());
        frame(&mut proof, &self.ended_at_unix.to_be_bytes());
        Ok(proof)
    }

    pub fn verify_signature(&self, trusted_ender_public_key_base64: &str) -> Result<(), String> {
        verify_ed25519(
            &self.proof_bytes()?,
            &self.signature,
            trusted_ender_public_key_base64,
            "Kin relationship ending",
        )
    }
}

impl KinLedger {
    /// Verifies and accepts a grant from a public key already bound to the
    /// claimed issuer by Core's trusted identity/device layer.
    pub fn accept_grant_verified(
        &mut self,
        grant: Grant,
        trusted_issuer_public_key_base64: &str,
    ) -> Result<(), String> {
        grant.verify_signature(trusted_issuer_public_key_base64)?;
        self.accept_grant(grant)
    }

    /// Accepts a grant that the Keep has already verified. Used by the
    /// EventDelivery adapter where signature verification happened at the
    /// transport boundary — the Node stores, it does not re-verify.
    pub fn accept_grant_trusted(&mut self, grant: Grant) -> Result<(), String> {
        self.accept_grant(grant)
    }

    /// Tests and trusted persistence replay use this after verification.
    /// Network and API callers must use [`Self::accept_grant_verified`].
    fn accept_grant(&mut self, grant: Grant) -> Result<(), String> {
        grant.validate()?;
        if self.grants.contains_key(&grant.grant_id) {
            return Err("Kin grant ID already exists".to_string());
        }
        // Self-grants (an identity authorizing one of its own other trusted
        // devices) have only one consenting party — trust there comes from
        // device pairing, a separate layer. The relationship handshake below
        // exists for grants *between two different identities*.
        if grant.issuer_identity != grant.audience_identity {
            let relationship = self
                .relationships
                .get(&grant.relationship_id)
                .ok_or_else(|| {
                    "Kin grant references an unknown relationship — fails closed".to_string()
                })?;
            if relationship.state != RelationshipState::Active {
                return Err(
                    "Kin grant references a relationship that is not active — fails closed"
                        .to_string(),
                );
            }
            if !relationship.parties_match(&grant.issuer_identity, &grant.audience_identity) {
                return Err(
                    "Kin grant's issuer/audience do not match the relationship's parties"
                        .to_string(),
                );
            }
        }
        self.grants.insert(grant.grant_id.clone(), grant);
        Ok(())
    }

    /// Verifies and accepts a revocation from a public key already bound to
    /// the revoking identity by Core's trusted identity/device layer.
    pub fn accept_revocation_verified(
        &mut self,
        revocation: Revocation,
        trusted_revoker_public_key_base64: &str,
    ) -> Result<(), String> {
        revocation.verify_signature(trusted_revoker_public_key_base64)?;
        self.accept_revocation(revocation)
    }

    /// Accepts a revocation that the Keep has already verified. See
    /// [`Self::accept_grant_trusted`].
    pub fn accept_revocation_trusted(&mut self, revocation: Revocation) -> Result<(), String> {
        self.accept_revocation(revocation)
    }

    /// Protocol v1 permits only the grant issuer to revoke. Tests and trusted
    /// persistence replay use this after verification.
    fn accept_revocation(&mut self, revocation: Revocation) -> Result<(), String> {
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
        self.revocation_ids.insert(revocation.revocation_id.clone());
        self.revoked_grants.insert(revocation.grant_id.clone());
        self.revocations
            .insert(revocation.revocation_id.clone(), revocation);
        Ok(())
    }

    // Trust, not agenda.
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

    /// True when at least one non-revoked grant exists between the two
    /// named identities in either direction (either as issuer or as
    /// audience). Used by the COM key-lookup route to authorize lookups
    /// only for peers with whom the caller has an established Kin
    /// relationship. Capability and resource scope are not checked —
    /// the existence of ANY accepted, active grant is enough to reveal
    /// the target's signed key publication.
    pub fn has_active_relationship(&self, a: &str, b: &str) -> bool {
        self.active_grants().any(|grant| {
            (grant.issuer_identity == a && grant.audience_identity == b)
                || (grant.issuer_identity == b && grant.audience_identity == a)
        })
    }

    pub fn grants(&self) -> impl Iterator<Item = &Grant> {
        self.grants.values()
    }

    pub fn revocations(&self) -> impl Iterator<Item = &Revocation> {
        self.revocations.values()
    }

    /// Verifies and accepts a relationship proposal from a public key
    /// already bound to the claimed proposer by Core's trusted identity
    /// layer.
    pub fn accept_relationship_proposal_verified(
        &mut self,
        proposal: RelationshipProposal,
        trusted_proposer_public_key_base64: &str,
    ) -> Result<(), String> {
        proposal.verify_signature(trusted_proposer_public_key_base64)?;
        self.accept_relationship_proposal(proposal)
    }

    /// Accepts a relationship proposal the Keep already verified.
    pub fn accept_relationship_proposal_trusted(
        &mut self,
        proposal: RelationshipProposal,
    ) -> Result<(), String> {
        self.accept_relationship_proposal(proposal)
    }

    fn accept_relationship_proposal(
        &mut self,
        proposal: RelationshipProposal,
    ) -> Result<(), String> {
        proposal.validate()?;
        if self.relationships.contains_key(&proposal.relationship_id) {
            return Err("Kin relationship ID already exists".to_string());
        }
        self.relationships.insert(
            proposal.relationship_id.clone(),
            RelationshipRecord {
                relationship_id: proposal.relationship_id.clone(),
                party_a_identity: proposal.proposer_identity.clone(),
                party_a_label: proposal.proposer_label.clone(),
                party_b_identity: proposal.recipient_identity.clone(),
                party_b_label: String::new(),
                created_at_unix: proposal.proposed_at_unix,
                state: RelationshipState::Proposed,
            },
        );
        self.relationship_proposals
            .insert(proposal.relationship_id.clone(), proposal);
        Ok(())
    }

    /// Verifies and accepts a relationship response from a public key
    /// already bound to the claimed responder by Core's trusted identity
    /// layer. Protocol v1 permits only the proposal's recipient to respond.
    pub fn accept_relationship_response_verified(
        &mut self,
        response: RelationshipResponse,
        trusted_responder_public_key_base64: &str,
    ) -> Result<(), String> {
        response.verify_signature(trusted_responder_public_key_base64)?;
        self.accept_relationship_response(response)
    }

    fn accept_relationship_response(
        &mut self,
        response: RelationshipResponse,
    ) -> Result<(), String> {
        response.validate()?;
        if self
            .relationship_responses
            .contains_key(&response.relationship_id)
        {
            return Err("Kin relationship has already been responded to".to_string());
        }
        let relationship = self
            .relationships
            .get_mut(&response.relationship_id)
            .ok_or_else(|| "Cannot respond to an unknown Kin relationship".to_string())?;
        if relationship.state != RelationshipState::Proposed {
            return Err("Kin relationship is not awaiting a response".to_string());
        }
        if relationship.party_b_identity != response.responder_identity {
            return Err(
                "Only the proposal's recipient may respond to a Kin relationship".to_string(),
            );
        }
        relationship.party_b_label = response.responder_label.clone();
        relationship.state = match response.decision {
            RelationshipDecision::Accepted => RelationshipState::Active,
            RelationshipDecision::Declined => RelationshipState::Declined,
        };
        self.relationship_responses
            .insert(response.relationship_id.clone(), response);
        Ok(())
    }

    /// Verifies and accepts a relationship ending from a public key already
    /// bound to the claimed identity by Core's trusted identity layer.
    /// Either party to an active relationship may end it unilaterally.
    pub fn accept_relationship_ending_verified(
        &mut self,
        ending: RelationshipEnding,
        trusted_ender_public_key_base64: &str,
    ) -> Result<(), String> {
        ending.verify_signature(trusted_ender_public_key_base64)?;
        self.accept_relationship_ending(ending)
    }

    fn accept_relationship_ending(&mut self, ending: RelationshipEnding) -> Result<(), String> {
        ending.validate()?;
        let relationship = self
            .relationships
            .get_mut(&ending.relationship_id)
            .ok_or_else(|| "Cannot end an unknown Kin relationship".to_string())?;
        if relationship.state != RelationshipState::Active {
            return Err("Kin relationship is not active".to_string());
        }
        if relationship.party_a_identity != ending.ended_by_identity
            && relationship.party_b_identity != ending.ended_by_identity
        {
            return Err("Only a party to a Kin relationship may end it".to_string());
        }
        relationship.state = RelationshipState::Ended;
        self.relationship_endings
            .insert(ending.relationship_id.clone(), ending);
        Ok(())
    }

    pub fn relationships(&self) -> impl Iterator<Item = &RelationshipRecord> {
        self.relationships.values()
    }
}

impl KinStore {
    pub fn load_from_path(path: PathBuf) -> Result<Self, String> {
        let ledger = if path.exists() {
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600))
                .map_err(|error| format!("Could not secure {}: {error}", path.display()))?;
            let bytes = crate::state_seal::read(&path)
                .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
            let snapshot: KinSnapshot = serde_json::from_slice(&bytes)
                .map_err(|error| format!("Invalid Kin store {}: {error}", path.display()))?;
            snapshot.into_ledger()?
        } else {
            KinLedger::default()
        };
        Ok(Self {
            path,
            ledger: Mutex::new(ledger),
        })
    }

    pub fn accept_grant_verified(
        &self,
        grant: Grant,
        trusted_issuer_public_key_base64: &str,
    ) -> Result<(), String> {
        let mut guard = self
            .ledger
            .lock()
            .map_err(|_| "Kin ledger lock failed".to_string())?;
        let mut updated = guard.clone();
        updated.accept_grant_verified(grant, trusted_issuer_public_key_base64)?;
        save_snapshot(&self.path, &updated)?;
        *guard = updated;
        Ok(())
    }

    pub fn accept_revocation_verified(
        &self,
        revocation: Revocation,
        trusted_revoker_public_key_base64: &str,
    ) -> Result<(), String> {
        let mut guard = self
            .ledger
            .lock()
            .map_err(|_| "Kin ledger lock failed".to_string())?;
        let mut updated = guard.clone();
        updated.accept_revocation_verified(revocation, trusted_revoker_public_key_base64)?;
        save_snapshot(&self.path, &updated)?;
        *guard = updated;
        Ok(())
    }

    /// Accepts a grant the Keep already verified at the transport boundary.
    /// Used by the [`EventDelivery`] adapter (H-05 Stage E).
    pub fn accept_grant_trusted(&self, grant: Grant) -> Result<(), String> {
        let mut guard = self
            .ledger
            .lock()
            .map_err(|_| "Kin ledger lock failed".to_string())?;
        let mut updated = guard.clone();
        updated.accept_grant_trusted(grant)?;
        save_snapshot(&self.path, &updated)?;
        *guard = updated;
        Ok(())
    }

    /// Accepts a revocation the Keep already verified at the transport boundary.
    pub fn accept_revocation_trusted(&self, revocation: Revocation) -> Result<(), String> {
        let mut guard = self
            .ledger
            .lock()
            .map_err(|_| "Kin ledger lock failed".to_string())?;
        let mut updated = guard.clone();
        updated.accept_revocation_trusted(revocation)?;
        save_snapshot(&self.path, &updated)?;
        *guard = updated;
        Ok(())
    }

    pub fn authorize(&self, request: &AuthorizationRequest<'_>) -> Result<Decision, String> {
        let guard = self
            .ledger
            .lock()
            .map_err(|_| "Kin ledger lock failed".to_string())?;
        Ok(guard.authorize(request))
    }

    pub fn grants(&self) -> Result<Vec<Grant>, String> {
        let guard = self
            .ledger
            .lock()
            .map_err(|_| "Kin ledger lock failed".to_string())?;
        Ok(guard.grants().cloned().collect())
    }

    pub fn revocations(&self) -> Result<Vec<Revocation>, String> {
        let guard = self
            .ledger
            .lock()
            .map_err(|_| "Kin ledger lock failed".to_string())?;
        Ok(guard.revocations().cloned().collect())
    }

    /// Returns `Ok(true)` when at least one non-revoked grant exists
    /// between the two named identities in either direction. Used by
    /// the COM key-lookup route to authorize lookups only for peers
    /// with whom the caller has an established Kin relationship.
    pub fn has_active_relationship(&self, a: &str, b: &str) -> Result<bool, String> {
        let guard = self
            .ledger
            .lock()
            .map_err(|_| "Kin ledger lock failed".to_string())?;
        Ok(guard.has_active_relationship(a, b))
    }

    pub fn accept_relationship_proposal_verified(
        &self,
        proposal: RelationshipProposal,
        trusted_proposer_public_key_base64: &str,
    ) -> Result<(), String> {
        let mut guard = self
            .ledger
            .lock()
            .map_err(|_| "Kin ledger lock failed".to_string())?;
        let mut updated = guard.clone();
        updated
            .accept_relationship_proposal_verified(proposal, trusted_proposer_public_key_base64)?;
        save_snapshot(&self.path, &updated)?;
        *guard = updated;
        Ok(())
    }

    /// Accepts a relationship proposal the Keep already verified.
    pub fn accept_relationship_proposal_trusted(
        &self,
        proposal: RelationshipProposal,
    ) -> Result<(), String> {
        let mut guard = self
            .ledger
            .lock()
            .map_err(|_| "Kin ledger lock failed".to_string())?;
        let mut updated = guard.clone();
        updated.accept_relationship_proposal_trusted(proposal)?;
        save_snapshot(&self.path, &updated)?;
        *guard = updated;
        Ok(())
    }

    pub fn accept_relationship_response_verified(
        &self,
        response: RelationshipResponse,
        trusted_responder_public_key_base64: &str,
    ) -> Result<(), String> {
        let mut guard = self
            .ledger
            .lock()
            .map_err(|_| "Kin ledger lock failed".to_string())?;
        let mut updated = guard.clone();
        updated
            .accept_relationship_response_verified(response, trusted_responder_public_key_base64)?;
        save_snapshot(&self.path, &updated)?;
        *guard = updated;
        Ok(())
    }

    pub fn accept_relationship_ending_verified(
        &self,
        ending: RelationshipEnding,
        trusted_ender_public_key_base64: &str,
    ) -> Result<(), String> {
        let mut guard = self
            .ledger
            .lock()
            .map_err(|_| "Kin ledger lock failed".to_string())?;
        let mut updated = guard.clone();
        updated.accept_relationship_ending_verified(ending, trusted_ender_public_key_base64)?;
        save_snapshot(&self.path, &updated)?;
        *guard = updated;
        Ok(())
    }

    pub fn relationships(&self) -> Result<Vec<RelationshipRecord>, String> {
        let guard = self
            .ledger
            .lock()
            .map_err(|_| "Kin ledger lock failed".to_string())?;
        Ok(guard.relationships().cloned().collect())
    }
}

impl KinSnapshot {
    fn from_ledger(ledger: &KinLedger) -> Self {
        Self {
            protocol_version: KIN_PROTOCOL_VERSION,
            grants: ledger.grants().cloned().collect(),
            revocations: ledger.revocations().cloned().collect(),
            relationship_proposals: ledger.relationship_proposals.values().cloned().collect(),
            relationship_responses: ledger.relationship_responses.values().cloned().collect(),
            relationship_endings: ledger.relationship_endings.values().cloned().collect(),
        }
    }

    fn into_ledger(self) -> Result<KinLedger, String> {
        if self.protocol_version != KIN_PROTOCOL_VERSION {
            return Err("Unsupported persisted Kin protocol version".to_string());
        }
        let mut ledger = KinLedger::default();
        for proposal in self.relationship_proposals {
            ledger.accept_relationship_proposal(proposal)?;
        }
        for response in self.relationship_responses {
            ledger.accept_relationship_response(response)?;
        }
        for ending in self.relationship_endings {
            ledger.accept_relationship_ending(ending)?;
        }
        for grant in self.grants {
            ledger.accept_grant(grant)?;
        }
        for revocation in self.revocations {
            ledger.accept_revocation(revocation)?;
        }
        Ok(ledger)
    }
}

fn save_snapshot(path: &Path, ledger: &KinLedger) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("Invalid Kin store path: {}", path.display()))?;
    fs::create_dir_all(parent)
        .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;
    let bytes = serde_json::to_vec_pretty(&KinSnapshot::from_ledger(ledger))
        .map_err(|error| format!("Could not serialize Kin store: {error}"))?;
    // The trailing newline goes inside the sealed box (sealed at rest, state_seal).
    let bytes = {
        let mut plain = bytes;
        plain.push(b'\n');
        crate::state_seal::seal_for(path, &plain)?
    };
    let temporary = path.with_extension("json.tmp");
    let mut file = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .mode(0o600)
        .open(&temporary)
        .map_err(|error| format!("Could not open {}: {error}", temporary.display()))?;
    file.write_all(&bytes)
        .and_then(|_| file.sync_all())
        .map_err(|error| format!("Could not write {}: {error}", temporary.display()))?;
    fs::rename(&temporary, path)
        .map_err(|error| format!("Could not replace {}: {error}", path.display()))?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
        .map_err(|error| format!("Could not secure {}: {error}", path.display()))
}

impl Grant {
    pub fn verify_signature(&self, trusted_issuer_public_key_base64: &str) -> Result<(), String> {
        verify_ed25519(
            &self.proof_bytes()?,
            &self.signature,
            trusted_issuer_public_key_base64,
            "Kin grant",
        )
    }
}

impl Revocation {
    pub fn verify_signature(&self, trusted_revoker_public_key_base64: &str) -> Result<(), String> {
        verify_ed25519(
            &self.proof_bytes()?,
            &self.signature,
            trusted_revoker_public_key_base64,
            "Kin revocation",
        )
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

pub(crate) fn frame(destination: &mut Vec<u8>, value: &[u8]) {
    destination.extend_from_slice(&(value.len() as u32).to_be_bytes());
    destination.extend_from_slice(value);
}

pub(crate) fn verify_ed25519(
    proof: &[u8],
    signature_base64: &str,
    public_key_base64: &str,
    event_name: &str,
) -> Result<(), String> {
    let public_key_data = STANDARD
        .decode(public_key_base64)
        .map_err(|error| format!("Invalid {event_name} public key encoding: {error}"))?;
    let public_key_bytes: [u8; 32] = public_key_data
        .try_into()
        .map_err(|_| format!("{event_name} public key must contain exactly 32 bytes"))?;
    let verifying_key = VerifyingKey::from_bytes(&public_key_bytes)
        .map_err(|error| format!("Invalid {event_name} public key: {error}"))?;
    let signature_data = STANDARD
        .decode(signature_base64)
        .map_err(|error| format!("Invalid {event_name} signature encoding: {error}"))?;
    let signature = Signature::from_slice(&signature_data)
        .map_err(|error| format!("Invalid {event_name} signature: {error}"))?;

    verifying_key
        .verify_strict(proof, &signature)
        .map_err(|_| format!("{event_name} signature verification failed"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    use std::os::unix::fs::PermissionsExt;
    use tempfile::tempdir;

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

    /// A ledger with an already-active relationship between
    /// maxwell.macksie.com and scarlett.macksie.com under the ID `grant()`
    /// hardcodes, so existing grant-focused tests don't have to establish
    /// one by hand.
    fn ledger_with_active_relationship() -> KinLedger {
        let mut ledger = KinLedger::default();
        ledger
            .accept_relationship_proposal(RelationshipProposal {
                protocol_version: KIN_PROTOCOL_VERSION,
                relationship_id: "relationship-maxwell-scarlett".to_string(),
                proposer_identity: "maxwell.macksie.com".to_string(),
                recipient_identity: "scarlett.macksie.com".to_string(),
                proposer_label: "parent".to_string(),
                proposed_at_unix: 10,
                signature: "test-only-signature".to_string(),
            })
            .expect("propose relationship");
        ledger
            .accept_relationship_response(RelationshipResponse {
                protocol_version: KIN_PROTOCOL_VERSION,
                relationship_id: "relationship-maxwell-scarlett".to_string(),
                responder_identity: "scarlett.macksie.com".to_string(),
                responder_label: "child".to_string(),
                decision: RelationshipDecision::Accepted,
                responded_at_unix: 20,
                signature: "test-only-signature".to_string(),
            })
            .expect("accept relationship");
        ledger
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

    fn sign_grant(mut grant: Grant, key: &SigningKey) -> Grant {
        grant.signature = STANDARD.encode(
            key.sign(&grant.proof_bytes().expect("grant proof"))
                .to_bytes(),
        );
        grant
    }

    fn sign_revocation(mut revocation: Revocation, key: &SigningKey) -> Revocation {
        revocation.signature = STANDARD.encode(
            key.sign(&revocation.proof_bytes().expect("revocation proof"))
                .to_bytes(),
        );
        revocation
    }

    #[test]
    fn exact_content_grant_allows_only_matching_capability() {
        let mut ledger = ledger_with_active_relationship();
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
        let mut ledger = ledger_with_active_relationship();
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
        let mut ledger = ledger_with_active_relationship();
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
        let mut ledger = ledger_with_active_relationship();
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
    fn verified_acceptance_rejects_tampering_and_wrong_keys() {
        let issuer = SigningKey::from_bytes(&[7; 32]);
        let stranger = SigningKey::from_bytes(&[8; 32]);
        let public_key = STANDARD.encode(issuer.verifying_key().to_bytes());
        let stranger_public_key = STANDARD.encode(stranger.verifying_key().to_bytes());

        let signed = sign_grant(grant(Capability::PicAlbumRead), &issuer);
        let mut ledger = ledger_with_active_relationship();
        ledger
            .accept_grant_verified(signed.clone(), &public_key)
            .expect("valid signed grant");

        let mut tampered = signed.clone();
        tampered.resource_id = "resource-different-album".to_string();
        let error = ledger_with_active_relationship()
            .accept_grant_verified(tampered, &public_key)
            .expect_err("tampered grant must fail");
        assert!(error.contains("signature verification failed"));

        let error = ledger_with_active_relationship()
            .accept_grant_verified(signed, &stranger_public_key)
            .expect_err("wrong trusted key must fail");
        assert!(error.contains("signature verification failed"));
    }

    #[test]
    fn verified_revocation_blocks_an_existing_verified_grant() {
        let issuer = SigningKey::from_bytes(&[7; 32]);
        let public_key = STANDARD.encode(issuer.verifying_key().to_bytes());
        let signed_grant = sign_grant(grant(Capability::PicAlbumRead), &issuer);
        let grant_id = signed_grant.grant_id.clone();
        let mut ledger = ledger_with_active_relationship();
        ledger
            .accept_grant_verified(signed_grant, &public_key)
            .expect("valid signed grant");

        let revocation = sign_revocation(
            Revocation {
                protocol_version: KIN_PROTOCOL_VERSION,
                revocation_id: "verified-revocation".to_string(),
                grant_id,
                revoked_by_identity: "maxwell.macksie.com".to_string(),
                revoked_at_unix: 300,
                signature: "replaced-by-signature".to_string(),
            },
            &issuer,
        );
        ledger
            .accept_revocation_verified(revocation, &public_key)
            .expect("valid signed revocation");

        assert_eq!(
            ledger.authorize(&request(Capability::PicAlbumRead)),
            Decision::Denied(Denial::Revoked)
        );
    }

    #[test]
    fn device_scope_and_time_bounds_are_enforced() {
        let mut ledger = ledger_with_active_relationship();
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
    fn capability_json_wire_names_match_v1_clients() {
        let cases = [
            (Capability::ComMessageSend, "\"ComMessageSend\""),
            (Capability::PicAlbumRead, "\"PicAlbumRead\""),
            (Capability::FilesResourceRead, "\"FilesResourceRead\""),
            (
                Capability::RecoveryGuardianParticipate,
                "\"RecoveryGuardianParticipate\"",
            ),
        ];
        for (capability, expected) in cases {
            assert_eq!(serde_json::to_string(&capability).unwrap(), expected);
            assert_eq!(
                serde_json::from_str::<Capability>(expected).unwrap(),
                capability
            );
        }
    }

    #[test]
    fn unevaluated_constraints_fail_closed() {
        let mut ledger = ledger_with_active_relationship();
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
        let mut ledger = ledger_with_active_relationship();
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

    #[test]
    fn verified_events_persist_and_reload_with_private_permissions() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("kin/events.json");
        let issuer = SigningKey::from_bytes(&[7; 32]);
        let recipient = SigningKey::from_bytes(&[9; 32]);
        let public_key = STANDARD.encode(issuer.verifying_key().to_bytes());
        let recipient_public_key = STANDARD.encode(recipient.verifying_key().to_bytes());
        let signed = sign_grant(grant(Capability::PicAlbumRead), &issuer);

        let store = KinStore::load_from_path(path.clone()).expect("empty Kin store");
        let mut proposal = RelationshipProposal {
            protocol_version: KIN_PROTOCOL_VERSION,
            relationship_id: "relationship-maxwell-scarlett".to_string(),
            proposer_identity: "maxwell.macksie.com".to_string(),
            recipient_identity: "scarlett.macksie.com".to_string(),
            proposer_label: "parent".to_string(),
            proposed_at_unix: 10,
            signature: "placeholder".to_string(),
        };
        proposal.signature = STANDARD.encode(
            issuer
                .sign(&proposal.proof_bytes().expect("proposal proof"))
                .to_bytes(),
        );
        store
            .accept_relationship_proposal_verified(proposal, &public_key)
            .expect("persist verified proposal");

        let mut response = RelationshipResponse {
            protocol_version: KIN_PROTOCOL_VERSION,
            relationship_id: "relationship-maxwell-scarlett".to_string(),
            responder_identity: "scarlett.macksie.com".to_string(),
            responder_label: "child".to_string(),
            decision: RelationshipDecision::Accepted,
            responded_at_unix: 20,
            signature: "placeholder".to_string(),
        };
        response.signature = STANDARD.encode(
            recipient
                .sign(&response.proof_bytes().expect("response proof"))
                .to_bytes(),
        );
        store
            .accept_relationship_response_verified(response, &recipient_public_key)
            .expect("persist verified response");

        store
            .accept_grant_verified(signed, &public_key)
            .expect("persist verified grant");
        assert_eq!(
            fs::metadata(&path)
                .expect("Kin metadata")
                .permissions()
                .mode()
                & 0o777,
            0o600
        );

        let reloaded = KinStore::load_from_path(path).expect("reloaded Kin store");
        assert!(matches!(
            reloaded
                .authorize(&request(Capability::PicAlbumRead))
                .expect("authorization"),
            Decision::Allowed { .. }
        ));
    }

    #[test]
    fn corrupt_persisted_kin_state_fails_loudly() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("kin.json");
        fs::write(&path, b"not-json").expect("write corrupt state");

        let error = KinStore::load_from_path(path)
            .err()
            .expect("corrupt state must fail");
        assert!(error.contains("Invalid Kin store"));
    }

    fn proposal(relationship_id: &str) -> RelationshipProposal {
        RelationshipProposal {
            protocol_version: KIN_PROTOCOL_VERSION,
            relationship_id: relationship_id.to_string(),
            proposer_identity: "maxwell.macksie.com".to_string(),
            recipient_identity: "scarlett.macksie.com".to_string(),
            proposer_label: "parent".to_string(),
            proposed_at_unix: 10,
            signature: "test-only-signature".to_string(),
        }
    }

    fn response(relationship_id: &str, decision: RelationshipDecision) -> RelationshipResponse {
        RelationshipResponse {
            protocol_version: KIN_PROTOCOL_VERSION,
            relationship_id: relationship_id.to_string(),
            responder_identity: "scarlett.macksie.com".to_string(),
            responder_label: "child".to_string(),
            decision,
            responded_at_unix: 20,
            signature: "test-only-signature".to_string(),
        }
    }

    #[test]
    fn relationship_must_be_active_before_a_grant_can_reference_it() {
        let mut ledger = KinLedger::default();

        let error = ledger
            .accept_grant(grant(Capability::PicAlbumRead))
            .expect_err("grant with no relationship at all must fail closed");
        assert!(error.contains("unknown relationship"));

        ledger
            .accept_relationship_proposal(proposal("relationship-maxwell-scarlett"))
            .expect("propose relationship");
        let error = ledger
            .accept_grant(grant(Capability::PicAlbumRead))
            .expect_err("grant referencing a merely-proposed relationship must fail closed");
        assert!(error.contains("not active"));

        ledger
            .accept_relationship_response(response(
                "relationship-maxwell-scarlett",
                RelationshipDecision::Declined,
            ))
            .expect("decline relationship");
        let error = ledger
            .accept_grant(grant(Capability::PicAlbumRead))
            .expect_err("grant referencing a declined relationship must fail closed");
        assert!(error.contains("not active"));
    }

    #[test]
    fn accepted_relationship_activates_and_allows_matching_grants() {
        let ledger = ledger_with_active_relationship();
        let record = ledger
            .relationships()
            .find(|record| record.relationship_id == "relationship-maxwell-scarlett")
            .expect("relationship record");
        assert_eq!(record.state, RelationshipState::Active);
        assert_eq!(record.party_a_identity, "maxwell.macksie.com");
        assert_eq!(record.party_b_identity, "scarlett.macksie.com");
    }

    #[test]
    fn only_the_proposals_recipient_may_respond() {
        let mut ledger = KinLedger::default();
        ledger
            .accept_relationship_proposal(proposal("relationship-maxwell-scarlett"))
            .expect("propose relationship");

        let mut impostor = response(
            "relationship-maxwell-scarlett",
            RelationshipDecision::Accepted,
        );
        impostor.responder_identity = "mallory.macksie.com".to_string();
        let error = ledger
            .accept_relationship_response(impostor)
            .expect_err("only the named recipient may respond");
        assert!(error.contains("recipient"));
    }

    #[test]
    fn a_relationship_cannot_be_responded_to_twice() {
        let mut ledger = KinLedger::default();
        ledger
            .accept_relationship_proposal(proposal("relationship-maxwell-scarlett"))
            .expect("propose relationship");
        ledger
            .accept_relationship_response(response(
                "relationship-maxwell-scarlett",
                RelationshipDecision::Accepted,
            ))
            .expect("first response");

        let error = ledger
            .accept_relationship_response(response(
                "relationship-maxwell-scarlett",
                RelationshipDecision::Declined,
            ))
            .expect_err("a second response must be rejected");
        assert!(error.contains("already been responded"));
    }

    #[test]
    fn ending_a_relationship_stops_new_grants_but_not_by_a_non_party() {
        let mut ledger = ledger_with_active_relationship();

        let error = ledger
            .accept_relationship_ending(RelationshipEnding {
                protocol_version: KIN_PROTOCOL_VERSION,
                relationship_id: "relationship-maxwell-scarlett".to_string(),
                ended_by_identity: "mallory.macksie.com".to_string(),
                ended_at_unix: 300,
                signature: "test-only-signature".to_string(),
            })
            .expect_err("a non-party must not be able to end the relationship");
        assert!(error.contains("party"));

        ledger
            .accept_relationship_ending(RelationshipEnding {
                protocol_version: KIN_PROTOCOL_VERSION,
                relationship_id: "relationship-maxwell-scarlett".to_string(),
                ended_by_identity: "scarlett.macksie.com".to_string(),
                ended_at_unix: 300,
                signature: "test-only-signature".to_string(),
            })
            .expect("either party may end the relationship");

        let error = ledger
            .accept_grant(grant(Capability::PicAlbumRead))
            .expect_err("a grant referencing an ended relationship must fail closed");
        assert!(error.contains("not active"));
    }

    #[test]
    fn self_grants_do_not_require_a_relationship() {
        let mut ledger = KinLedger::default();
        let mut own_device_grant = grant(Capability::PicAlbumRead);
        own_device_grant.audience_identity = own_device_grant.issuer_identity.clone();
        own_device_grant.relationship_id = "same-identity:maxwell.macksie.com".to_string();

        ledger
            .accept_grant(own_device_grant)
            .expect("a self-grant needs no relationship handshake");
    }

    #[test]
    fn relationship_proposal_and_response_proof_bytes_are_deterministic() {
        assert_eq!(
            proposal("relationship-maxwell-scarlett").proof_bytes(),
            proposal("relationship-maxwell-scarlett").proof_bytes()
        );
        let mut accepted = response(
            "relationship-maxwell-scarlett",
            RelationshipDecision::Accepted,
        );
        let mut declined = response(
            "relationship-maxwell-scarlett",
            RelationshipDecision::Declined,
        );
        accepted.signature = "x".to_string();
        declined.signature = "x".to_string();
        assert_ne!(
            accepted.proof_bytes().expect("accepted proof"),
            declined.proof_bytes().expect("declined proof"),
            "the decision itself must be part of what's signed"
        );
    }
}
