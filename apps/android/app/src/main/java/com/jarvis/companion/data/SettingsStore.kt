package com.jarvis.companion.data

import android.content.Context
import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.booleanPreferencesKey
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.emptyPreferences
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import com.jarvis.companion.util.normalizeBaseUrl
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import java.io.IOException

data class AppSettings(
    val baseUrl: String = DEFAULT_BASE_URL,
    val bridgeToken: String = "",
    val model: String = "",
    val pulseEnabled: Boolean = true,
    val notificationsEnabled: Boolean = true,
) {
    companion object {
        const val DEFAULT_BASE_URL = "http://10.0.2.2:17890"
    }
}

private val Context.jarvisDataStore: DataStore<Preferences> by preferencesDataStore("jarvis_settings")

class SettingsStore(
    context: Context,
    scope: CoroutineScope,
) {
    private val dataStore = context.applicationContext.jarvisDataStore
    private val _settings = MutableStateFlow(AppSettings())
    val settings: StateFlow<AppSettings> = _settings.asStateFlow()

    init {
        scope.launch {
            dataStore.data
                .catch { e ->
                    if (e is IOException) emit(emptyPreferences()) else throw e
                }
                .map { prefs ->
                    AppSettings(
                        baseUrl = normalizeBaseUrl(prefs[KEY_BASE_URL] ?: AppSettings.DEFAULT_BASE_URL),
                        bridgeToken = prefs[KEY_BRIDGE_TOKEN] ?: "",
                        model = prefs[KEY_MODEL] ?: "",
                        pulseEnabled = prefs[KEY_PULSE] ?: true,
                        notificationsEnabled = prefs[KEY_NOTIFICATIONS] ?: true,
                    )
                }
                .collect { _settings.value = it }
        }
    }

    suspend fun setBaseUrl(value: String) {
        dataStore.edit { it[KEY_BASE_URL] = normalizeBaseUrl(value) }
    }

    suspend fun setBridgeToken(value: String) {
        dataStore.edit { it[KEY_BRIDGE_TOKEN] = value.trim() }
    }

    suspend fun setModel(value: String) {
        dataStore.edit { it[KEY_MODEL] = value.trim() }
    }

    suspend fun setPulseEnabled(enabled: Boolean) {
        dataStore.edit { it[KEY_PULSE] = enabled }
    }

    suspend fun setNotificationsEnabled(enabled: Boolean) {
        dataStore.edit { it[KEY_NOTIFICATIONS] = enabled }
    }

    suspend fun clear() {
        dataStore.edit { it.clear() }
    }

    private companion object {
        val KEY_BASE_URL = stringPreferencesKey("bridge_base_url")
        val KEY_BRIDGE_TOKEN = stringPreferencesKey("bridge_token")
        val KEY_MODEL = stringPreferencesKey("selected_model")
        val KEY_PULSE = booleanPreferencesKey("pulse_enabled")
        val KEY_NOTIFICATIONS = booleanPreferencesKey("notifications_enabled")
    }
}
