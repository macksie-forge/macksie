package com.macksie.app.ivy

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * Ivy capture pins (Run #4, Lane 3): the camera-result logic
 * behind in-app filming, and the hand-off of a captured file
 * into the SAME creation road a picked video walks — the
 * IvyUpload guards and body shaping that IvyRepository.upload
 * spends. No camera stands in the lab (the emulator road is
 * closed and there is no device), so everything testable
 * without one is pinned here; the filming itself is proven
 * only on the founder's phone.
 */
class IvyCaptureTest {

    @Test
    fun captureFileNameIsAnMp4TheCreateRoadAccepts() {
        val name = IvyCapture.fileName(1_700_000_000_000L)
        assertEquals("ivy-capture-1700000000000.mp4", name)
        assertEquals("mp4", IvyUpload.extensionOf(name))
    }

    @Test
    fun successfulCaptureWithRealBytesIsReady() {
        val outcome = IvyCapture.outcome(
            resultOk = true,
            fileName = IvyCapture.fileName(42L),
            fileBytes = 123_456L,
        )
        assertEquals(IvyCapture.Outcome.Ready("ivy-capture-42.mp4", 123_456L), outcome)
        // A ready clip earns no apology note; the panel shows its facts.
        assertNull(IvyCapture.noteFor(outcome))
    }

    @Test
    fun cancelledCaptureIsACancellationWhateverTheFileSays() {
        // The camera may leave an empty shell behind on cancel;
        // the member's no is the whole story either way.
        assertEquals(
            IvyCapture.Outcome.Cancelled,
            IvyCapture.outcome(resultOk = false, fileName = "ivy-capture-1.mp4", fileBytes = 0L),
        )
        assertEquals(
            IvyCapture.Outcome.Cancelled,
            IvyCapture.outcome(resultOk = false, fileName = null, fileBytes = 0L),
        )
        assertEquals(
            "Filming was cancelled — no clip was taken.",
            IvyCapture.noteFor(IvyCapture.Outcome.Cancelled),
        )
    }

    @Test
    fun successWordOverAnEmptyFileIsNotAClip() {
        assertEquals(
            IvyCapture.Outcome.Empty,
            IvyCapture.outcome(resultOk = true, fileName = "ivy-capture-2.mp4", fileBytes = 0L),
        )
        assertEquals(
            IvyCapture.Outcome.Empty,
            IvyCapture.outcome(resultOk = true, fileName = null, fileBytes = 500L),
        )
        assertTrue(IvyCapture.noteFor(IvyCapture.Outcome.Empty)!!.contains("without a clip"))
    }

    @Test
    fun noCameraAppEarnsItsOwnPlainWords() {
        val outcome = IvyCapture.noCamera()
        assertEquals(IvyCapture.Outcome.NoCamera, outcome)
        assertTrue(IvyCapture.noteFor(outcome)!!.contains("No camera app"))
    }

    @Test
    fun capturedFileWalksTheSameUploadGuardsAsAPickedOne() {
        // A real captured file in hand: the create guards pass it
        // exactly as they pass a picked video of the same shape.
        val dir = java.nio.file.Files.createTempDirectory("ivy-capture-test").toFile()
        try {
            val captured = File(dir, IvyCapture.fileName(7L))
            captured.writeBytes(ByteArray(2_048) { 1 })
            assertNull(
                IvyUpload.problem(
                    title = "Filmed on the porch",
                    fileName = captured.name,
                    fileBytes = captured.length(),
                    durationSeconds = 12L,
                    audience = "private",
                    rightsAttested = false,
                ),
            )
            // And the public road still demands the attestation —
            // capture is no shortcut around it.
            assertEquals(
                "Confirm that you have the rights or permission to share a public video.",
                IvyUpload.problem(
                    title = "Filmed on the porch",
                    fileName = captured.name,
                    fileBytes = captured.length(),
                    durationSeconds = 12L,
                    audience = "public",
                    rightsAttested = false,
                ),
            )
            assertNull(
                IvyUpload.problem(
                    title = "Filmed on the porch",
                    fileName = captured.name,
                    fileBytes = captured.length(),
                    durationSeconds = 12L,
                    audience = "public",
                    rightsAttested = true,
                ),
            )
        } finally {
            dir.deleteRecursively()
        }
    }

    @Test
    fun emptyCapturedFileIsRefusedByTheSameGuards() {
        assertEquals(
            "That video could not be read.",
            IvyUpload.problem(
                title = "Nothing filmed",
                fileName = IvyCapture.fileName(9L),
                fileBytes = 0L,
                durationSeconds = 5L,
                audience = "private",
                rightsAttested = false,
            ),
        )
    }

    @Test
    fun capturedFileShapesTheSameCreateBodyAsAPickedOne() {
        val name = IvyCapture.fileName(11L)
        val body: JSONObject = IvyUpload.buildBody(
            title = "  Filmed at dusk  ",
            description = "",
            durationSeconds = 45L,
            audience = "public",
            rightsAttested = true,
            fileName = name,
            fileBase64 = "AAAA",
            width = 1080,
            height = 1920,
            coverBase64 = null,
            coverFileName = null,
        )
        assertEquals(name, body.getString("file_name"))
        assertEquals("Filmed at dusk", body.getString("title"))
        assertEquals("medium", body.getString("format"))
        assertEquals("public", body.getString("audience"))
        assertTrue(body.getBoolean("rights_attested"))
        assertEquals(1080, body.getInt("width"))
        assertEquals(1920, body.getInt("height"))
    }
}
