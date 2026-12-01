package com.macksie.app.meet

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.Base64

/** Meet's pure logic (item (c) §2d): the ladder read from a
 *  thread payload in meet.js's exact shape, pass expiry, and the
 *  shelf filter. */
class MeetLogicTest {

    private fun threadView(
        mine: Int = 0,
        theirs: Int = 0,
        clear: Boolean = false,
        videoMine: Boolean = false,
        videoTheirs: Boolean = false,
        videoOpen: Boolean = false,
        videoCalls: Int = 0,
        namesMine: Boolean = false,
        namesOpen: Boolean = false,
        revealedName: String? = null,
        partnerMember: Boolean = true,
        sealed: Boolean = false,
    ): MeetThreadView = MeetWire.parseThreadView(
        JSONObject(
            """
            {"id":"t-1","sealed":$sealed,
             "partner":{"name":"ᚦ","member":$partnerMember,"symbols":["✶","☾","☼"],
                        "photoUrl":"/api/v1/meet/photo?id=p-1","photoBlurred":${!clear},
                        "revealedName":${revealedName?.let { "\"$it\"" } ?: "null"}},
             "counts":{"mine":$mine,"theirs":$theirs,"unblurAt":33},
             "photoClear":$clear,
             "video":{"mine":$videoMine,"theirs":$videoTheirs,"open":$videoOpen},
             "videoCalls":$videoCalls,"videoNote":null,
             "names":{"mine":$namesMine,"theirs":false,"open":$namesOpen}}
            """.trimIndent()
        )
    )

    @Test
    fun rung2CountsDownEachWay() {
        val ladder = MeetLadder.read(threadView(mine = 30, theirs = 33), bothMembers = true)
        assertFalse(ladder.rung2Clear)
        assertEquals(3, ladder.toClearMine)
        assertEquals(0, ladder.toClearTheirs)
        assertFalse(ladder.showVideoButtons)
    }

    @Test
    fun rung3ButtonsStandOnlyWhenClear() {
        val ladder = MeetLadder.read(
            threadView(mine = 33, theirs = 33, clear = true, videoMine = true),
            bothMembers = true,
        )
        assertTrue(ladder.rung2Clear)
        assertTrue(ladder.showVideoButtons)
        assertTrue(ladder.myVideoYes)
        assertFalse(ladder.rung3Open)
        assertFalse(ladder.showCallButton)
    }

    @Test
    fun callButtonNeedsTwoYesesAndTwoMembers() {
        val open = threadView(mine = 33, theirs = 33, clear = true, videoMine = true, videoTheirs = true, videoOpen = true)
        assertTrue(MeetLadder.read(open, bothMembers = true).showCallButton)
        assertFalse(MeetLadder.read(open, bothMembers = false).showCallButton)
        val sealed = threadView(mine = 33, theirs = 33, clear = true, videoMine = true, videoTheirs = true, videoOpen = true, sealed = true)
        assertFalse(MeetLadder.read(sealed, bothMembers = true).showCallButton)
    }

    @Test
    fun rung4OpensAtThreeCallsAndRevealIsOneWay() {
        val before = MeetLadder.read(threadView(videoCalls = 2), bothMembers = true)
        assertFalse(before.rung4Open)
        assertFalse(before.showRevealButton)
        val at = MeetLadder.read(threadView(videoCalls = 3), bothMembers = true)
        assertTrue(at.rung4Open)
        assertTrue(at.showRevealButton)
        val already = MeetLadder.read(threadView(videoCalls = 3, namesMine = true), bothMembers = true)
        assertFalse(already.showRevealButton)
    }

    @Test
    fun revealedNameRidesThePartner() {
        val ladder = MeetLadder.read(threadView(revealedName = "dame"), bothMembers = true)
        assertEquals("dame", ladder.partnerName)
        assertNull(MeetLadder.read(threadView(), bothMembers = true).partnerName)
    }

    @Test
    fun passExpiryReadsThePayload() {
        val payload = """{"v":1,"member":"knight","bond":null,"iat":1000,"exp":1900}"""
        val pass = "mkp1." + Base64.getUrlEncoder().withoutPadding()
            .encodeToString(payload.toByteArray(Charsets.UTF_8)) + ".seal"
        assertEquals(1900L, MeetPass.expiryUnix(pass))
        assertEquals("knight", MeetPass.memberName(pass))
        assertFalse(MeetPass.needsRefresh(pass, nowUnix = 1000))
        assertTrue(MeetPass.needsRefresh(pass, nowUnix = 1850)) // inside the 60s skew
        assertTrue(MeetPass.needsRefresh(pass, nowUnix = 2000)) // expired
        assertTrue(MeetPass.needsRefresh(null, nowUnix = 1000))
        assertTrue(MeetPass.needsRefresh("not-a-pass", nowUnix = 1000))
        assertNull(MeetPass.expiryUnix("mkp1.!!!.seal"))
    }

    @Test
    fun shelfFilterKeepsOnlyOwnMode() {
        val cards = listOf(
            MeetCard("a", "ᚦ", true, listOf("✶"), null, "courting", null),
            MeetCard("b", "ᚦ", false, listOf("☾"), null, "kindred", null),
            MeetCard("c", "ᚦ", true, listOf("☼"), null, "courting", MeetBondBadge("dame", "betrothed")),
        )
        assertEquals(listOf("a", "c"), MeetLadder.cardsForShelf(cards, "courting").map { it.profileId })
        assertEquals(listOf("b"), MeetLadder.cardsForShelf(cards, "kindred").map { it.profileId })
        assertEquals("BETROTHED ❂ dame", cards[2].bond!!.words())
    }

    @Test
    fun stateParsesModeSignsAndBadge() {
        val state = MeetWire.parseState(
            JSONObject(
                """{"ok":true,"entered":true,"kind":"member",""" +
                    """"profile":{"symbols":["✶","☾","☼"],"photoId":"p-1","hidden":false,""" +
                    """"mode":"kindred","bond":{"with":"dame","state":"courting"}},"signs":["✶","☾"]}"""
            )
        )
        assertTrue(state.entered)
        assertEquals("kindred", state.profile?.mode)
        assertEquals("COURTING dame", state.profile?.bond?.words())
        assertEquals(listOf("✶", "☾"), state.signs)
    }
}
