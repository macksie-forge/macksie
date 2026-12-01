package com.macksie.app.library

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The Workbench versions wire, held to the W3 Core
 * contract's exact shapes (coordinator-proven 17/17
 * against the live Core): the version card, the list by
 * path, the forget answer, the take body, the restore
 * sentence said before it is pressed, and the Versions
 * family refusal sentence carried whole.
 */
class LibraryVersionsTest {

    private val versionJson = """
        {"id":"v-1","shelf":"files","path":"Shirts/blue.txt",
         "note":"Before the fair","size":128,"sha256":"ab12",
         "taken_at":1796000000,"by":"knight"}
    """.trimIndent()

    @Test
    fun versionParsesTheContractShape() {
        val version = LibraryWire.parseVersion(JSONObject(versionJson))
        assertEquals("v-1", version.id)
        assertEquals("files", version.shelf)
        assertEquals("Shirts/blue.txt", version.path)
        assertEquals("Before the fair", version.note)
        assertEquals(128L, version.size)
        assertEquals("ab12", version.sha256)
        assertEquals(1796000000L, version.takenAt)
        assertEquals("knight", version.by)
    }

    @Test
    fun versionAnswerReadsTheVersionAloneOrNested() {
        val alone = LibraryWire.parseVersionAnswer(JSONObject(versionJson))
        assertEquals("v-1", alone.id)
        val nested = LibraryWire.parseVersionAnswer(JSONObject("""{"version":$versionJson}"""))
        assertEquals("Before the fair", nested.note)
    }

    @Test
    fun versionListReadsThePathAnswer() {
        val versions = LibraryWire.parseVersionList(
            JSONObject("""{"path":"Shirts/blue.txt","versions":[$versionJson]}"""),
        )
        assertEquals(1, versions.size)
        assertEquals("v-1", versions[0].id)
        val empty = LibraryWire.parseVersionList(JSONObject("""{"path":"x","versions":[]}"""))
        assertTrue(empty.isEmpty())
    }

    @Test
    fun forgetAnswerReadsTheForgottenCard() {
        val forgotten = LibraryWire.parseForgotten(
            JSONObject("""{"forgotten":$versionJson}"""),
        )
        assertEquals("v-1", forgotten.id)
        assertEquals("Shirts/blue.txt", forgotten.path)
    }

    @Test
    fun takeBodyCarriesPathNoteAndShelfOnlyWhenSaid() {
        val withShelf = LibraryWire.buildVersionBody("Shirts/blue.txt", "Before the fair", "files")
        assertEquals("Shirts/blue.txt", withShelf.getString("path"))
        assertEquals("Before the fair", withShelf.getString("note"))
        assertEquals("files", withShelf.getString("shelf"))
        val noShelf = LibraryWire.buildVersionBody("Shirts/blue.txt", "Before the fair", null)
        assertFalse(noShelf.has("shelf"))
        assertEquals(2, noShelf.length())
    }

    @Test
    fun versionLineAndRestoreWordsArePlain() {
        val version = LibraryWire.parseVersion(JSONObject(versionJson))
        val line = LibraryWords.versionLine(version)
        assertTrue(line.startsWith("Before the fair"))
        assertTrue(line.contains("128 bytes"))
        assertTrue(line.contains("taken by knight"))
        val restore = LibraryWords.restoreWords(version)
        assertTrue(restore.startsWith("The file's words become the words of this version"))
        assertTrue(restore.contains("Before the fair"))
    }

    @Test
    fun versionsFamilySentenceIsTheCoresOwnWords() {
        assertEquals(
            "A family member cannot use Versions. The family version has no Versions.",
            LibraryWords.VERSIONS_FAMILY_SENTENCE,
        )
    }
}
