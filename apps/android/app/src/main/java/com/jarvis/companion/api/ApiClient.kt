package com.jarvis.companion.api

import com.jarvis.companion.util.ApiException
import com.jarvis.companion.util.normalizeBaseUrl
import io.ktor.client.HttpClient
import io.ktor.client.engine.okhttp.OkHttp
import io.ktor.client.plugins.contentnegotiation.ContentNegotiation
import io.ktor.client.plugins.defaultRequest
import io.ktor.client.plugins.expectSuccess
import io.ktor.client.request.HttpRequestBuilder
import io.ktor.client.request.request
import io.ktor.client.request.setBody
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.contentType
import io.ktor.http.isSuccess
import io.ktor.serialization.kotlinx.json.json
import kotlinx.coroutines.CancellationException
import kotlinx.serialization.SerializationException
import kotlinx.serialization.decodeFromString
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import java.io.IOException
import java.util.concurrent.TimeUnit

internal inline fun <reified B : Any> HttpRequestBuilder.setJsonBody(json: Json, body: B) {
    contentType(ContentType.Application.Json)
    setBody(json.encodeToString(body))
}

/**
 * Owns the Ktor client. The base URL is read from the provider on every request so
 * changing it in Settings takes effect without recreating the client.
 */
class ApiClient(
    val json: Json = defaultJson,
    private val baseUrlProvider: () -> String,
    private val tokenProvider: () -> String = { "" },
) {
    val httpClient: HttpClient = HttpClient(OkHttp) {
        engine {
            config {
                connectTimeout(10, TimeUnit.SECONDS)
                readTimeout(30, TimeUnit.SECONDS)
                writeTimeout(30, TimeUnit.SECONDS)
                callTimeout(45, TimeUnit.SECONDS)
            }
        }
        install(ContentNegotiation) {
            json(json)
        }
        defaultRequest {
            url(normalizeBaseUrl(baseUrlProvider()))
            val token = tokenProvider().trim()
            if (token.isNotEmpty()) {
                headers.append(HttpHeaders.Authorization, "Bearer $token")
            }
        }
    }

    internal suspend inline fun <reified T> request(
        crossinline block: HttpRequestBuilder.() -> Unit,
    ): T {
        val response = try {
            httpClient.request {
                expectSuccess = false
                block()
            }
        } catch (e: CancellationException) {
            throw e
        } catch (e: IOException) {
            throw ApiException(OFFLINE_MESSAGE, e, offline = true)
        } catch (e: Exception) {
            throw ApiException(e.message ?: "Bridge request failed", e)
        }

        val body = try {
            response.bodyAsText()
        } catch (e: IOException) {
            throw ApiException(OFFLINE_MESSAGE, e, offline = true)
        }

        if (!response.status.isSuccess()) {
            throw ApiException(parseError(body, response.status))
        }

        return try {
            json.decodeFromString<T>(body)
        } catch (e: SerializationException) {
            throw ApiException("Unexpected response from bridge", e)
        } catch (e: IllegalArgumentException) {
            throw ApiException("Unexpected response from bridge", e)
        }
    }

    internal fun parseError(body: String, status: HttpStatusCode): String =
        runCatching { json.decodeFromString<Error>(body).error }
            .getOrElse { body.takeIf { it.isNotBlank() } ?: "Bridge returned ${status.value}" }

    fun close() {
        httpClient.close()
    }

    companion object {
        const val OFFLINE_MESSAGE = "Bridge offline — check Settings"

        val defaultJson: Json = Json {
            ignoreUnknownKeys = true
            isLenient = true
            encodeDefaults = false
            explicitNulls = false
        }
    }
}
