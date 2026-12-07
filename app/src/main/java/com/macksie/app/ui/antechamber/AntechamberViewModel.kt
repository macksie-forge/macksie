package com.macksie.app.ui.antechamber

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.macksie.app.auth.AuthRepository
import com.macksie.app.auth.Tongue
import com.macksie.app.seeds.AnswerKind
import com.macksie.app.seeds.EntryState
import com.macksie.app.seeds.Placement
import com.macksie.app.seeds.Seed
import com.macksie.app.seeds.SeedsRepository
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/**
 * The antechamber: the last step of the door. First the ritual's
 * first question — "How do you speak?" — answered with one of the
 * seven tongues; only then the inviter's seeds, one at a time, in
 * gift order, until the third answer is given and the server says
 * ENTERED. Nothing else in the world is reachable from here — the
 * root renders this screen *instead of* the butterfly while the
 * member's entry state is SEEDED.
 */
class AntechamberViewModel(
    private val seeds: SeedsRepository,
    private val auth: AuthRepository,
) : ViewModel() {

    data class UiState(
        val loading: Boolean = true,
        /** The member's tongue, once known; null while unanswered. */
        val tongue: Tongue? = null,
        /** True once the first question is behind the member: they
         *  answered it, already had a tongue, or it could not be read
         *  (a stopped server must not trap anyone on a question). */
        val tongueStepDone: Boolean = false,
        val tongueBusy: Boolean = false,
        val waiting: List<Seed> = emptyList(),
        /** Index of the seed on the stone now: the first unanswered. */
        val index: Int = 0,
        val busy: Boolean = false,
        val error: String? = null,
        val entered: Boolean = false,
        /** The placement spoken at entry, carried from the third
         *  answer's outcome; null until the door opens. */
        val placement: Placement? = null,
    )

    private val _state = MutableStateFlow(UiState())
    val state: StateFlow<UiState> = _state.asStateFlow()

    init {
        load()
    }

    fun load() {
        _state.update { it.copy(loading = true, error = null) }
        viewModelScope.launch {
            // The tongue step is scratched (founder ruling
            // 2026-11-28): the door no longer asks "How do you
            // speak?" — the one language is the symbol set, and
            // Du's lesson at the butterfly teaches it. A tongue
            // recorded earlier still rides along as history and
            // is shown, never asked for again.
            val spoken = runCatching { auth.currentTongue() }.getOrNull()
            _state.update {
                it.copy(
                    tongue = spoken,
                    tongueStepDone = true,
                )
            }
            runCatching { seeds.pendingSeeds() }
                .onSuccess { waiting ->
                    _state.update {
                        it.copy(
                            loading = false,
                            waiting = waiting,
                            index = waiting.indexOfFirst { seed -> seed.answer == null }
                                .coerceAtLeast(0),
                            entered = waiting.isNotEmpty() &&
                                waiting.all { seed -> seed.answer != null },
                        )
                    }
                }
                .onFailure { error ->
                    _state.update {
                        it.copy(
                            loading = false,
                            error = error.message ?: "Your questions could not be loaded. Check your connection and try again.",
                        )
                    }
                }
        }
    }

    /** One tap answers "How do you speak?" — then the seeds follow. */
    fun chooseTongue(tongue: Tongue) {
        if (_state.value.tongueBusy || _state.value.tongueStepDone) return
        _state.update { it.copy(tongueBusy = true, error = null) }
        viewModelScope.launch {
            runCatching { auth.setTongue(tongue) }
                .onSuccess { result ->
                    when (result) {
                        is AuthRepository.TongueResult.Spoken ->
                            _state.update {
                                it.copy(
                                    tongueBusy = false,
                                    tongue = result.tongue,
                                    tongueStepDone = true,
                                )
                            }
                        is AuthRepository.TongueResult.Rejected ->
                            _state.update {
                                it.copy(tongueBusy = false, error = result.message)
                            }
                    }
                }
                .onFailure { error ->
                    _state.update {
                        it.copy(
                            tongueBusy = false,
                            error = error.message ?: "The answer was not taken.",
                        )
                    }
                }
        }
    }

    fun answerCurrent(text: String) {
        val current = _state.value
        val seed = current.waiting.getOrNull(current.index) ?: return
        if (current.busy || seed.answer != null) return
        if (text.isBlank()) {
            _state.update { it.copy(error = "An answer is owed. Even a short one.") }
            return
        }
        _state.update { it.copy(busy = true, error = null) }
        viewModelScope.launch {
            runCatching {
                seeds.answer(seed.seedId, AnswerKind.TEXT, text.trim())
            }.onSuccess { outcome ->
                if (outcome.state == EntryState.ENTERED) {
                    _state.update {
                        it.copy(busy = false, entered = true, placement = outcome.placement)
                    }
                } else {
                    load()
                    _state.update { it.copy(busy = false) }
                }
            }.onFailure { error ->
                _state.update {
                    it.copy(
                        busy = false,
                        error = error.message ?: "The answer was not taken.",
                    )
                }
            }
        }
    }
}
