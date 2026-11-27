package com.jarvis.companion.viewmodel

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.jarvis.companion.api.NewsItem
import com.jarvis.companion.repository.JarvisRepository
import com.jarvis.companion.util.ApiException
import com.jarvis.companion.util.friendlyMessage
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

data class NewsUiState(
    val stories: List<NewsItem> = emptyList(),
    val isLoading: Boolean = false,
    val offline: Boolean = false,
    val error: String? = null,
)

class NewsViewModel(private val repository: JarvisRepository) : ViewModel() {
    private val _uiState = MutableStateFlow(NewsUiState())
    val uiState: StateFlow<NewsUiState> = _uiState.asStateFlow()

    init {
        refresh()
    }

    fun refresh(limit: Int = 8) {
        viewModelScope.launch {
            _uiState.update { it.copy(isLoading = true, error = null) }
            try {
                val stories = repository.news(limit)
                _uiState.update {
                    it.copy(stories = stories, isLoading = false, offline = false, error = null)
                }
            } catch (e: Exception) {
                _uiState.update {
                    it.copy(isLoading = false, offline = e is ApiException, error = e.friendlyMessage())
                }
            }
        }
    }
}
