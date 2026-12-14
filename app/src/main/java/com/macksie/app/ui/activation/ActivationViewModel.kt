package com.macksie.app.ui.activation

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.macksie.app.auth.ActivationTicket
import com.macksie.app.auth.AuthRepository
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/**
 * The door, as a state machine (founder's flow, confirmed 2026-11-27 21:32):
 *
 *   SECRET  — account name (dame.macksie) + the activation word
 *   PASSWORD — forced: set the first real password before anything else
 *   EMAIL   — a backup email for recovery
 *   DONE    — a session exists; the root swaps this screen for the butterfly
 *
 * The word is an activation code, not a password (brief §4.2): it redeems
 * once, here, and never signs anyone in.
 */
class ActivationViewModel(
    private val auth: AuthRepository,
    /** A pass already opened (a file or link): the door starts at the
     *  password, the secret step is behind it. */
    openedTicket: ActivationTicket? = null,
) : ViewModel() {

    enum class Step { SECRET, PASSWORD, EMAIL, DONE }

    data class UiState(
        val step: Step = Step.SECRET,
        val accountName: String = "",
        val busy: Boolean = false,
        val error: String? = null,
        /** The Granted Bridge's sealed note, when this entrant
         *  carries one (Slice 4): pasted by hand, or laid in the
         *  hand at the Bridge's reveal and picked up here. It
         *  rides to the completion and is never stored. */
        val claim: String = "",
    )

    private val _state = MutableStateFlow(
        UiState(
            step = if (openedTicket != null) Step.PASSWORD else Step.SECRET,
            accountName = openedTicket?.accountName ?: "",
            claim = com.macksie.app.troll.ClaimHand.take() ?: "",
        )
    )
    val state: StateFlow<UiState> = _state.asStateFlow()

    private var ticket: ActivationTicket? = openedTicket
    private var pendingPassword: String? = null

    /** The entrant edits the sealed note they carry, if any. */
    fun setClaim(text: String) {
        _state.update { it.copy(claim = text) }
    }

    fun submitSecret(username: String, code: String) {
        if (_state.value.busy) return
        _state.update { it.copy(busy = true, error = null) }
        viewModelScope.launch {
            when (val result = auth.activate(username, code)) {
                is AuthRepository.ActivateResult.Accepted -> {
                    ticket = result.ticket
                    _state.update {
                        it.copy(
                            step = Step.PASSWORD,
                            accountName = result.ticket.accountName,
                            busy = false,
                        )
                    }
                }
                is AuthRepository.ActivateResult.Rejected ->
                    _state.update { it.copy(busy = false, error = result.message) }
            }
        }
    }

    fun submitPassword(password: String, confirmation: String) {
        if (_state.value.busy) return
        if (password != confirmation) {
            _state.update { it.copy(error = "The two secrets do not match.") }
            return
        }
        // Local policy check first so the error is instant; the repository
        // (and later the server) checks again.
        com.macksie.app.auth.PasswordPolicy.check(password, _state.value.accountName)?.let { msg ->
            _state.update { it.copy(error = msg) }
            return
        }
        pendingPassword = password
        _state.update { it.copy(step = Step.EMAIL, error = null) }
    }

    fun submitEmail(email: String) {
        val t = ticket ?: run {
            _state.update { it.copy(step = Step.SECRET, error = "Begin again.") }
            return
        }
        val pw = pendingPassword ?: run {
            _state.update { it.copy(step = Step.PASSWORD, error = "Set the secret again.") }
            return
        }
        if (_state.value.busy) return
        _state.update { it.copy(busy = true, error = null) }
        val claim = _state.value.claim.trim().ifBlank { null }
        viewModelScope.launch {
            when (val result = auth.completeActivation(t, pw, email, claim)) {
                is AuthRepository.CompleteResult.SignedIn -> {
                    pendingPassword = null
                    ticket = null
                    _state.update { it.copy(step = Step.DONE, busy = false) }
                }
                is AuthRepository.CompleteResult.Rejected ->
                    _state.update { it.copy(busy = false, error = result.message) }
            }
        }
    }
}
