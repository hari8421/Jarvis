package com.jarvis.companion.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.jarvis.companion.viewmodel.SettingsViewModel

@Composable
fun SettingsScreen(viewModel: SettingsViewModel) {
    val state by viewModel.uiState.collectAsStateWithLifecycle()
    var urlDraft by remember(state.settings.baseUrl) {
        mutableStateOf(state.settings.baseUrl)
    }
    var tokenDraft by remember(state.settings.bridgeToken) {
        mutableStateOf(state.settings.bridgeToken)
    }
    var modelDraft by remember(state.settings.model) {
        mutableStateOf(state.settings.model)
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text("Settings", style = MaterialTheme.typography.headlineSmall)

        OutlinedTextField(
            value = urlDraft,
            onValueChange = { urlDraft = it },
            modifier = Modifier.fillMaxWidth(),
            label = { Text("Bridge base URL") },
            supportingText = { Text("Emulator: http://10.0.2.2:17890 · Device: your computer's LAN IP") },
            singleLine = true,
        )
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Button(onClick = { viewModel.setBaseUrl(urlDraft) }) { Text("Save URL") }
            Button(onClick = { viewModel.testConnection() }, enabled = !state.isTesting) {
                Text(if (state.isTesting) "Testing..." else "Test connection")
            }
        }

        OutlinedTextField(
            value = tokenDraft,
            onValueChange = { tokenDraft = it },
            modifier = Modifier.fillMaxWidth(),
            label = { Text("Bridge pairing token") },
            supportingText = { Text("Required only when LAN exposure is enabled on the desktop hub.") },
            singleLine = true,
        )
        TextButton(onClick = { viewModel.setBridgeToken(tokenDraft) }) { Text("Save token") }

        OutlinedTextField(
            value = modelDraft,
            onValueChange = { modelDraft = it },
            modifier = Modifier.fillMaxWidth(),
            label = { Text("Selected model id") },
            supportingText = { Text("Leave empty to use the bridge default. See /api/models for ids.") },
            singleLine = true,
        )
        TextButton(onClick = { viewModel.setModel(modelDraft) }) { Text("Save model") }

        SettingToggle(
            label = "Pulse cards",
            checked = state.settings.pulseEnabled,
            onCheckedChange = { viewModel.setPulseEnabled(it) },
        )
        SettingToggle(
            label = "Notifications",
            checked = state.settings.notificationsEnabled,
            onCheckedChange = { viewModel.setNotificationsEnabled(it) },
        )

        state.connectionStatus?.let { Text(it, color = MaterialTheme.colorScheme.primary) }
        state.error?.let { Text(it, color = MaterialTheme.colorScheme.error) }

        TextButton(onClick = { viewModel.clearLocalData() }) { Text("Clear local data") }
    }
}

@Composable
private fun SettingToggle(
    label: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(label)
        Switch(checked = checked, onCheckedChange = onCheckedChange)
    }
}
