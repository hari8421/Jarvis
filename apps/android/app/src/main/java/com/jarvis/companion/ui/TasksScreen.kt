package com.jarvis.companion.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.Checkbox
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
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
import com.jarvis.companion.viewmodel.TasksViewModel

@Composable
fun TasksScreen(viewModel: TasksViewModel) {
    val tasks by viewModel.tasks.collectAsStateWithLifecycle()
    val state by viewModel.uiState.collectAsStateWithLifecycle()
    var title by remember { mutableStateOf("") }
    var notes by remember { mutableStateOf("") }
    var dueAt by remember { mutableStateOf("") }
    var recurrence by remember { mutableStateOf("") }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text("Tasks", style = MaterialTheme.typography.headlineSmall)
            TextButton(onClick = { viewModel.refresh() }) { Text("Refresh") }
        }

        if (state.offline || state.error != null) {
            Text(
                state.error ?: "Bridge offline — showing cached tasks.",
                color = MaterialTheme.colorScheme.error,
            )
        }

        LazyColumn(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            items(tasks) { task ->
                Card(modifier = Modifier.fillMaxWidth()) {
                    Row(
                        modifier = Modifier.padding(12.dp),
                        verticalAlignment = Alignment.Top,
                    ) {
                        Checkbox(
                            checked = task.completed,
                            onCheckedChange = { checked ->
                                if (checked && !task.completed) viewModel.complete(task.id)
                            },
                        )
                        Column(Modifier.padding(start = 8.dp)) {
                            Text(
                                task.title,
                                style = MaterialTheme.typography.bodyLarge,
                            )
                            task.notes?.takeIf { it.isNotBlank() }?.let { Text(it) }
                            task.dueAt?.let { Text("Due: $it", style = MaterialTheme.typography.labelSmall) }
                            task.recurrence?.let { Text("Repeats: $it", style = MaterialTheme.typography.labelSmall) }
                        }
                    }
                }
            }
        }

        OutlinedTextField(
            value = title,
            onValueChange = { title = it },
            modifier = Modifier.fillMaxWidth(),
            label = { Text("New task") },
            singleLine = true,
        )
        OutlinedTextField(
            value = notes,
            onValueChange = { notes = it },
            modifier = Modifier.fillMaxWidth(),
            label = { Text("Notes (optional)") },
            singleLine = true,
        )
        OutlinedTextField(
            value = dueAt,
            onValueChange = { dueAt = it },
            modifier = Modifier.fillMaxWidth(),
            label = { Text("Due at — RFC3339 (optional)") },
            singleLine = true,
        )
        OutlinedTextField(
            value = recurrence,
            onValueChange = { recurrence = it },
            modifier = Modifier.fillMaxWidth(),
            label = { Text("Repeat — e.g. every hour (optional)") },
            singleLine = true,
        )
        Button(
            onClick = {
                viewModel.add(title, notes, dueAt, recurrence)
                title = ""
                notes = ""
                dueAt = ""
                recurrence = ""
            },
            modifier = Modifier.align(Alignment.End),
            enabled = title.isNotBlank(),
        ) {
            Text("Add task")
        }
    }
}
