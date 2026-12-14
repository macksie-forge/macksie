package com.macksie.app.tv

import com.macksie.app.iptv.IptvSource
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File
import java.util.Base64

/** Fixtures are obviously fake: no real provider, no real login. */
class AerialVaultTest {
    @get:Rule val tmp = TemporaryFolder()

    /** A reversible stand-in for the Keystore: XOR + base64, so the file is not plain text. */
    private val sealer = object : AerialVault.Sealer {
        override fun seal(plain: ByteArray) =
            Base64.getEncoder().encodeToString(ByteArray(plain.size) { (plain[it].toInt() xor 0x5A).toByte() })
        override fun open(sealed: String): ByteArray =
            Base64.getDecoder().decode(sealed).let { b -> ByteArray(b.size) { (b[it].toInt() xor 0x5A).toByte() } }
    }

    private val fakeServer = "https://iptv.example.invalid"
    private val fakeUser = "fake-user-not-real"
    private val fakePass = "fake-pass-not-real"

    @Test fun startsEmptyShipsNoLogin() {
        val vault = AerialVault(tmp.root, sealer)
        assertNull(vault.load())
        assertFalse(vault.hasLogin())
    }

    @Test fun roundTripsXtreamAndPlaylist() {
        val vault = AerialVault(tmp.root, sealer)
        vault.save(IptvSource.Xtream(fakeServer, fakeUser, fakePass))
        assertEquals(IptvSource.Xtream(fakeServer, fakeUser, fakePass), AerialVault(tmp.root, sealer).load())
        vault.save(IptvSource.M3u("$fakeServer/list.m3u"))
        assertEquals(IptvSource.M3u("$fakeServer/list.m3u"), vault.load())
    }

    @Test fun theFileNeverHoldsTheCodesInPlainText() {
        val vault = AerialVault(tmp.root, sealer)
        vault.save(IptvSource.Xtream(fakeServer, fakeUser, fakePass))
        val all = tmp.root.walkTopDown().filter { it.isFile }.joinToString("\n") { it.readText() }
        assertTrue(all.isNotEmpty())
        for (secret in listOf(fakeUser, fakePass, fakeServer)) assertFalse(secret, all.contains(secret))
    }

    @Test fun onlyOneFileIsWrittenAndItIsUnderTheVaultDir() {
        AerialVault(tmp.root, sealer).save(IptvSource.Xtream(fakeServer, fakeUser, fakePass))
        val files = tmp.root.walkTopDown().filter { it.isFile }.toList()
        assertEquals(1, files.size)
        assertEquals("login.sealed", files[0].name)
    }

    @Test fun forgetRemovesEverything() {
        val vault = AerialVault(tmp.root, sealer)
        vault.save(IptvSource.Xtream(fakeServer, fakeUser, fakePass))
        vault.forget()
        assertNull(vault.load())
        assertEquals(0, tmp.root.walkTopDown().count { it.isFile })
    }

    @Test fun aSealedFileFromAnotherKeyIsNotReadAndDoesNotCrash() {
        val vault = AerialVault(tmp.root, sealer)
        vault.save(IptvSource.M3u("$fakeServer/a.m3u"))
        val other = object : AerialVault.Sealer {
            override fun seal(plain: ByteArray) = ""
            override fun open(sealed: String): ByteArray = throw IllegalStateException("wrong key")
        }
        assertNull(AerialVault(tmp.root, other).load())
    }

    @Test fun pastedPlaylistTextIsNeverSaved() {
        val vault = AerialVault(tmp.root, sealer)
        vault.save(IptvSource.M3uText)
        assertFalse(vault.hasLogin())
    }

    @Test fun entryRules() {
        assertEquals(IptvSource.Xtream(fakeServer, fakeUser, fakePass), AerialVault.fromEntry("$fakeServer/", fakeUser, fakePass, ""))
        assertEquals(IptvSource.M3u("$fakeServer/x.m3u"), AerialVault.fromEntry("", "", "", " $fakeServer/x.m3u "))
        assertNull(AerialVault.fromEntry("", fakeUser, fakePass, ""))
        assertNull(AerialVault.fromEntry(fakeServer, "", fakePass, ""))
        assertNull(AerialVault.fromEntry("not an address", fakeUser, fakePass, ""))
        assertNull(AerialVault.fromEntry("", "", "", "ftp://nope"))
    }
}
