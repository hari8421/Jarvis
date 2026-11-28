# Architecture

## Goals

1. **Local-first** — models, data, and notes stay on the user's machine.
2. **One hub, many surfaces** — desktop dock/dashboard owns state; Android is a companion.
3. **Read freely, confirm writes** — no surprise actions.
4. **Small and understandable** — no Kubernetes, no cloud backend, no account system.

## Components

### Desktop hub (`apps/desktop`)

- **Tauri shell** creates two windows:
  - `dock` — transparent, always-on-top, bottom-center, non-resizable, skip taskbar.
  - `main` — normal dashboard window, hidden until opened by dock/tray/shortcut.
- **Rust service layer** is the single source of truth. Tauri commands and the HTTP bridge call the same functions.
- **Provider layer** normalizes Ollama and LM Studio into one `LlmProvider` interface.
- **Tool layer** implements read-only tools and mutation proposals.
- **Store layer** persists tasks, reminders, settings, and pending actions in SQLite.
- **Schedule parser** normalizes natural repeat phrases (`every hour`, `monthly`, `every 2 weeks`) into rules and computes calendar-aware next occurrences.
- **Scheduler** emits `jarvis-pulse` events with rotating cards: task due, learning suggestion, news headline, system glance. Repeating tasks/reminders advance to their next occurrence after each walk. Tasks marked `execute` run through the read-only agent when due and publish `jarvis-task-running`/`jarvis-task-result` events with the stored answer.
- **Bridge** exposes the service over localhost (or LAN when explicitly enabled).

### Android companion (`apps/android`)

- Talks to the desktop bridge over Wi-Fi.
- Can also be configured to talk directly to Ollama/LM Studio for chat-only use.
- Caches tasks in Room and re-arms reminders after reboot.
- Requests notification permission on Android 13+.

## Data flow: chat

```
User types in dock/dashboard
  → Tauri command `chat`
  → Agent loop builds system prompt + tool definitions
  → Local model returns either final text or a tool call
  → Read-only tool executes immediately
  → Mutating tool creates a PendingAction and returns `action_required`
  → UI shows confirmation card
  → User approves → `approve_action` executes tool → result appended to chat
```

## Data flow: pulse

```
tokio interval (default 60s)
  → Scheduler picks next module (tasks → learning → news → system → tasks...)
  → Reads store/news/system info
  → Emits `jarvis-pulse` Tauri event
  → Dock updates its card and optionally shows a notification
```

## Provider normalization

| Concern | Ollama | LM Studio |
| --- | --- | --- |
| List models | `GET /api/tags` | `GET /v1/models` |
| Chat | `POST /api/chat` | `POST /v1/chat/completions` |
| Model id field | `name` | `id` |
| Message shape | `{role, content}` | `{role, content}` |
| Streaming | disabled in Phase 1 | disabled in Phase 1 |

`AutoProvider` probes both endpoints on startup and caches availability for 30 seconds.

## Safety boundaries

- Mutating tools are never executed from a model response directly.
- Each pending action has a short-lived token (`5 min`) and a human-readable description.
- The bridge binds to `127.0.0.1` by default. LAN binding is opt-in and requires the generated bearer pairing token; browser origins are allow-listed.
- Changing the port or LAN exposure requires a desktop restart so the listener's authentication state cannot drift from settings.

## Persistence

SQLite tables:

- `tasks(id, title, notes, due_at, recurrence, completed, created_at, execute, last_run_at, last_output, last_error)`
- `reminders(id, task_id, message, due_at, recurrence, fired, created_at)`
- `settings(key, value)`
- `pending_actions(id, tool, args_json, description, expires_at, created_at)`

Migrations are idempotent and run at startup.

## Failure handling

- If no model runner is available, chat returns a clear setup hint; dock still shows tasks/news.
- If news fetch fails, scheduler skips the news card and rotates on.
- If scraping fails, the model receives the error text and can explain it to the user.
- Android keeps a local cache and shows "bridge offline" rather than crashing.

## Extensibility

New capabilities are added as tools in `apps/desktop/src-tauri/src/tools.rs` and registered in the agent prompt. Android automatically sees new bridge endpoints through the OpenAPI contract.
