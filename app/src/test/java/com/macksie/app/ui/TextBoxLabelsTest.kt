package com.macksie.app.ui

import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * Run #10, Lane A3 — the text box sweep, pinned at the source the
 * way DesignPassContractTest pins the design pass. Every box a
 * member can type into must carry a visible label in plain words.
 * Run #17 moved every field onto the shared MacksieTextField,
 * whose label stands ABOVE the box and stays while typing (a
 * placeholder alone is not a label — it vanishes the moment
 * typing starts). The sweep walks every MacksieTextField in the
 * ui tree and refuses a field with no label in its call; the one
 * bare OutlinedTextField left in the tree is the shared component
 * itself, in ui/theme/Theme.kt, and no other file may use one.
 */
class TextBoxLabelsTest {

    private fun uiRoot(): File {
        var dir: File? = File(System.getProperty("user.dir"))
        repeat(6) {
            val candidate = File(dir, "src/main/java/com/macksie/app/ui")
            if (candidate.isDirectory) return candidate
            dir = dir?.parentFile
        }
        error("the ui source tree was not found from ${System.getProperty("user.dir")}")
    }

    private fun read(relative: String): String =
        File(uiRoot(), relative).readText()

    @Test
    fun everyTextFieldCarriesALabel() {
        val missing = mutableListOf<String>()
        val raw = mutableListOf<String>()
        uiRoot().walkTopDown().filter { it.isFile && it.extension == "kt" }.forEach { file ->
            val src = file.readText()
            val isTheme = file.name == "Theme.kt"
            var at = src.indexOf("MacksieTextField(")
            while (at >= 0) {
                val next = src.indexOf("MacksieTextField(", at + 10)
                val end = if (next > at) next else minOf(src.length, at + 1200)
                val block = src.substring(at, minOf(end, at + 1200))
                if (!block.contains("label")) {
                    val line = src.substring(0, at).count { it == '\n' } + 1
                    missing += "${file.name}:$line"
                }
                at = next
            }
            if (!isTheme && src.contains("OutlinedTextField(")) {
                raw += file.name
            }
        }
        assertTrue("unlabelled text fields: $missing", missing.isEmpty())
        assertTrue("raw OutlinedTextField outside the shared component: $raw", raw.isEmpty())
    }

    @Test
    fun theHeraldShelfFieldsNameThemselves() {
        val herald = read("openworld/HeraldRoom.kt")
        assertTrue(herald.contains("label = \"Source name\""))
        assertTrue(herald.contains("label = \"Feed address\""))
    }

    @Test
    fun thePodcastShelfFieldNamesItselfAndRefusesEmptyInWords() {
        val podcast = read("openworld/PodcastRoom.kt")
        assertTrue(podcast.contains("label = \"Podcast feed address\""))
        assertTrue(podcast.contains("Write the feed address first"))
    }

    @Test
    fun thePinPickerSearchNamesItself() {
        val picker = read("launcher/PinPicker.kt")
        assertTrue(picker.contains("label = \"Search your apps\""))
        assertTrue(picker.contains("placeholder = \"Type an app's name\""))
    }

    @Test
    fun theFirstCommentBoxRefusesEmptyInWords() {
        val screen = read("antechamber/FirstCommentScreen.kt")
        assertTrue(screen.contains("Write your first comment first"))
    }
}
