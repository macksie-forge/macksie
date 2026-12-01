package com.macksie.app.bond

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** GET /bond's parser against the Core's exact standing shape
 *  (core/src/accounts.rs BondStanding). */
class BondWireTest {

    @Test
    fun emptyStandingParses() {
        val standing = BondWire.parseStanding(
            JSONObject("""{"bond":null,"ask_out":null,"ask_in":null,"standing_proposal":null,"proposals":[],"ask_cooldowns":[],"proposal_cooldown_until":null}""")
        )
        assertNull(standing.bond)
        assertNull(standing.askIn)
        assertFalse(standing.canPropose)
        assertNull(standing.cooldownWords(1_700_000_000))
    }

    @Test
    fun bondedStandingWithAsksAndProposal() {
        val standing = BondWire.parseStanding(
            JSONObject(
                """{"bond":{"with":"dame","state":"courting"},
                   "ask_out":null,
                   "ask_in":{"with":"third","at":100,"expires_at":2851300},
                   "standing_proposal":{"id":"p-1","from":"dame","stone":"✿","letter":"Will you?","at":200,"state":"standing"},
                   "proposals":[{"id":"p-1","from":"dame","stone":"✿","letter":"Will you?","at":200,"state":"standing"}],
                   "ask_cooldowns":[{"with":"fourth","until":300}],
                   "proposal_cooldown_until":null}""".trimIndent()
            )
        )
        assertEquals("dame", standing.bond?.with)
        assertEquals("COURTING dame", standing.bond?.badgeWords())
        assertEquals("third", standing.askIn?.with)
        assertEquals(2_851_300L, standing.askIn?.expiresAt)
        assertEquals("p-1", standing.proposalById("p-1")?.id)
        assertNull(standing.proposalById("p-1")?.answeredWords())
        assertFalse(standing.canPropose) // a proposal already stands
        assertEquals("fourth", standing.askCooldowns.single().with)
    }

    @Test
    fun answeredProposalsSpeakTheirWords() {
        fun record(state: String) = BondWire.parseProposal(
            JSONObject("""{"id":"p","from":"knight","stone":"❂","at":1,"state":"$state","answered_at":2}""")
        )
        assertEquals("THE RING WAS TAKEN", record("yes").answeredWords())
        assertEquals("THE RING WAS NOT TAKEN", record("no").answeredWords())
        assertEquals("THE RING WAS WITHDRAWN", record("withdrawn").answeredWords())
        assertNull(record("standing").answeredWords())
    }

    @Test
    fun betrothedCannotProposeAndCooldownSpeaks() {
        val standing = BondWire.parseStanding(
            JSONObject(
                """{"bond":{"with":"dame","state":"betrothed"},"ask_out":null,"ask_in":null,
                   "standing_proposal":null,"proposals":[],"ask_cooldowns":[],
                   "proposal_cooldown_until":1700172800}""".trimIndent()
            )
        )
        assertTrue(standing.bond!!.betrothed)
        assertEquals("BETROTHED ❂ dame", standing.bond?.badgeWords())
        assertFalse(standing.canPropose)
        assertEquals("A new proposal waits — 2 days yet.", standing.cooldownWords(1_700_000_000))
        assertNull(standing.cooldownWords(1_700_200_000))
    }
}
