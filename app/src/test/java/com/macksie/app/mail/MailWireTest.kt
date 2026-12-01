package com.macksie.app.mail

import com.macksie.app.familymode.FamilyMode
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The mail wire, against the Core's own answer bodies: the list
 * and read shapes of core/src/routes/mail.rs (the tied list
 * fixture in the road's shape; the untied list, the read-by-
 * number refusal, the not-set refusal, and the family contact
 * refusals captured whole from a lab Core in the mail lane's
 * harness run — lab accounts only), the send body the road
 * takes, the Core's sentences pinned whole, and the stand-in's
 * send-to-Sent round trip.
 */
class MailWireTest {

    @Test fun listParsesSummariesAddressAndFolder() {
        val inbox = MailWire.parseInbox(JSONObject(
            """{"member":"labmaila","address":"labmaila@macksie.com","mail_set":true,"folder":"INBOX",
              "letters":[
                {"uid":2,"from":"Dame <dame@macksie.com>","subject":"The road is open","date_unix":1795867200,"seen":false,"has_attachment":false},
                {"uid":1,"from":"Dame <dame@macksie.com>","subject":"A first letter, testing the road.","date_unix":1795000000,"seen":true,"has_attachment":true}
              ]}"""
        ))
        assertTrue(inbox.mailSet)
        assertEquals("labmaila@macksie.com", inbox.address)
        assertEquals("INBOX", inbox.folder)
        assertEquals(2, inbox.letters.size)
        assertEquals(2L, inbox.letters[0].uid)
        assertEquals("Dame <dame@macksie.com>", inbox.letters[0].from)
        assertEquals("The road is open", inbox.letters[0].subject)
        assertEquals(1795867200L, inbox.letters[0].dateUnix)
        assertFalse(inbox.letters[0].seen)
        assertTrue(inbox.letters[1].seen)
        assertTrue(inbox.letters[1].hasAttachment)
    }

    @Test fun listUntiedIsHonestEmpty() {
        // The lab Core's actual answer for a member with no mail
        // tied: mail_set false, no address, no folder, no letters.
        val inbox = MailWire.parseInbox(JSONObject(
            """{"letters":[],"mail_set":false,"member":"labmaila"}"""
        ))
        assertFalse(inbox.mailSet)
        assertNull(inbox.address)
        assertEquals("INBOX", inbox.folder)
        assertTrue(inbox.letters.isEmpty())
    }

    @Test fun readParsesTheWholeLetter() {
        val letter = MailWire.parseLetter(JSONObject(
            """{"member":"labmaila","uid":2,"from":"Dame <dame@macksie.com>","to":"labmaila@macksie.com",
              "subject":"The road is open","date_unix":1795867200,
              "text":"Good morrow.\n\nThe road is open.","from_html":false}"""
        ))
        assertEquals(2L, letter.uid)
        assertEquals("Dame <dame@macksie.com>", letter.from)
        assertEquals("labmaila@macksie.com", letter.to)
        assertEquals("The road is open", letter.subject)
        assertEquals("Good morrow.\n\nThe road is open.", letter.text)
        assertFalse(letter.fromHtml)
    }

    @Test fun sendBodyCarriesToSubjectAndBody() {
        val body = MailWire.buildSendBody("dame@macksie.com", "The road is open", "Good morrow.")
        assertEquals("dame@macksie.com", body.getString("to"))
        assertEquals("The road is open", body.getString("subject"))
        assertEquals("Good morrow.", body.getString("body"))
    }

    @Test fun readStateSpeaksInPlainWords() {
        assertEquals("Not yet read", MailWire.readStateWords(seen = false))
        assertEquals("Read", MailWire.readStateWords(seen = true))
    }

    @Test fun replyHelpersTakeTheAddressAndPrefixOnce() {
        assertEquals("dame@macksie.com", MailWire.replyAddress("Dame <dame@macksie.com>"))
        assertEquals("dame@macksie.com", MailWire.replyAddress("dame@macksie.com"))
        assertEquals("Re: The road is open", MailWire.replySubject("The road is open"))
        assertEquals("Re: The road is open", MailWire.replySubject("Re: The road is open"))
        assertEquals("Re: your letter", MailWire.replySubject(""))
    }

    @Test fun theSentencesAreTheCoresOwn() {
        // Captured from a lab Core (mail lane harness): the
        // not-set refusal stands behind both the read and the
        // allowed send of an untied member, and the contact
        // refusal behind a kid's outside letter and an unrelated
        // grown-up's letter to a kid — spoken whole, as here.
        assertEquals("Mail is not set for this member.", MailWords.UNSET)
        assertEquals("There is no road between you two in the family version.", MailWords.CONTACT)
        assertEquals(
            "Your account stands frozen under a Hunt case. You may read, and you may appeal — but you may not speak until the Table has reviewed it.",
            MailWords.FROZEN,
        )
        assertEquals("A letter is read by its number.", MailWords.READ_BY_NUMBER)
        assertEquals("No letter stands under that number.", MailWords.NO_LETTER)
        assertEquals("That folder does not stand in this mailbox.", MailWords.NO_FOLDER)
        assertEquals("That is not an address a letter can travel to.", MailWords.BAD_ADDRESS)
        assertEquals("A subject is a line, not a letter.", MailWords.SUBJECT_LINE)
        assertEquals("That letter is too heavy to carry.", MailWords.TOO_HEAVY)
        assertEquals("The mail road is closed just now.", MailWords.ROAD_CLOSED)
    }

    @Test fun mailStandsTransformedInTheFamilyVersion() {
        // Space 2 of the THIRTY-THREE: Mail is not absent for a
        // kid — it stands transformed (family and approved
        // friends only, the picker the face shows), so the face
        // is not guarded away; the Core's contact gate and the
        // picker's world do the holding.
        assertEquals(FamilyMode.State.TRANSFORMED, FamilyMode.state(2))
        assertEquals("Letters for your family and your friends only.", FamilyMode.PLAIN_NOTES[2])
        assertEquals(
            "Letters here go only to your family and your friends. No outside addresses.",
            FamilyMode.MAIL_INTRO,
        )
    }

    @Test fun fakeInboxStandsAndAReadLetterReadsWhole() = runBlocking {
        val fake = FakeMailRepository()
        val inbox = fake.inbox()
        assertTrue(inbox.mailSet)
        assertEquals(2, inbox.letters.size)
        val letter = fake.letter(inbox.letters[0].uid)
        assertEquals(inbox.letters[0].subject, letter.subject)
        assertTrue(letter.text.contains("standing-in words"))
    }

    @Test fun fakeSendStandsInTheSentFolderWithItsWords() = runBlocking {
        val fake = FakeMailRepository()
        assertTrue(fake.inbox("Sent").letters.isEmpty())
        fake.send("dame@macksie.com", "The road is open", "Good morrow.")
        val sent = fake.inbox("Sent")
        assertEquals("Sent", sent.folder)
        assertEquals(1, sent.letters.size)
        assertEquals("The road is open", sent.letters[0].subject)
        val readBack = fake.letter(sent.letters[0].uid, "Sent")
        assertEquals("Good morrow.", readBack.text)
    }
}
