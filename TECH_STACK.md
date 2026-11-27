# Tech stack

## Desktop (macOS + Windows)

| Layer | Choice | Why |
| --- | --- | --- |
| App shell | **Tauri v2** | Small native binaries, Rust backend, web UI, first-class macOS/Windows support |
| Backend | **Rust 2021**, `tokio` async runtime | Safe, fast, single service layer shared by Tauri commands and HTTP bridge |
| HTTP server | **axum** + `tower-http` (CORS) | Exposes the local bridge used by the Android companion |
| Model clients | **reqwest** + `serde` | Ollama native API and LM Studio OpenAI-compatible API |
| Storage | **rusqlite** (bundled SQLite) | Zero-setup local persistence for tasks, reminders, settings, pending actions |
| Scheduling | `tokio::time::sleep` loops | Rotating dock pulses plus a 2-second scan that walks the avatar when reminders/tasks are due |
| Autostart | `tauri-plugin-autostart` | Launch at login |
| Global shortcut | `tauri-plugin-global-shortcut` | `⌘/Ctrl + Shift + J` toggles dashboard |
| Notifications | `tauri-plugin-notification` | Reminders and high-signal alerts |
| Frontend | **React 18.3 + TypeScript + Vite** | Fast UI iteration with a tiny bundle |
| Styling | Plain CSS with custom properties and keyframes | No heavy UI framework; full control over the glass/HUD dock and walking-avatar animation |
| Testing | `cargo test`, `vitest`, `tsc --noEmit` | Backend and frontend unit checks |

## Android

| Layer | Choice | Why |
| --- | --- | --- |
| Language | **Kotlin** | Native Android, concise, interoperable with Java libs |
| UI | **Jetpack Compose** + Material 3 | Declarative UI with a modern look |
| Networking | **Ktor Client** (OkHttp engine) | Coroutine-first HTTP client for the Jarvis bridge |
| Persistence | **Room** | Offline task cache and reminder metadata |
| Settings | **DataStore Preferences** | Lightweight key/value config for bridge URL and prefs |
| Background work | **WorkManager** + `BroadcastReceiver` | Reliable reminders and boot re-arming |
| Notifications | `NotificationManagerCompat` with Android 13 runtime permission | Native reminder delivery |
| Architecture | MVVM + StateFlow + manual DI | Simple, testable, no heavy DI framework in Phase 1 |
| Testing | JUnit 4/5, `kotlinx-coroutines-test` | ViewModel and repository tests |

## Shared

| Layer | Choice | Why |
| --- | --- | --- |
| API contract | **OpenAPI 3.1** in `packages/contracts/openapi.yaml` | Single source of truth for desktop bridge and Android client |
| Message schemas | **JSON Schema** in `packages/contracts/schema.json` | Validates chat/tool payloads |
| Docs | Markdown | Human-readable architecture and setup guides |
| CI | **GitHub Actions** | Builds macOS, Windows, and Android artifacts |

## Model runners

- Primary: **Ollama** — `/api/tags`, `/api/chat`
- Secondary: **LM Studio** — `/v1/models`, `/v1/chat/completions`, plus `/api/v1/models` to detect the loaded model
- Selection: `auto` prefers the model currently loaded in either runner, then Ollama, then LM Studio; a failed model request retries with the loaded model
- No cloud provider is enabled by default

## News & web

- News source: **Hacker News Firebase API** (`topstories`, `item`)
- Scraping: `reqwest` + HTML-to-text extraction (scripts/styles removed, length capped)
- Summaries are produced by the local model, never sent to a remote service

## Development tools used to build this repo

- macOS host with Node 26, Python 3.15, OpenJDK 26, Android Studio + Android SDK
- Rust toolchain installed via `rustup` (see setup docs)
- Vector avatar generated locally as SVG, rasterized with Python/Pillow or macOS `sips`
