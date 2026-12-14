package com.macksie.app.auth

import com.macksie.app.ui.activation.ActivationViewModel
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import java.io.File

/** Opening a Macksie pass on the phone, pinned to the desktop's passfile.js. */
class PassTest {

    private class NoSessions : SessionManager {
        private val _session = kotlinx.coroutines.flow.MutableStateFlow<Session?>(null)
        override val session: kotlinx.coroutines.flow.StateFlow<Session?> = _session
        override fun establish(session: Session) { _session.value = session }
        override suspend fun current(nowMillis: Long): Session? = _session.value
        override fun logout() { _session.value = null }
    }

    private val now = 1_800_000_000_000L
    private val secret = "A1b2C3d4E5f6G7h8I9j0K1l2"

    private fun json(
        seat: String = "bramble",
        secret: String = this.secret,
        expires: Long = now / 1000 + 3600,
        v: Int = 1,
    ) = """{"v":$v,"kind":"member","pass_id":"ps_1","node":"","seat":"$seat","secret":"$secret","issued":1,"expires":$expires,"issuer":"x"}"""

    private fun link(text: String, prefix: String = "macksie://pass#") =
        prefix + java.util.Base64.getUrlEncoder().withoutPadding().encodeToString(text.toByteArray())

    private fun refused(input: String?, message: String) {
        try {
            Pass.parse(input, now)
            fail("should have been refused: $message")
        } catch (e: Pass.NotRead) {
            assertEquals(message, e.message)
        }
    }

    @Test
    fun aPassFileIsRead() {
        val pass = Pass.parse(json(), now)
        assertEquals("bramble", pass.seat)
        assertEquals(secret, pass.secret)
    }

    @Test
    fun bothLinkFormsAreRead() {
        assertEquals("bramble", Pass.parse(link(json()), now).seat)
        assertEquals("bramble", Pass.parse(link(json(), "https://macksie.com/pass#"), now).seat)
    }

    @Test
    fun anythingOddIsRefusedWholeInPlainWords() {
        refused(null, Pass.NOT_A_PASS)
        refused("", Pass.NOT_A_PASS)
        refused("hello", Pass.NOT_A_PASS)
        refused(json(v = 2), Pass.NOT_A_PASS)
        refused(json(seat = "has space"), Pass.NOT_A_PASS)
        refused(json(seat = "a<b"), Pass.NOT_A_PASS)
        refused(json(secret = "short"), Pass.NOT_A_PASS)
        refused(json(secret = "has a space in it 1234567"), Pass.NOT_A_PASS)
        refused("macksie://pass#!!!notbase64", Pass.NOT_A_PASS)
        refused("x".repeat(Pass.MAX_BYTES * 2 + 1), Pass.NOT_A_PASS)
    }

    @Test
    fun anExpiredPassSaysSo() {
        refused(json(expires = now / 1000 - 1), Pass.OUT_OF_DATE)
        refused(json(expires = now / 1000), Pass.OUT_OF_DATE)
    }

    @Test
    fun theSecretIsNeverPrintedOrRepeated() {
        val pass = Pass.parse(json(), now)
        assertFalse(pass.toString().contains(secret))
        try {
            Pass.parse(json(seat = "has space"), now)
        } catch (e: Pass.NotRead) {
            assertFalse(e.message!!.contains(secret))
        }
    }

    @Test
    fun anOpenedPassStartsTheDoorAtTheSeatsPasswordAndKeepsTheSeat() {
        val ticket = ActivationTicket("bramble", "t1", now)
        val vm = ActivationViewModel(FakeAuthRepository(NoSessions()), ticket)
        assertEquals(ActivationViewModel.Step.PASSWORD, vm.state.value.step)
        assertEquals("bramble", vm.state.value.accountName)
        vm.submitPassword("a long enough phrase", "a long enough phrase")
        assertEquals(ActivationViewModel.Step.EMAIL, vm.state.value.step)
    }

    @Test
    fun withoutAPassTheDoorStartsAtTheCodeAsBefore() {
        assertEquals(ActivationViewModel.Step.SECRET, ActivationViewModel(FakeAuthRepository(NoSessions())).state.value.step)
    }

    @Test
    fun theManifestHandsPassFilesAndLinksToTheApp() {
        var dir: File? = File(System.getProperty("user.dir"))
        var manifest: File? = null
        repeat(4) {
            val c = File(dir, "src/main/AndroidManifest.xml")
            if (manifest == null && c.isFile) manifest = c
            dir = dir?.parentFile
        }
        val text = manifest!!.readText()
        assertTrue(text.contains("android:scheme=\"macksie\" android:host=\"pass\""))
        assertTrue(text.contains("macksie-pass"))
        assertTrue(text.contains("android.intent.action.VIEW"))
    }
}
