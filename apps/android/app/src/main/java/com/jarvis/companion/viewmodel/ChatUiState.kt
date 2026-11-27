package com.jarvis.companion.viewmodel

import com.jarvis.companion.api.ActionRequired
import com.jarvis.companion.api.ChatMessage
import com.jarvis.companion.api.ModelInfo

data class ChatUiState(
    val messages: List<ChatMessage> = emptyList(),
    val pendingAction: ActionRequired? = null,
    val models: List<ModelInfo> = emptyList(),
    val selectedModel: String = "",
    val isSending: Boolean = false,
    val error: String? = null,
    val offline: Boolean = false,
)

fun ChatUiState.withMessage(message: ChatMessage): ChatUiState =
    copy(messages = messages + message)
