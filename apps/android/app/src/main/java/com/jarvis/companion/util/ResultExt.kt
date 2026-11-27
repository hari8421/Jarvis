package com.jarvis.companion.util

import java.io.IOException

/** Thrown for any bridge failure; [offline] marks transport-level failures. */
class ApiException(
    message: String,
    cause: Throwable? = null,
    val offline: Boolean = false,
) : IOException(message, cause)

/** Accepts both a bare host:port and a fully qualified URL, always with a trailing slash. */
fun normalizeBaseUrl(raw: String): String {
    val trimmed = raw.trim().trimEnd('/')
    val withScheme = when {
        trimmed.startsWith("http://", ignoreCase = true) -> trimmed
        trimmed.startsWith("https://", ignoreCase = true) -> trimmed
        trimmed.isEmpty() -> "http://10.0.2.2:17890"
        else -> "http://$trimmed"
    }
    return "$withScheme/"
}

fun Throwable.friendlyMessage(): String = message?.takeIf { it.isNotBlank() } ?: "Unknown error"
