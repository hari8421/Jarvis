package com.jarvis.companion.viewmodel

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.jarvis.companion.api.ActionRequired
import com.jarvis.companion.api.ChatMessage
import com.jarvis.companion.api.ChatRequest
import com.jarvis.companion.api.ModelInfo
import com.jarvis.companion.data.SettingsStore
import com.jarvis.companion.repository.JarvisRepository
import com.jarvis.companion.util.ApiException
import com.jarvis.companion.util.friendlyMessage
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

class ChatViewModel(
    private val repository: JarvisRepository,
    private val settings: SettingsStore,
) : ViewModel() {
    private val _uiState = MutableStateFlow(ChatUiState())
    val uiState: StateFlow<ChatUiState> = _uiState.asStateFlow()

    init {
        viewModelScope.launch {
            settings.settings.collect { value ->
                _uiState.update { it.copy(selectedModel = value.model) }
            }
        }
        refreshModels()
    }

    fun refreshModels() {
        viewModelScope.launch {
            try {
                val result = repository.models()
                _uiState.update {
                    it.copy(models = result.models, offline = false, error = null)
                }
            } catch (e: Exception) {
                _uiState.update {
                    it.copy(offline = e is ApiException, error = e.friendlyMessage())
                }
            }
        }
    }

    fun selectModel(id: String) {
        viewModelScope.launch {
            settings.setModel(id)
            _uiState.update { it.copy(selectedModel = id) }
        }
    }

    fun send(text: String) {
        val message = text.trim()
        if (message.isEmpty() || _uiState.value.isSending) return

        viewModelScope.launch {
            _uiState.update { state ->
                state
                    .withMessage(ChatMessage(role = "user", content = message))
                    .copy(isSending = true, error = null, offline = false)
            }
            try {
                val request = ChatRequest(
                    messages = _uiState.value.messages,
                    model = _uiState.value.selectedModel.takeIf { it.isNotBlank() },
                )
                val response = repository.chat(request)
                _uiState.update { state ->
                    state
                        .withMessage(response.message)
                        .copy(
                            pendingAction = response.actionRequired,
                            isSending = false,
                            offline = false,
                        )
                }
            } catch (e: Exception) {
                _uiState.update { state ->
                    state
                        .withMessage(
                            ChatMessage(
                                role = "assistant",
                                content = "Bridge offline. Check the address in Settings and try again.",
                            ),
                        )
                        .copy(isSending = false, offline = e is ApiException, error = e.friendlyMessage())
                }
            }
        }
    }

    fun approve() {
        val action = _uiState.value.pendingAction ?: return
        viewModelScope.launch {
            _uiState.update { it.copy(isSending = true, error = null) }
            try {
                val result = repository.approveAction(action.id)
                _uiState.update { state ->
                    state
                        .withMessage(ChatMessage(role = "assistant", content = result.message))
                        .copy(pendingAction = null, isSending = false, offline = false)
                }
            } catch (e: Exception) {
                reportActionFailure(e)
            }
        }
    }

    fun deny() {
        val action = _uiState.value.pendingAction ?: return
        viewModelScope.launch {
            _uiState.update { it.copy(isSending = true, error = null) }
            try {
                repository.denyAction(action.id)
                _uiState.update { state ->
                    state
                        .withMessage(ChatMessage(role = "assistant", content = "Action denied."))
                        .copy(pendingAction = null, isSending = false, offline = false)
                }
            } catch (e: Exception) {
                reportActionFailure(e)
            }
        }
    }

    private fun reportActionFailure(e: Exception) {
        _uiState.update { state ->
            state.copy(
                pendingAction = null,
                isSending = false,
                offline = e is ApiException,
                error = e.friendlyMessage(),
            )
        }
    }
}
