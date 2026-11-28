# Privacy & security

## Local by default

- Model inference runs on your machine through Ollama or LM Studio.
- Tasks, reminders, settings, and pending actions live in a local SQLite file.
- No telemetry, analytics, or account service is included.
- News and scraping make outbound HTTP requests only when you ask or when a pulse card needs them.

## Network surface

| Service | Bind | Notes |
| --- | --- | --- |
| Ollama | `127.0.0.1:11434` | Local only |
| LM Studio | `127.0.0.1:1234` | Local only |
| Jarvis bridge | `127.0.0.1:17890` | Local only by default; LAN opt-in with bearer pairing token |
| Hacker News API | outbound HTTPS | Public, no user data sent |
| Scraped URL | outbound HTTP(S) | Public hosts only; loopback/private/link-local/metadata addresses are blocked |

## Bridge authentication

The bridge accepts browser requests only from the Tauri/desktop dev origins. LAN clients must send `Authorization: Bearer <pairing token>`; the token is generated locally and cannot be replaced through the settings API. Exposure and port changes require a desktop restart, and a running LAN listener keeps requiring the token even if the setting is later switched off.

Scheduled agent runs are read-only: they cannot create, complete, or delete tasks/reminders, change settings, or open URLs. Results are stored locally in the task record.

## Permissions requested

### Desktop

- Launch at login (optional, default on)
- Notifications
- Accessibility is **not** required in Phase 1

### Android

- `INTERNET`
- `POST_NOTIFICATIONS` (Android 13+)
- `RECEIVE_BOOT_COMPLETED`
- `WAKE_LOCK` for reliable reminder delivery

## Data deletion

Use **Settings → Clear local data** to delete tasks, reminders, and settings. The SQLite file can also be removed manually while the app is closed.
