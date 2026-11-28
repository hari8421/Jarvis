package com.jarvis.companion.api

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement

/** Wire types mirroring packages/contracts/openapi.yaml (bridge version 0.1.0). */

@Serializable
enum class ProviderKind {
    @SerialName("auto")
    AUTO,

    @SerialName("ollama")
    OLLAMA,

    @SerialName("lm_studio")
    LM_STUDIO,

    @SerialName("none")
    NONE,
}

@Serializable
enum class ModelProvider {
    @SerialName("ollama")
    OLLAMA,

    @SerialName("lm_studio")
    LM_STUDIO,
}

@Serializable
data class Health(
    val status: String,
    val version: String,
)

@Serializable
data class ModelsResponse(
    val provider: ProviderKind,
    val models: List<ModelInfo> = emptyList(),
)

@Serializable
data class ModelInfo(
    val id: String,
    val provider: ModelProvider,
    val name: String,
    val size: String? = null,
)

@Serializable
data class ChatMessage(
    val role: String,
    val content: String,
)

@Serializable
data class ChatRequest(
    val messages: List<ChatMessage>,
    val model: String? = null,
    val provider: ProviderKind? = null,
)

@Serializable
data class ActionRequired(
    val id: String,
    val tool: String,
    val description: String,
)

@Serializable
data class ChatResponse(
    val message: ChatMessage,
    @SerialName("action_required")
    val actionRequired: ActionRequired? = null,
    val model: String? = null,
    val provider: String? = null,
)

@Serializable
data class Task(
    val id: String,
    val title: String,
    val notes: String? = null,
    @SerialName("due_at")
    val dueAt: String? = null,
    val completed: Boolean,
    @SerialName("created_at")
    val createdAt: String,
    val recurrence: String? = null,
    val execute: Boolean = false,
    @SerialName("last_run_at")
    val lastRunAt: String? = null,
    @SerialName("last_output")
    val lastOutput: String? = null,
    @SerialName("last_error")
    val lastError: String? = null,
)

@Serializable
data class CreateTaskRequest(
    val title: String,
    val notes: String? = null,
    @SerialName("due_at")
    val dueAt: String? = null,
    val recurrence: String? = null,
    val execute: Boolean? = null,
)

@Serializable
data class Reminder(
    val id: String,
    @SerialName("task_id")
    val taskId: String? = null,
    val title: String,
    @SerialName("remind_at")
    val remindAt: String,
    val delivered: Boolean,
    val recurrence: String? = null,
)

@Serializable
data class CreateReminderRequest(
    @SerialName("task_id")
    val taskId: String? = null,
    val title: String,
    @SerialName("remind_at")
    val remindAt: String? = null,
    val recurrence: String? = null,
)

@Serializable
data class NewsItem(
    val title: String,
    val url: String,
    val score: Int? = null,
    @SerialName("age_hours")
    val ageHours: Double? = null,
    val source: String? = null,
)

@Serializable
data class ScrapeRequest(
    val url: String,
)

@Serializable
data class ScrapeResult(
    val url: String,
    @SerialName("final_url")
    val finalUrl: String? = null,
    val title: String? = null,
    val description: String? = null,
    val text: String,
    val truncated: Boolean? = null,
)

@Serializable
data class PulseItem(
    val kind: String,
    val title: String,
    val body: String,
    @SerialName("action_label")
    val actionLabel: String? = null,
)

@Serializable
data class PendingAction(
    val id: String,
    val tool: String,
    val args: JsonElement? = null,
    val description: String,
    @SerialName("expires_at")
    val expiresAt: String,
)

@Serializable
data class ActionResult(
    val ok: Boolean,
    val message: String,
)

@Serializable
data class OkResponse(
    val ok: Boolean,
)

@Serializable
data class SettingsDto(
    val provider: ProviderKind? = null,
    @SerialName("ollama_base_url")
    val ollamaBaseUrl: String? = null,
    @SerialName("lm_studio_base_url")
    val lmStudioBaseUrl: String? = null,
    val model: String? = null,
    @SerialName("pulse_seconds")
    val pulseSeconds: Int? = null,
    val notifications: Boolean? = null,
    val autostart: Boolean? = null,
    @SerialName("bridge_port")
    val bridgePort: Int? = null,
    @SerialName("bridge_expose_lan")
    val bridgeExposeLan: Boolean? = null,
    @SerialName("bridge_token")
    val bridgeToken: String? = null,
)

@Serializable
data class SystemInfo(
    val os: String,
    val arch: String,
    val hostname: String,
    @SerialName("memory_mb")
    val memoryMb: Int? = null,
)

/** Error envelope returned by 400/404/503 responses. */
@Serializable
data class Error(
    val error: String,
)
