package com.macksie.app.papers

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.security.KeyPair
import java.security.KeyPairGenerator
import java.security.MessageDigest
import java.security.Signature
import java.security.spec.ECGenParameterSpec
import java.util.Base64

/**
 * The Papers wire, held to the W2 Core contract's exact
 * shapes (coordinator-proven 17/17 against the live Core):
 * the paper, the list, the granted marking, the grant /
 * revoke / edit bodies, the agreement, the sign — the device
 * signs the 32 raw bytes of the text hash, DER-encoded,
 * base64, beside the registered pubkey — and the verify
 * answer, carried into plain words.
 */
class PapersWireTest {

    /** A test device key: a real P-256 keypair, signing the
     *  way the device key signs — the raw hash bytes in, a DER
     *  sign out, base64 on the wire. Its pubkey is the base64
     *  SPKI string, the shape the app registered at activation. */
    private class TestSigner {
        val pair: KeyPair = KeyPairGenerator.getInstance("EC").run {
            initialize(ECGenParameterSpec("secp256r1"))
            generateKeyPair()
        }
        val pubkey: String = Base64.getEncoder().encodeToString(pair.public.encoded)

        fun sign(textHash: String): String {
            val bytes = PapersSigning.hashBytes(textHash)!!
            val signature = Signature.getInstance("SHA256withECDSA").run {
                initSign(pair.private)
                update(bytes)
                sign()
            }
            return Base64.getEncoder().encodeToString(signature)
        }
    }

    private val privateJson = """
        {"id":"p-1","owner":"knight","kind":"private","title":"The house papers",
         "text":"The deed rests in the blue folder.",
         "other":null,
         "grants":[{"member":"dame","granted_at":1796000000,"expires_at":1796864000}],
         "granted":false,"grant_expires_at":null,
         "signatures":[],"signed":false,"created_at":1796000000,
         "text_hash":"9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08"}
    """.trimIndent()

    private val grantedJson = """
        {"id":"p-2","owner":"dame","kind":"private","title":"The pharmacy card",
         "text":"Card number on file.",
         "other":null,"grants":null,
         "granted":true,"grant_expires_at":1796864000,
         "signatures":[],"signed":false,"created_at":1795900000,
         "text_hash":"2c26b46b68ffc68ff99b453c1d30413413422d706483bfa0f98a5e1fca7e58b"}
    """.trimIndent()

    private val agreementJson = """
        {"id":"p-3","owner":"knight","kind":"agreement","title":"The gate work",
         "text":"Knight will fix the gate. Dame will pay fifty dollars when it is done.",
         "other":"dame","grants":null,
         "granted":false,"grant_expires_at":null,
         "signatures":[{"signer":"knight","pubkey":"PUBKEY","signature":"SIGNATURE","signed_at":1796100000}],
         "signed":false,"created_at":1796050000,
         "text_hash":"fcde2b2edba56bf408601fb721fe9b5c338d10ee429ea04fae541b2c176ae9d8"}
    """.trimIndent()

    @Test
    fun privatePaperParsesTheContractShapeWithTheOwnersGrants() {
        val paper = PapersWire.parsePaper(JSONObject(privateJson))
        assertEquals("p-1", paper.id)
        assertEquals("knight", paper.owner)
        assertEquals("private", paper.kind)
        assertEquals("The house papers", paper.title)
        assertEquals("The deed rests in the blue folder.", paper.text)
        assertNull(paper.other)
        assertFalse(paper.granted)
        assertNull(paper.grantExpiresAt)
        assertEquals(1796000000L, paper.createdAt)
        assertTrue(paper.textHash.startsWith("9f86d081"))
        val grants = paper.grants
        assertNotNull(grants)
        assertEquals(1, grants!!.size)
        assertEquals("dame", grants[0].member)
        assertEquals(1796000000L, grants[0].grantedAt)
        assertEquals(1796864000L, grants[0].expiresAt)
    }

    @Test
    fun grantedPaperIsMarkedAndCarriesNoGrantList() {
        val paper = PapersWire.parsePaper(JSONObject(grantedJson))
        assertTrue(paper.granted)
        assertEquals(1796864000L, paper.grantExpiresAt)
        assertNull(paper.grants)
        assertEquals("dame", paper.owner)
        val words = PapersWords.grantedToMeWords(paper)
        assertTrue(words.startsWith("Shared with you by dame."))
    }

    @Test
    fun agreementParsesWithItsPartiesAndSignatures() {
        val paper = PapersWire.parsePaper(JSONObject(agreementJson))
        assertEquals("agreement", paper.kind)
        assertEquals("dame", paper.other)
        assertFalse(paper.signed)
        assertEquals(1, paper.signatures.size)
        assertEquals("knight", paper.signatures[0].signer)
        assertEquals(1796100000L, paper.signatures[0].signedAt)
        assertEquals(listOf("knight", "dame"), PapersWords.parties(paper))
        assertEquals("dame", PapersWords.otherParty(paper, "knight"))
        assertEquals("knight", PapersWords.otherParty(paper, "dame"))
        assertTrue(PapersWords.isParty(paper, "dame"))
        assertFalse(PapersWords.isParty(paper, "tiller"))
    }

    @Test
    fun paperListReadsThePapersFieldAndABareArray() {
        val wrapped = PapersWire.parsePaperList(
            JSONObject("""{"papers":[$privateJson,$agreementJson]}"""), null,
        )
        assertEquals(2, wrapped.size)
        assertEquals("private", wrapped[0].kind)
        assertEquals("agreement", wrapped[1].kind)
        val (root, bare) = PapersWire.splitRoot("""[$grantedJson]""")
        assertNull(root)
        assertEquals(1, PapersWire.parsePaperList(root, bare).size)
    }

    @Test
    fun paperAnswerReadsThePaperAloneOrNested() {
        val alone = PapersWire.parsePaperAnswer(JSONObject(privateJson))
        assertEquals("p-1", alone.id)
        val nested = PapersWire.parsePaperAnswer(JSONObject("""{"paper":$agreementJson}"""))
        assertEquals("The gate work", nested.title)
    }

    @Test
    fun createBodyCarriesTitleAndWords() {
        val body = PapersWire.buildCreateBody("The house papers", "The deed rests in the blue folder.")
        assertEquals("The house papers", body.getString("title"))
        assertEquals("The deed rests in the blue folder.", body.getString("text"))
        // An empty text is a real, empty paper: it rides too.
        val empty = PapersWire.buildCreateBody("A blank page", "")
        assertEquals("", empty.getString("text"))
    }

    @Test
    fun grantRevokeAndEditBodies() {
        val grant = PapersWire.buildGrantBody("dame", 10)
        assertEquals("dame", grant.getString("member"))
        assertEquals(10L, grant.getLong("days"))
        val revoke = PapersWire.buildRevokeBody("dame")
        assertEquals("dame", revoke.getString("member"))
        assertEquals(1, revoke.length())
        val edit = PapersWire.buildEditBody("The new words.")
        assertEquals("The new words.", edit.getString("text"))
        // The edit's words ride even when empty: an edit is the
        // words as they now stand.
        assertEquals("", PapersWire.buildEditBody("").getString("text"))
    }

    @Test
    fun agreementBodyCarriesTheOtherTheTitleAndTheWords() {
        val body = PapersWire.buildAgreementBody("dame", "The gate work", "Knight will fix the gate.")
        assertEquals("dame", body.getString("other"))
        assertEquals("The gate work", body.getString("title"))
        assertEquals("Knight will fix the gate.", body.getString("text"))
    }

    @Test
    fun hashBytesDecodesTheHexToThe32RawBytes() {
        val hex = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f"
        val bytes = PapersSigning.hashBytes(hex)
        assertNotNull(bytes)
        assertEquals(32, bytes!!.size)
        for (index in 0 until 32) {
            assertEquals(index.toByte(), bytes[index])
        }
        // The hash of the exact words, computed the plain way,
        // decodes to the digest itself.
        val text = "Knight will fix the gate."
        val digest = MessageDigest.getInstance("SHA-256").digest(text.toByteArray(Charsets.UTF_8))
        val spelled = digest.joinToString("") { "%02x".format(it) }
        assertTrue(digest.contentEquals(PapersSigning.hashBytes(spelled)))
        // Not a hash: no bytes.
        assertNull(PapersSigning.hashBytes("too short"))
        assertNull(PapersSigning.hashBytes("z".repeat(64)))
        assertNull(PapersSigning.hashBytes(""))
    }

    @Test
    fun signBodyCarriesTheRegisteredPubkeyAndADerSignOverTheRawHashBytes() {
        val signer = TestSigner()
        val text = "Knight will fix the gate. Dame will pay fifty dollars when it is done."
        val digest = MessageDigest.getInstance("SHA-256").digest(text.toByteArray(Charsets.UTF_8))
        val textHash = digest.joinToString("") { "%02x".format(it) }

        val body = PapersWire.buildSignBody(signer.pubkey, signer.sign(textHash))
        assertEquals(signer.pubkey, body.getString("pubkey"))

        val der = Base64.getDecoder().decode(body.getString("signature"))
        // DER: an ASN.1 SEQUENCE stands first.
        assertEquals(0x30.toByte(), der[0])

        // The sign reads true over the 32 raw hash bytes…
        val overRaw = Signature.getInstance("SHA256withECDSA").run {
            initVerify(signer.pair.public)
            update(digest)
            verify(der)
        }
        assertTrue(overRaw)
        // …and NOT over the hex spelling of the hash: the bytes
        // signed are the hash itself, never its letters.
        val overHex = Signature.getInstance("SHA256withECDSA").run {
            initVerify(signer.pair.public)
            update(textHash.toByteArray(Charsets.UTF_8))
            verify(der)
        }
        assertFalse(overHex)
    }

    @Test
    fun verifyAnswerParsesAndSpeaksPlainly() {
        val answer = PapersWire.parseVerify(
            JSONObject(
                """{"text_hash":"fcde2b2e","hash_matches":true,
                    "signatures":[{"signer":"knight","signed_at":1796100000,"verifies":true},
                                  {"signer":"dame","signed_at":1796200000,"verifies":true}]}""",
            ),
        )
        assertEquals("fcde2b2e", answer.textHash)
        assertTrue(answer.hashMatches)
        assertEquals(2, answer.signatures.size)
        assertEquals("dame", answer.signatures[1].signer)
        assertTrue(answer.signatures[1].verifies)
        assertEquals(
            listOf("The words match the hash. Both signs are true."),
            PapersWords.verifyWords(answer),
        )

        val broken = PapersWire.parseVerify(
            JSONObject(
                """{"text_hash":"fcde2b2e","hash_matches":false,
                    "signatures":[{"signer":"knight","signed_at":1796100000,"verifies":false}]}""",
            ),
        )
        val lines = PapersWords.verifyWords(broken)
        assertTrue(lines[0].startsWith("The words do not match the hash."))
        assertEquals("The sign of knight does not read true.", lines[1])
    }

    @Test
    fun signingStateStandsInPlainWords() {
        val unsigned = PapersWire.parsePaper(
            JSONObject(agreementJson).put("signatures", org.json.JSONArray()),
        )
        assertEquals(
            "Waiting for both signs. No one has signed yet.",
            PapersWords.signingWords(unsigned),
        )
        val one = PapersWire.parsePaper(JSONObject(agreementJson))
        assertEquals(
            "Signed by knight. Waiting for dame to sign.",
            PapersWords.signingWords(one),
        )
        assertEquals(
            "dame has not signed yet.",
            PapersWords.partyStandingWords(one, "dame"),
        )
        assertTrue(PapersWords.partyStandingWords(one, "knight").startsWith("knight signed on "))
        val both = PapersWire.parsePaper(
            JSONObject(agreementJson)
                .put("signed", true)
                .put(
                    "signatures",
                    org.json.JSONArray()
                        .put(JSONObject("""{"signer":"knight","pubkey":"K","signature":"S","signed_at":1796100000}"""))
                        .put(JSONObject("""{"signer":"dame","pubkey":"K","signature":"S","signed_at":1796200000}""")),
                ),
        )
        assertTrue(both.signed)
        assertEquals("Signed by both.", PapersWords.signingWords(both))
    }

    @Test
    fun grantSentenceNamesTheMemberAndTheDays() {
        assertEquals(
            "dame can read this paper for 10 days.",
            PapersWords.grantSentence("dame", 10),
        )
        assertEquals(
            "dame can read this paper for 1 day.",
            PapersWords.grantSentence("dame", 1),
        )
        val grant = PaperGrant("dame", 1796000000L, 1796864000L)
        assertTrue(
            PapersWords.grantStandingWords(grant).startsWith("dame can read this paper until "),
        )
    }

    @Test
    fun familySentenceIsTheCoresVerbatim() {
        assertEquals(
            "A family member cannot use the Papers. The family version has no Papers.",
            PapersWords.FAMILY_SENTENCE,
        )
    }

    @Test
    fun honestyLineStandsPlain() {
        assertTrue(PapersWords.HONESTY.contains("who signed these exact words, and when"))
        assertTrue(PapersWords.HONESTY.contains("not this app"))
        assertEquals(
            "These words cannot change. Both of you sign the same words.",
            PapersWords.FIXED_WORDS,
        )
    }
}
