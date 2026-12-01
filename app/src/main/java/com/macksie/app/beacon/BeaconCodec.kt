package com.macksie.app.beacon

import java.util.Base64

/**
 * A mesh (Beacon) announcement, as core/src/mesh.rs defines it: a
 * signed JSON datagram broadcast over UDP on the local subnet so two
 * Macksie nodes can find each other with no Directory and no internet.
 *
 * The wire shape is serde_json's serialization of the Core's
 * `MeshAnnouncement` struct, fields in declaration order:
 * protocol_version, identity, device_id, public_key,
 * exchange_public_key, http_port, relay_port, tls_certificate_sha256,
 * announced_at_unix, signature. Keys and the signature are
 * base64-standard; the signature is Ed25519 over the exact serde_json
 * bytes of a version-shaped "proof" object (see [proofBytes]).
 *
 * This codec mirrors the Core's `verify()` rule for rule — the version
 * and fingerprint combinations it accepts, the fingerprint shape, the
 * 32-byte key and 64-byte signature demands — so a packet the phone
 * accepts is a packet the Core accepts, and the phone's own
 * announcements are built to pass the Core's verification.
 */
data class MeshAnnouncement(
    val protocolVersion: Int,
    val identity: String,
    val deviceId: String,
    /** Base64-standard Ed25519 verifying key (32 bytes). */
    val publicKey: String,
    /** Base64-standard X25519 public key (32 bytes). */
    val exchangePublicKey: String,
    val httpPort: Int,
    /** 0 when a v1/v2 packet leaves it at the serde default. */
    val relayPort: Int,
    /** 64 lowercase hex chars, or null. Required by v2, optional in v3, forbidden in v1. */
    val tlsCertificateSha256: String?,
    val announcedAtUnix: Long,
    /** Base64-standard Ed25519 signature (64 bytes) over [proofBytes]. */
    val signature: String,
)

/** The raw key material an announcement is signed and keyed with. */
class BeaconIdentityKeys(
    /** 32-byte Ed25519 seed. */
    val signingSeed: ByteArray,
    /** 32-byte X25519 private key. */
    val exchangePrivate: ByteArray,
) {
    fun publicKeyBase64(): String =
        Base64.getEncoder().encodeToString(Ed25519.publicKey(signingSeed))

    fun exchangePublicKeyBase64(): String =
        Base64.getEncoder().encodeToString(X25519.publicKey(exchangePrivate))
}

object BeaconCodec {

    /** UDP port for presence announcements (core/src/mesh.rs MESH_ANNOUNCE_PORT). */
    const val ANNOUNCE_PORT: Int = 47331

    /** UDP port for envelope relay; advertised in v3 announcements. */
    const val RELAY_PORT: Int = 47332

    /** Datagrams larger than this are dropped, as the Core drops them. */
    const val MAX_ANNOUNCEMENT_BYTES: Int = 2048

    /** The broadcast address every Core announces to by default. */
    const val ANNOUNCE_ADDRESS: String = "255.255.255.255"

    private val base64Encoder: Base64.Encoder = Base64.getEncoder()
    private val base64Decoder: Base64.Decoder = Base64.getDecoder()

    /** Serializes an announcement exactly as serde_json serializes the Core's struct. */
    fun encode(announcement: MeshAnnouncement): ByteArray {
        val out = StringBuilder()
        out.append('{')
        out.append("\"protocol_version\":").append(announcement.protocolVersion)
        out.append(",\"identity\":\"").append(escapeJsonString(announcement.identity)).append('"')
        out.append(",\"device_id\":\"").append(escapeJsonString(announcement.deviceId)).append('"')
        out.append(",\"public_key\":\"").append(escapeJsonString(announcement.publicKey)).append('"')
        out.append(",\"exchange_public_key\":\"")
            .append(escapeJsonString(announcement.exchangePublicKey)).append('"')
        out.append(",\"http_port\":").append(announcement.httpPort)
        out.append(",\"relay_port\":").append(announcement.relayPort)
        out.append(",\"tls_certificate_sha256\":")
        val fingerprint = announcement.tlsCertificateSha256
        if (fingerprint == null) {
            out.append("null")
        } else {
            out.append('"').append(escapeJsonString(fingerprint)).append('"')
        }
        out.append(",\"announced_at_unix\":").append(announcement.announcedAtUnix)
        out.append(",\"signature\":\"").append(escapeJsonString(announcement.signature)).append('"')
        out.append('}')
        return out.toString().toByteArray(Charsets.UTF_8)
    }

    /**
     * Parses a datagram the way serde does: the non-defaulted fields
     * must be present and correctly typed (with u8/u16/u64 ranges),
     * relay_port and tls_certificate_sha256 fall back to their serde
     * defaults (0 / null), and unknown fields are ignored. Null on any
     * malformation — the Core drops such datagrams the same way.
     */
    fun decode(datagram: ByteArray): MeshAnnouncement? {
        if (datagram.size > MAX_ANNOUNCEMENT_BYTES) return null
        val fields = parseJson(String(datagram, Charsets.UTF_8)).asObject() ?: return null
        val protocolVersion = fields["protocol_version"].asUnsigned(0L..255L) ?: return null
        val identity = fields["identity"].asString() ?: return null
        val deviceId = fields["device_id"].asString() ?: return null
        val publicKey = fields["public_key"].asString() ?: return null
        val exchangePublicKey = fields["exchange_public_key"].asString() ?: return null
        val httpPort = fields["http_port"].asUnsigned(0L..65535L) ?: return null
        val relayPort = when (val relay = fields["relay_port"]) {
            null -> 0L
            else -> relay.asUnsigned(0L..65535L) ?: return null
        }
        val fingerprint = when (val tls = fields["tls_certificate_sha256"]) {
            null, JsonValue.Null -> null
            is JsonValue.Str -> tls.value
            else -> return null
        }
        val announcedAt = fields["announced_at_unix"].asUnsigned(0L..Long.MAX_VALUE) ?: return null
        val signature = fields["signature"].asString() ?: return null
        return MeshAnnouncement(
            protocolVersion = protocolVersion.toInt(),
            identity = identity,
            deviceId = deviceId,
            publicKey = publicKey,
            exchangePublicKey = exchangePublicKey,
            httpPort = httpPort.toInt(),
            relayPort = relayPort.toInt(),
            tlsCertificateSha256 = fingerprint,
            announcedAtUnix = announcedAt,
            signature = signature,
        )
    }

    private fun validFingerprint(value: String): Boolean =
        value.length == 64 && value.all { it in '0'..'9' || it in 'a'..'f' }

    /**
     * The Core's structural checks, in the Core's own words: null when
     * the announcement is well-formed, otherwise the reason `verify()`
     * in mesh.rs would refuse it (before the signature is even checked).
     */
    fun validate(announcement: MeshAnnouncement): String? {
        if (announcement.protocolVersion !in 1..3) {
            return "Unsupported mesh protocol version"
        }
        val fingerprint = announcement.tlsCertificateSha256
        when {
            announcement.protocolVersion == 1 && fingerprint == null -> Unit
            announcement.protocolVersion == 2 && fingerprint != null && validFingerprint(fingerprint) -> Unit
            announcement.protocolVersion == 3 && announcement.relayPort != 0 &&
                (fingerprint == null || validFingerprint(fingerprint)) -> Unit
            announcement.protocolVersion == 3 ->
                return "Invalid Beacon v3 relay port or TLS fingerprint"
            announcement.protocolVersion == 2 && fingerprint != null ->
                return "Invalid mesh TLS certificate fingerprint"
            else -> return "Mesh TLS fingerprint/version combination is invalid"
        }
        val publicKeyBytes = try {
            base64Decoder.decode(announcement.publicKey)
        } catch (error: IllegalArgumentException) {
            return "Invalid mesh peer public key encoding: ${error.message}"
        }
        if (publicKeyBytes.size != 32) return "Mesh peer public key must contain 32 bytes"
        val signatureBytes = try {
            base64Decoder.decode(announcement.signature)
        } catch (error: IllegalArgumentException) {
            return "Invalid mesh announcement signature encoding: ${error.message}"
        }
        if (signatureBytes.size != 64) return "Invalid mesh announcement signature"
        return null
    }

    /**
     * The exact bytes the signature covers: serde_json's serialization
     * of the version-shaped proof struct. Field order is part of the
     * format — v1 has no relay or fingerprint, v2 adds the fingerprint,
     * v3 adds both relay port and the (nullable) fingerprint.
     * Null when the version/fingerprint combination has no proof.
     */
    fun proofBytes(announcement: MeshAnnouncement): ByteArray? {
        val out = StringBuilder()
        out.append('{')
        out.append("\"protocol_version\":").append(announcement.protocolVersion)
        out.append(",\"identity\":\"").append(escapeJsonString(announcement.identity)).append('"')
        out.append(",\"device_id\":\"").append(escapeJsonString(announcement.deviceId)).append('"')
        out.append(",\"public_key\":\"").append(escapeJsonString(announcement.publicKey)).append('"')
        out.append(",\"exchange_public_key\":\"")
            .append(escapeJsonString(announcement.exchangePublicKey)).append('"')
        out.append(",\"http_port\":").append(announcement.httpPort)
        val fingerprint = announcement.tlsCertificateSha256
        when {
            announcement.protocolVersion == 1 && fingerprint == null -> Unit
            announcement.protocolVersion == 2 && fingerprint != null -> {
                out.append(",\"tls_certificate_sha256\":\"")
                    .append(escapeJsonString(fingerprint)).append('"')
            }
            announcement.protocolVersion == 3 -> {
                out.append(",\"relay_port\":").append(announcement.relayPort)
                out.append(",\"tls_certificate_sha256\":")
                if (fingerprint == null) {
                    out.append("null")
                } else {
                    out.append('"').append(escapeJsonString(fingerprint)).append('"')
                }
            }
            else -> return null
        }
        out.append(",\"announced_at_unix\":").append(announcement.announcedAtUnix)
        out.append('}')
        return out.toString().toByteArray(Charsets.UTF_8)
    }

    /** Full verification, the Core's `verify()` end to end. */
    fun verify(announcement: MeshAnnouncement): Boolean {
        if (validate(announcement) != null) return false
        val proof = proofBytes(announcement) ?: return false
        val publicKey = base64Decoder.decode(announcement.publicKey)
        val signature = base64Decoder.decode(announcement.signature)
        return Ed25519.verify(publicKey, proof, signature)
    }

    /**
     * Builds and signs a v3 announcement — the version every current
     * Core sends. [httpPort] is 0 for the phone: it announces presence,
     * not an HTTP server (the Core reads a peer's address from the
     * sender IP and this port; 0 keeps the claim honest until the
     * phone ever serves).
     */
    fun buildAnnouncement(
        identity: String,
        deviceId: String,
        httpPort: Int,
        relayPort: Int,
        tlsCertificateSha256: String?,
        keys: BeaconIdentityKeys,
        announcedAtUnix: Long,
    ): MeshAnnouncement {
        val unsigned = MeshAnnouncement(
            protocolVersion = 3,
            identity = identity,
            deviceId = deviceId,
            publicKey = keys.publicKeyBase64(),
            exchangePublicKey = keys.exchangePublicKeyBase64(),
            httpPort = httpPort,
            relayPort = relayPort,
            tlsCertificateSha256 = tlsCertificateSha256,
            announcedAtUnix = announcedAtUnix,
            signature = "",
        )
        val proof = proofBytes(unsigned) ?: error("v3 announcement must have a proof")
        val signature = Ed25519.sign(keys.signingSeed, proof)
        return unsigned.copy(signature = base64Encoder.encodeToString(signature))
    }
}
