package com.macksie.app.talk

import android.media.MediaRecorder
import java.io.File

/**
 * The mouth for Talk voice notes: the platform recorder, set the
 * one way Talk speaks — MPEG-4 wrapping AAC, which the home Core
 * accepts as audio/mp4 (an .m4a file). Nothing fancier: the Core
 * caps a note at 3 MiB, which is minutes of speech at this rate.
 */
class VoiceRecorder {

    private var recorder: MediaRecorder? = null

    /** Begin speaking into [target]. The caller owns the file. */
    fun start(target: File) {
        release()
        target.parentFile?.mkdirs()
        // The no-arg constructor is the one that runs on every API
        // level the app supports; the context-taking one is 31+.
        @Suppress("DEPRECATION")
        val next = MediaRecorder()
        next.setAudioSource(MediaRecorder.AudioSource.MIC)
        next.setOutputFormat(MediaRecorder.OutputFormat.MPEG_4)
        next.setAudioEncoder(MediaRecorder.AudioEncoder.AAC)
        next.setAudioEncodingBitRate(BIT_RATE)
        next.setAudioSamplingRate(SAMPLE_RATE)
        next.setOutputFile(target.absolutePath)
        next.prepare()
        next.start()
        recorder = next
    }

    /**
     * Stop speaking. True when the recording is whole; the
     * platform refuses a note stopped almost as soon as it began,
     * and that refusal is a false note, not a failure to hide.
     */
    fun stop(): Boolean {
        val current = recorder ?: return false
        val whole = runCatching { current.stop() }.isSuccess
        release()
        return whole
    }

    fun release() {
        recorder?.let { current ->
            runCatching { current.reset() }
            runCatching { current.release() }
        }
        recorder = null
    }

    companion object {
        const val MIME = "audio/mp4"
        const val EXTENSION = "m4a"
        const val BIT_RATE = 128_000
        private const val SAMPLE_RATE = 44_100

        /** The longest a note may run (item (c) §1a): the cap
         *  [VoiceCap] computes from this rate and the Core's
         *  3 MiB refusal, with margin. At this many seconds the
         *  panel stops the recording and the note still sends. */
        val MAX_SECONDS: Int = VoiceCap.maxSeconds(BIT_RATE)
    }
}
