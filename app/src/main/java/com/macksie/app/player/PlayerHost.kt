package com.macksie.app.player

import android.content.Context
import android.content.Intent
import android.os.Handler
import android.os.Looper
import androidx.core.content.ContextCompat
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.exoplayer.ExoPlayer
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow

/**
 * The house player (completion item (b)): ONE ExoPlayer for the
 * whole app, so a song from the Harp, a stone from the Ivy, a
 * podcast episode, and a channel from the member's own IPTV source
 * all play through the same hands — the dock at the foot of the
 * butterfly, the video panel when it opens, and the foreground
 * service that keeps sound alive when the app steps back.
 *
 * Playback addresses are always the gate's: a token address from
 * the entrance for the member's own streams, the rooms' own media
 * addresses for stones and episodes. Nothing is downloaded to keep
 * except what the member records with the DVR — that is the
 * recorder's road, not this one's.
 */
class PlayerHost(private val appContext: Context) {

    enum class Kind { AUDIO, VIDEO, LIVE }

    data class NowPlaying(
        val title: String,
        val subtitle: String,
        val kind: Kind,
        val live: Boolean,
    )

    data class UiState(
        val now: NowPlaying? = null,
        val playing: Boolean = false,
        val positionMs: Long = 0,
        val durationMs: Long = 0,
        val error: String? = null,
    )

    val player: ExoPlayer = ExoPlayer.Builder(appContext).build()

    private val _state = MutableStateFlow(UiState())
    val state: StateFlow<UiState> = _state

    private val ticker = Handler(Looper.getMainLooper())
    private val tick: Runnable = object : Runnable {
        override fun run() {
            publishProgress()
            if (_state.value.now != null) ticker.postDelayed(this, 500)
        }
    }

    init {
        player.addListener(object : Player.Listener {
            override fun onIsPlayingChanged(isPlaying: Boolean) {
                _state.value = _state.value.copy(playing = isPlaying)
                publishProgress()
            }

            override fun onPlaybackStateChanged(playbackState: Int) {
                if (playbackState == Player.STATE_ENDED) {
                    _state.value = _state.value.copy(playing = false)
                    publishProgress()
                }
            }

            override fun onPlayerError(error: PlaybackException) {
                _state.value = _state.value.copy(
                    playing = false,
                    error = "That stream would not play. The source may be down, or the gate could not reach it.",
                )
            }
        })
    }

    private fun publishProgress() {
        val duration = player.duration.let { if (it < 0) 0 else it }
        _state.value = _state.value.copy(
            positionMs = player.currentPosition.coerceAtLeast(0),
            durationMs = duration,
        )
    }

    /** Rename what is playing, in place (Run #5): playback does not
     *  restart and the place is kept — only the name it stands under
     *  changes, in this state, the player dock and the playback
     *  notification that read it. A Harp track rename calls this when
     *  the renamed track is the one playing. Nothing playing, nothing
     *  renamed. */
    fun retitleNowPlaying(title: String) {
        val now = _state.value.now ?: return
        _state.value = _state.value.copy(now = now.copy(title = title))
    }

    /** Start (or replace) playback. The foreground service rises
     *  with the first sound, per the house pattern. */
    fun play(address: String, title: String, subtitle: String, kind: Kind, live: Boolean) {
        _state.value = UiState(
            now = NowPlaying(title = title, subtitle = subtitle, kind = kind, live = live),
        )
        player.setMediaItem(MediaItem.fromUri(address))
        player.prepare()
        player.play()
        ContextCompat.startForegroundService(
            appContext,
            Intent(appContext, PlaybackService::class.java),
        )
        ticker.removeCallbacks(tick)
        ticker.post(tick)
    }

    /**
     * Play a file that rests on this phone (item (c) §1b): a voice
     * note's cached recording. The house player's surface needed
     * no change for this — a MediaItem from a file:// address is
     * an easier ask than the Channels' streams — this helper only
     * spells the address the way the player expects. ADAPTATION
     * LOGGED: this one helper is the whole adaptation; the player,
     * the service, and the dock are untouched.
     */
    fun playFile(file: java.io.File, title: String, subtitle: String) {
        play("file://" + file.absolutePath, title, subtitle, Kind.AUDIO, live = false)
    }

    /**
     * Play one clip with the NEXT clip queued directly behind it
     * (Ivy, Run #3 Lane 1b): ExoPlayer buffers a queued media item
     * ahead of the playhead, so the next clip in the feed stands
     * warm before the member swipes to it. The window is exactly
     * two items — the clip and its successor, never a speculative
     * binge down the feed. [nextAddress] is null at the feed's end.
     */
    fun playClip(address: String, nextAddress: String?, title: String, subtitle: String) {
        _state.value = UiState(
            now = NowPlaying(title = title, subtitle = subtitle, kind = Kind.VIDEO, live = false),
        )
        val items = listOfNotNull(address, nextAddress).map { MediaItem.fromUri(it) }
        player.setMediaItems(items)
        player.prepare()
        player.play()
        ContextCompat.startForegroundService(
            appContext,
            Intent(appContext, PlaybackService::class.java),
        )
        ticker.removeCallbacks(tick)
        ticker.post(tick)
    }

    fun toggle() {
        if (player.isPlaying) player.pause() else player.play()
    }

    fun seekTo(positionMs: Long) {
        player.seekTo(positionMs.coerceAtLeast(0))
        publishProgress()
    }

    fun seekBy(deltaMs: Long) {
        seekTo(player.currentPosition + deltaMs)
    }

    fun stop() {
        player.stop()
        player.clearMediaItems()
        _state.value = UiState()
        ticker.removeCallbacks(tick)
        appContext.stopService(Intent(appContext, PlaybackService::class.java))
    }
}
