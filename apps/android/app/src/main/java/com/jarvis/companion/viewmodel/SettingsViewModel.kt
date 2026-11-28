package com.jarvis.companion.viewmodel

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.jarvis.companion.data.AppSettings
import com.jarvis.companion.data.SettingsStore
import com.jarvis.companion.repository.JarvisRepository
import com.jarvis.companion.util.ApiException
import com.jarvis.companion.util.friendlyMessage
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

data class SettingsUiState(
    val settings: AppSettings = AppSettings(),
    val isTesting: Boolean = false,
    val connectionStatus: String? = null,
    val error: String? = null,
)

class SettingsViewModel(
    private val repository: JarvisRepository,
    private val settingsStore: SettingsStore,
) : ViewModel() {
    private val _uiState = MutableStateFlow(SettingsUiState())
    val uiState: StateFlow<SettingsUiState> = _uiState.asStateFlow()

    init {
        viewModelScope.launch {
            settingsStore.settings.collect { value ->
                _uiState.update { it.copy(settings = value) }
            }
        }
    }

    fun setBaseUrl(value: String) {
        viewModelScope.launch { settingsStore.setBaseUrl(value) }
    }

    fun setBridgeToken(value: String) {
        viewModelScope.launch { settingsStore.setBridgeToken(value) }
    }

    fun setModel(value: String) {
        viewModelScope.launch { settingsStore.setModel(value) }
    }

    fun setPulseEnabled(enabled: Boolean) {
        viewModelScope.launch { settingsStore.setPulseEnabled(enabled) }
    }

    fun setNotificationsEnabled(enabled: Boolean) {
        viewModelScope.launch { settingsStore.setNotificationsEnabled(enabled) }
    }

    fun testConnection() {
        viewModelScope.launch {
            _uiState.update { it.copy(isTesting = true, connectionStatus = null, error = null) }
            try {
                // /health is intentionally unauthenticated, so it cannot
                // validate the pairing token. /api/models can.
                val models = repository.models()
                _uiState.update {
                    it.copy(
                        isTesting = false,
                        connectionStatus = "Connected — bridge reachable (${models.provider})",
                        error = null,
                    )
                }
            } catch (e: Exception) {
                _uiState.update {
                    it.copy(
                        isTesting = false,
                        connectionStatus = if (e is ApiException) "Bridge offline" else null,
                        error = e.friendlyMessage(),
                    )
                }
            }
        }
    }

    fun clearLocalData() {
        viewModelScope.launch { repository.clearLocalData() }
    }
}
