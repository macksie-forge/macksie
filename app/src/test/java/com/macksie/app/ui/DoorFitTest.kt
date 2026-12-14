package com.macksie.app.ui

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * The fit law (standing founder law from the Galaxy S6 find): the
 * door and activation screens stand on one 360x640dp screen with NO
 * scrolling. Compose cannot be rendered on the JVM, so this pins the
 * source: no door screen may scroll or lazy-list, and each step
 * holds at most the fields the dp budget allows (a field is about
 * 72dp with its label; the usable height at 360x640 is about 568dp,
 * the panel's own padding and the title/sentence take about 120dp,
 * the button 48dp: three fields is the most that fits with air).
 */
class DoorFitTest {

    private fun main(relative: String): String {
        var dir: File? = File(System.getProperty("user.dir"))
        repeat(5) {
            val f = File(dir, "src/main/java/com/macksie/app/$relative")
            if (f.isFile) return f.readText()
            dir = dir?.parentFile
        }
        error("source not found: $relative")
    }

    private val doorFiles = listOf(
        "ui/activation/ActivationScreen.kt",
        "ui/activation/OfferPassScreen.kt",
        "ui/troll/KeepScreen.kt",
        "ui/devices/DeviceJoinScreen.kt",
    )

    @Test
    fun noDoorScreenScrolls() {
        val scrollers = listOf("verticalScroll", "horizontalScroll", "scrollable(", "LazyColumn", "LazyRow", "rememberScrollState")
        for (file in doorFiles) {
            val text = main(file)
            for (word in scrollers) assertFalse("$file uses $word", text.contains(word))
        }
    }

    @Test
    fun theDoorWrapperInTheRootDoesNotScrollEither() {
        val root = main("MainActivity.kt")
        val door = root.substringAfter("if (doorOpen) {").substringBefore("if (!ceremonyDone)")
        assertTrue(door.contains("ActivationScreen()"))
        assertFalse(door.contains("Scroll"))
        // The join road sits in the layout, not floating over the panel.
        assertFalse(door.contains("Alignment.BottomCenter"))
    }

    @Test
    fun noStepHoldsMoreThanThreeFields() {
        val activation = main("ui/activation/ActivationScreen.kt")
        for (step in listOf("SecretStep", "PasswordStep", "EmailStep")) {
            val body = activation.substringAfter("private fun $step").substringBefore("\n}\n")
            val fields = Regex("MacksieTextField\\(").findAll(body).count()
            assertTrue("$step has $fields fields", fields in 1..3)
        }
        assertEquals(2, Regex("MacksieTextField\\(").findAll(main("ui/troll/KeepScreen.kt")).count())
    }

    @Test
    fun theCoreStepsAskOnlyWhatTheyNeed() {
        // Keep asks name + password and nothing else.
        val keep = main("ui/troll/KeepScreen.kt")
        assertFalse(keep.contains("email", ignoreCase = true))
    }
}
