package com.jarvis.companion.api

import io.ktor.http.HttpMethod
import io.ktor.http.path

/** Thin, exhaustive client for the endpoints declared in openapi.yaml. */
class JarvisApi(private val apiClient: ApiClient) {

    suspend fun health(): Health = apiClient.request {
        url { path("health") }
    }

    suspend fun models(): ModelsResponse = apiClient.request {
        url { path("api", "models") }
    }

    suspend fun chat(request: ChatRequest): ChatResponse = apiClient.request {
        method = HttpMethod.Post
        url { path("api", "chat") }
        setJsonBody(apiClient.json, request)
    }

    suspend fun tasks(): List<Task> = apiClient.request {
        url { path("api", "tasks") }
    }

    suspend fun createTask(request: CreateTaskRequest): Task = apiClient.request {
        method = HttpMethod.Post
        url { path("api", "tasks") }
        setJsonBody(apiClient.json, request)
    }

    suspend fun completeTask(id: String): Task = apiClient.request {
        method = HttpMethod.Post
        url { path("api", "tasks", id, "complete") }
    }

    suspend fun reminders(): List<Reminder> = apiClient.request {
        url { path("api", "reminders") }
    }

    suspend fun createReminder(request: CreateReminderRequest): Reminder = apiClient.request {
        method = HttpMethod.Post
        url { path("api", "reminders") }
        setJsonBody(apiClient.json, request)
    }

    suspend fun news(limit: Int = 8): List<NewsItem> = apiClient.request {
        url {
            path("api", "news")
            parameters.append("limit", limit.toString())
        }
    }

    suspend fun scrape(url: String): ScrapeResult = apiClient.request {
        method = HttpMethod.Post
        url { path("api", "scrape") }
        setJsonBody(apiClient.json, ScrapeRequest(url = url))
    }

    suspend fun pulse(): PulseItem = apiClient.request {
        url { path("api", "pulse") }
    }

    suspend fun actions(): List<PendingAction> = apiClient.request {
        url { path("api", "actions") }
    }

    suspend fun approveAction(id: String): ActionResult = apiClient.request {
        method = HttpMethod.Post
        url { path("api", "actions", id, "approve") }
    }

    suspend fun denyAction(id: String): OkResponse = apiClient.request {
        method = HttpMethod.Post
        url { path("api", "actions", id, "deny") }
    }

    suspend fun settings(): SettingsDto = apiClient.request {
        url { path("api", "settings") }
    }

    suspend fun updateSettings(settings: SettingsDto): SettingsDto = apiClient.request {
        method = HttpMethod.Put
        url { path("api", "settings") }
        setJsonBody(apiClient.json, settings)
    }

    suspend fun systemInfo(): SystemInfo = apiClient.request {
        url { path("api", "system-info") }
    }
}
