package com.jarvis.companion.repository

import com.jarvis.companion.api.ActionResult
import com.jarvis.companion.api.ChatRequest
import com.jarvis.companion.api.ChatResponse
import com.jarvis.companion.api.CreateReminderRequest
import com.jarvis.companion.api.CreateTaskRequest
import com.jarvis.companion.api.Health
import com.jarvis.companion.api.JarvisApi
import com.jarvis.companion.api.ModelsResponse
import com.jarvis.companion.api.NewsItem
import com.jarvis.companion.api.OkResponse
import com.jarvis.companion.api.PendingAction
import com.jarvis.companion.api.PulseItem
import com.jarvis.companion.api.Reminder
import com.jarvis.companion.api.ScrapeResult
import com.jarvis.companion.api.SettingsDto
import com.jarvis.companion.api.SystemInfo
import com.jarvis.companion.api.Task
import com.jarvis.companion.data.JarvisDatabase
import com.jarvis.companion.data.SettingsStore
import com.jarvis.companion.data.toDto
import com.jarvis.companion.data.toEntity
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.map

/**
 * Single entry point for screens. Tasks are observed from Room so they remain
 * readable when the bridge is unreachable; bridge calls refresh the cache.
 */
class JarvisRepository(
    private val api: JarvisApi,
    private val database: JarvisDatabase,
    private val settings: SettingsStore,
) {
    val tasks: Flow<List<Task>> = database.taskDao().observeTasks()
        .map { entities -> entities.map { it.toDto() } }

    suspend fun health(): Health = api.health()

    suspend fun models(): ModelsResponse = api.models()

    suspend fun chat(request: ChatRequest): ChatResponse = api.chat(request)

    suspend fun refreshTasks() {
        val remote = api.tasks()
        database.taskDao().upsertAll(remote.map { it.toEntity() })
    }

    suspend fun createTask(
        title: String,
        notes: String? = null,
        dueAt: String? = null,
        recurrence: String? = null,
        execute: Boolean? = null,
    ): Task {
        val created = api.createTask(
            CreateTaskRequest(
                title = title,
                notes = notes?.takeIf { it.isNotBlank() },
                dueAt = dueAt?.takeIf { it.isNotBlank() },
                recurrence = recurrence?.takeIf { it.isNotBlank() },
                execute = execute,
            ),
        )
        database.taskDao().upsertAll(listOf(created.toEntity()))
        return created
    }

    suspend fun completeTask(id: String): Task {
        val completed = api.completeTask(id)
        database.taskDao().upsertAll(listOf(completed.toEntity()))
        return completed
    }

    suspend fun reminders(): List<Reminder> {
        val remote = api.reminders()
        database.reminderDao().upsertAll(remote.map { it.toEntity() })
        return remote
    }

    suspend fun createReminder(
        title: String,
        remindAt: String? = null,
        taskId: String? = null,
        recurrence: String? = null,
    ): Reminder {
        val created = api.createReminder(
            CreateReminderRequest(
                taskId = taskId,
                title = title,
                remindAt = remindAt?.takeIf { it.isNotBlank() },
                recurrence = recurrence?.takeIf { it.isNotBlank() },
            ),
        )
        database.reminderDao().upsertAll(listOf(created.toEntity()))
        return created
    }

    suspend fun news(limit: Int = 8): List<NewsItem> = api.news(limit)

    suspend fun scrape(url: String): ScrapeResult = api.scrape(url)

    suspend fun pulse(): PulseItem = api.pulse()

    suspend fun actions(): List<PendingAction> = api.actions()

    suspend fun approveAction(id: String): ActionResult = api.approveAction(id)

    suspend fun denyAction(id: String): OkResponse = api.denyAction(id)

    suspend fun bridgeSettings(): SettingsDto = api.settings()

    suspend fun updateBridgeSettings(value: SettingsDto): SettingsDto = api.updateSettings(value)

    suspend fun systemInfo(): SystemInfo = api.systemInfo()

    suspend fun clearLocalData() {
        database.taskDao().clear()
        database.reminderDao().clear()
        settings.clear()
    }
}
