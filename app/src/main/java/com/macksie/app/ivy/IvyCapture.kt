package com.macksie.app.ivy

/**
 * In-app capture for the Ivy (Run #4, Lane 3): the pure logic
 * behind filming a new clip from the creation panel.
 *
 * The route is the system camera intent
 * (ActivityResultContracts.CaptureVideo, which wraps
 * MediaStore.ACTION_VIDEO_CAPTURE): the phone's own camera app
 * does the filming and writes the video into a file this app
 * hands it through a FileProvider address. No camera library is
 * carried — the app had none, and the system camera is the
 * honest, dependency-light road that matches how the creation
 * panel already works (activity-result contracts, like the
 * device picker beside it). The CAMERA permission is not asked
 * for: the camera app does the filming under its own grant.
 *
 * A captured file is NOT a shortcut around creation. On success
 * it lands in exactly the state a picked video lands in, and from
 * there it walks the same road: caption, audience choice, the
 * rights attestation for a public clip, and IvyRepository.upload
 * — the same IvyUpload guards and the same Core create road.
 *
 * Metadata honesty: a captured video's bytes go to the Core
 * exactly as the camera app wrote them. Camera apps can bake
 * recording metadata into an MP4 (timestamps, device make, and
 * location when the camera app itself holds a location grant).
 * This app strips NONE of that from video — no video-metadata
 * stripping is implemented here, and none is claimed. (Cover
 * pictures are a different road: the Core strips cover EXIF at
 * its door, as before; that is untouched by this lane.)
 *
 * Everything in this file is plain logic — file naming, the
 * reading of a camera result, and the plain words each result
 * earns — so unit tests can pin it without a camera. The filming
 * itself can only be proven on a real phone.
 */
object IvyCapture {

    /** The name a fresh capture file carries. MP4, because that
     *  is what the system camera writes when handed a file, and
     *  MP4 is a format the Core's create road accepts. */
    fun fileName(nowMillis: Long): String = "ivy-capture-$nowMillis.mp4"

    /** What the camera road came back with, in plain terms. */
    sealed interface Outcome {
        /** The camera wrote a real clip: it may join creation. */
        data class Ready(val fileName: String, val fileBytes: Long) : Outcome

        /** The member backed out of the camera. No clip stands. */
        data object Cancelled : Outcome

        /** The camera said yes but no usable bytes stand — an
         *  empty or missing file is not a clip. */
        data object Empty : Outcome

        /** No camera app on this device answers the filming ask. */
        data object NoCamera : Outcome
    }

    /**
     * Read a camera result. [resultOk] is the contract's word
     * (true only when the camera app reports success); the file's
     * own standing is checked too, because a success word over an
     * empty file is still not a clip. A member who cancelled in
     * the camera may leave an empty shell file behind — that is
     * a cancellation, not a clip, whichever word came back.
     */
    fun outcome(resultOk: Boolean, fileName: String?, fileBytes: Long): Outcome = when {
        !resultOk -> Outcome.Cancelled
        fileName.isNullOrBlank() || fileBytes <= 0L -> Outcome.Empty
        else -> Outcome.Ready(fileName, fileBytes)
    }

    /** No camera app answered: its own outcome, its own words. */
    fun noCamera(): Outcome = Outcome.NoCamera

    /** The plain words a capture outcome earns in the panel, or
     *  null when the clip simply stands ready (the panel then
     *  shows the clip's own facts, like a picked video's). */
    fun noteFor(outcome: Outcome): String? = when (outcome) {
        is Outcome.Ready -> null
        Outcome.Cancelled -> "Filming was cancelled — no clip was taken."
        Outcome.Empty -> "The camera came back without a clip. Nothing was filmed that could be read."
        Outcome.NoCamera -> "No camera app on this device can film a clip. Pick a video instead."
    }
}
