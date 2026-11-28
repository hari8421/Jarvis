package com.jarvis.companion.viewmodel

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.jarvis.companion.api.Task
import com.jarvis.companion.repository.JarvisRepository
import com.jarvis.companion.util.ApiException
import com.jarvis.companion.util.friendlyMessage
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

data class TasksUiState(
    val isRefreshing: Boolean = false,
    val offline: Boolean = false,
    val error: String? = null,
)

class TasksViewModel(private val repository: JarvisRepository) : ViewModel() {
    val tasks: StateFlow<List<Task>> = repository.tasks.stateIn(
        scope = viewModelScope,
        started = SharingStarted.WhileSubscribed(5_000),
        initialValue = emptyList(),
    )

    private val _uiState = MutableStateFlow(TasksUiState())
    val uiState: StateFlow<TasksUiState> = _uiState.asStateFlow()

    init {
        refresh()
    }

    fun refresh() {
        viewModelScope.launch {
            _uiState.update { it.copy(isRefreshing = true) }
            try {
                repository.refreshTasks()
                _uiState.update { it.copy(isRefreshing = false, offline = false, error = null) }
            } catch (e: Exception) {
                _uiState.update {
                    it.copy(
                        isRefreshing = false,
                        offline = e is ApiException,
                        error = "Showing cached tasks — ${e.friendlyMessage()}",
                    )
                }
            }
        }
    }

    fun add(
        title: String,
        notes: String? = null,
        dueAt: String? = null,
        recurrence: String? = null,
    ) {
        val cleanTitle = title.trim()
        if (cleanTitle.isEmpty()) return
        viewModelScope.launch {
            try {
                repository.createTask(cleanTitle, notes, dueAt, recurrence)
                _uiState.update { it.copy(offline = false, error = null) }
            } catch (e: Exception) {
                _uiState.update { it.copy(offline = e is ApiException, error = e.friendlyMessage()) }
            }
        }
    }

    fun complete(id: String) {
        viewModelScope.launch {
            try {
                repository.completeTask(id)
                _uiState.update { it.copy(offline = false, error = null) }
            } catch (e: Exception) {
                _uiState.update { it.copy(offline = e is ApiException, error = e.friendlyMessage()) }
            }
        }
    }
}
