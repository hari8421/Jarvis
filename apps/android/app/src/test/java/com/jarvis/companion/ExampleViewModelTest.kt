package com.jarvis.companion

import com.jarvis.companion.api.ChatMessage
import com.jarvis.companion.util.normalizeBaseUrl
import com.jarvis.companion.viewmodel.ChatUiState
import com.jarvis.companion.viewmodel.withMessage
import org.junit.Assert.assertEquals
import org.junit.Test

/** Pure JVM tests: no Android runtime or coroutine dispatcher required. */
class ExampleViewModelTest {

    @Test
    fun normalizeBaseUrl_addsSchemeAndRemovesTrailingSlashes() {
        assertEquals("http://10.0.2.2:17890/", normalizeBaseUrl("10.0.2.2:17890//"))
        assertEquals("http://192.168.1.20:17890/", normalizeBaseUrl("http://192.168.1.20:17890"))
        assertEquals("https://jarvis.local/", normalizeBaseUrl(" https://jarvis.local/ "))
    }

    @Test
    fun chatUiState_withMessage_appendsToHistory() {
        val initial = ChatUiState()
        val updated = initial.withMessage(ChatMessage(role = "user", content = "hello"))

        assertEquals(0, initial.messages.size)
        assertEquals(1, updated.messages.size)
        assertEquals("hello", updated.messages.single().content)
    }
}
