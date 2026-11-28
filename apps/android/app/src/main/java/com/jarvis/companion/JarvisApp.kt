package com.jarvis.companion

import android.app.Application
import com.jarvis.companion.api.ApiClient
import com.jarvis.companion.api.JarvisApi
import com.jarvis.companion.data.JarvisDatabase
import com.jarvis.companion.data.SettingsStore
import com.jarvis.companion.data.toEntity
import com.jarvis.companion.notifications.Notifications
import com.jarvis.companion.notifications.ReminderWorker
import com.jarvis.companion.repository.JarvisRepository
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.serialization.json.Json
import java.time.Duration
import java.time.Instant

/** Manual dependency injection for Phase 1 — no Hilt. */
class JarvisApp : Application() {
    val appScope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    lateinit var settingsStore: SettingsStore
        private set
    lateinit var apiClient: ApiClient
        private set
    lateinit var repository: JarvisRepository
        private set

    override fun onCreate() {
        super.onCreate()
        Notifications.createChannel(this)

        val json = Json {
            ignoreUnknownKeys = true
            isLenient = true
            encodeDefaults = false
            explicitNulls = false
        }
        val settings = SettingsStore(this, appScope)
        val api = ApiClient(
            json = json,
            baseUrlProvider = { settings.settings.value.baseUrl },
            tokenProvider = { settings.settings.value.bridgeToken },
        )

        settingsStore = settings
        apiClient = api
        repository = JarvisRepository(
            api = JarvisApi(api),
            database = JarvisDatabase.get(this),
            settings = settings,
        )

        appScope.launch {
            if (!settings.settings.value.notificationsEnabled) return@launch
            runCatching { repository.reminders() }
                .onSuccess { reminders ->
                    val now = Instant.now()
                    reminders.filter { !it.delivered }.forEach { reminder ->
                        val remindAt = runCatching { Instant.parse(reminder.remindAt) }.getOrNull()
                            ?: return@forEach
                        val delay = maxOf(0L, Duration.between(now, remindAt).toMillis())
                        ReminderWorker.enqueue(this@JarvisApp, reminder.toEntity(), delay)
                    }
                }
        }
    }

    override fun onTerminate() {
        apiClient.close()
        appScope.cancel()
        super.onTerminate()
    }
}
