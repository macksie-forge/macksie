package com.macksie.app.run14

import com.macksie.app.bank.BankAddress
import com.macksie.app.bank.FakeBankRepository
import com.macksie.app.bank.QrCode
import com.macksie.app.bank.TipLine
import com.macksie.app.phone.FakePhoneRepository
import com.macksie.app.phone.PhoneState
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * Run #14 lane C: the professional pass's tokens, the Bank's
 * Bitcoin face, and the Phone settings face — pinned the way
 * this app pins things: wire shapes parsed from the real JSON,
 * the fake roads walked end to end, the QR matrix checked
 * structurally, and the shipped sources read for the tokens
 * and words that must stand.
 */
class Run14LaneCTest {

    // ---------- Bank wire + face states ----------

    @Test
    fun bankWireParsesTheSetAddress() {
        val parsed = BankAddress.parse(
            JSONObject("""{"address":"bc1qexampleaddress","uri":"bitcoin:bc1qexampleaddress"}"""),
        )
        assertEquals("bc1qexampleaddress", parsed.address)
        assertEquals("bitcoin:bc1qexampleaddress", parsed.uri)
        assertTrue(parsed.isSet)
    }

    @Test
    fun bankWireParsesTheHonestEmptyState() {
        val parsed = BankAddress.parse(JSONObject("""{"address":null,"uri":null}"""))
        assertNull(parsed.address)
        assertNull(parsed.uri)
        assertFalse(parsed.isSet)
    }

    @Test
    fun fakeBankStandsEmpty() = runBlocking {
        val bank = FakeBankRepository().bankAddress()
        assertFalse(bank.isSet)
    }

    @Test
    fun tipLinePointsAtTheBankWhileUnsetAndNamesTheAddressOnceSet() {
        assertEquals(TipLine.UNSET_LINE, TipLine.lineFor(null))
        assertEquals(TipLine.UNSET_LINE, TipLine.lineFor(""))
        assertTrue(TipLine.lineFor("bc1qexampleaddress").contains("bc1qexampleaddress"))
        assertEquals(
            "bc1qexampleaddress",
            TipLine.parseTipAddress(JSONObject("""{"tip_btc_address":"bc1qexampleaddress"}""")),
        )
        assertNull(TipLine.parseTipAddress(JSONObject("""{"tip_btc_address":null}""")))
        assertEquals(
            "bc1qexampleaddress",
            TipLine.parseTipAddress(JSONObject("""{"tip":{"bitcoin_address":"bc1qexampleaddress","bitcoin_uri":null}}""")),
        )
        assertNull(TipLine.parseTipAddress(JSONObject("""{"tip":{"bitcoin_address":null}}""")))
    }

    // ---------- QR ----------

    @Test
    fun qrEncodesATestAddressWithSoundStructure() {
        val matrix = QrCode.encode("bitcoin:bc1qexampleaddress")
        assertNotNull(matrix)
        val m = matrix!!
        // A valid version: 21, 25, 29, 33, 37 or 41 modules.
        assertTrue(m.size in listOf(21, 25, 29, 33, 37, 41))
        assertTrue(m.all { it.size == m.size })
        // Finder patterns: dark corners and dark centres.
        assertTrue(m[0][0] && m[0][6] && m[6][0] && m[3][3])
        assertTrue(m[0][m.size - 1] && m[m.size - 1][0])
        // Timing: alternating, dark on even coordinates.
        assertTrue(m[6][8] && !m[6][9] && m[6][10])
        // The dark module stands.
        assertTrue(m[m.size - 8][8])
    }

    @Test
    fun qrFormatInformationSatisfiesItsBchCheck() {
        val m = QrCode.encode("bitcoin:bc1qexampleaddress")!!
        // Read the first format copy back and check the BCH:
        // the 15 bits, unmasked, must divide by the generator.
        var raw = 0
        val positions = listOf(
            8 to 0, 8 to 1, 8 to 2, 8 to 3, 8 to 4, 8 to 5,
            8 to 7, 8 to 8, 7 to 8, 5 to 8, 4 to 8, 3 to 8, 2 to 8, 1 to 8, 0 to 8,
        )
        // positions are (bit index order along the first copy)
        for ((i, pos) in positions.withIndex()) {
            if (m[pos.second][pos.first]) raw = raw or (1 shl i)
        }
        val unmasked = raw xor 0x5412
        var rem = unmasked
        for (i in 14 downTo 10) {
            if ((rem ushr i) and 1 == 1) rem = rem xor (0x537 shl (i - 10))
        }
        assertEquals("format BCH remainder must be zero", 0, rem)
        // Level M indicator bits are 00.
        assertEquals(0, (unmasked ushr 13) and 0b11)
    }

    @Test
    fun qrRefusesWhatDoesNotFit() {
        assertNull(QrCode.encode("x".repeat(200)))
    }

    // ---------- Phone wire + flow ----------

    @Test
    fun phoneWireParsesEveryState() {
        val none = PhoneState.parse(JSONObject("""{"state":"none","last4":null,"provider_on":true}"""))
        assertEquals("none", none.state)
        assertNull(none.last4)
        assertTrue(none.providerLive)
        val verified = PhoneState.parse(
            JSONObject("""{"state":"verified","last4":"1234","provider_on":true}"""),
        )
        assertTrue(verified.isVerified)
        assertTrue(verified.plainWords().contains("1234"))
        val dark = PhoneState.parse(JSONObject("""{"state":"none","last4":null,"provider_on":false}"""))
        assertTrue(dark.plainWords().contains("not switched on yet"))
    }

    @Test
    fun phoneFlowWalksTheRoads() = runBlocking {
        val fake = FakePhoneRepository(
            PhoneState(state = "none", last4 = null, providerLive = true),
        )
        val added = fake.addPhone("+1 555 010 1234")
        assertTrue(added is com.macksie.app.phone.PhoneResult.Done)
        assertEquals("pending", fake.phoneState().state)
        assertEquals("1234", fake.phoneState().last4)
        val wrong = fake.verifyPhone("000000")
        assertTrue(wrong is com.macksie.app.phone.PhoneResult.Refused)
        val right = fake.verifyPhone("123456")
        assertTrue(right is com.macksie.app.phone.PhoneResult.Done)
        assertEquals("verified", fake.phoneState().state)
        fake.removePhone()
        assertEquals("none", fake.phoneState().state)
        assertEquals(
            listOf("add:+1 555 010 1234", "state", "state", "verify:000000", "verify:123456", "state", "remove", "state"),
            fake.calls,
        )
    }

    @Test
    fun phoneFlowRefusesHonestlyWhileNoProviderStands() = runBlocking {
        val fake = FakePhoneRepository()
        val result = fake.addPhone("+1 555 010 1234")
        assertTrue(result is com.macksie.app.phone.PhoneResult.Refused)
        assertTrue(
            (result as com.macksie.app.phone.PhoneResult.Refused)
                .words.contains("not switched on yet"),
        )
    }

    // ---------- The professional tokens + faces, at the source ----------

    private fun mainRoot(): File {
        var dir: File? = File(System.getProperty("user.dir"))
        repeat(5) {
            val candidate = File(dir, "src/main/java/com/macksie/app")
            if (candidate.isDirectory) return candidate
            dir = dir?.parentFile
        }
        error("the main source tree was not found from ${System.getProperty("user.dir")}")
    }

    private fun read(relative: String): String = File(mainRoot(), relative).readText()

    @Test
    fun theThemeCarriesTheProfessionalTokens() {
        val theme = read("ui/theme/Theme.kt")
        for (token in listOf(
            "0xFFFAFAF7", "0xFF1D2521", "0xFF5C6862", "0xFFD8DED9",
            "0xFFC6CFC8", "0xFF0F6657", "0xFF9A7B24", "0xFFB3261E",
            "0xFF1E7B34", "0xFF0F1412", "0xFF171E1A", "0xFFE9EDEA",
            "0xFF9AA79E", "0xFF2A332D", "0xFF3FA48F", "0xFF8A958D",
        )) {
            assertTrue("theme is missing token $token", theme.contains(token))
        }
        assertTrue(theme.contains("fun MacksieTextField("))
        assertTrue(theme.contains("fun MacksieCard("))
        assertTrue(theme.contains("fun MacksieBadge("))
        // No gradient dresses the primary button any more.
        val button = theme.substringAfter("fun GardenPrimaryButton")
        assertFalse(button.contains("WingGradient"))
    }

    @Test
    fun theBankFaceCarriesItsWordsAndTheQr() {
        val face = read("ui/bank/BankFace.kt")
        assertTrue(face.contains("No wallet address yet."))
        assertTrue(face.contains("Copy the address"))
        assertTrue(face.contains("QrCode.encode"))
        assertTrue(face.contains("TipLine"))
    }

    @Test
    fun thePhoneSectionCarriesItsWords() {
        val face = read("ui/phone/PhoneSettingsSection.kt")
        assertTrue(face.contains("Phone numbers are not switched on yet."))
        assertTrue(face.contains("Phone number"))
        assertTrue(face.contains("Confirmation code"))
        assertTrue(face.contains("Remove my phone number"))
        assertTrue(face.contains("MacksieTextField("))
    }
}
