# Changelog

All notable changes to this project are documented here.

## [Unreleased] — Phase 1 MVP

### Added
- Monorepo structure for Tauri desktop app and Kotlin Android companion
- Shared OpenAPI 3.1 bridge contract and JSON schema
- Architecture, agent protocol, privacy, setup, CI, and decision docs
- Locally generated Jarvis vector avatar and raster/icon exports
- Red-and-gold Iron Man–style armored avatar used by the dock and walking cues
- GitHub Actions workflows for desktop, Android, and contract validation
- Helper scripts for bootstrap, checks, and desktop development
- Desktop dock, dashboard, provider auto-detection, agent tool loop, rotating scheduler
- Android chat/tasks/news/settings screens with reminders
- Walking avatar that crosses the bottom dock when a reminder or scheduled task is due
- LM Studio loaded-model detection (`qwen/qwen3.5-9b` is selected automatically when loaded)
- Due-time support for tasks created in chat or the dashboard
- Natural recurring schedules: `every N seconds/minutes/hours/days/weeks/months/years`, `hourly`, `daily`, `weekly`, `monthly`, `yearly`, and common aliases
- Repeating tasks and reminders advance to the next occurrence and walk the avatar on every cycle
- `recurrence` fields on the desktop API bridge, OpenAPI contract, frontend forms, and Android companion
- `POST /api/walk`, `GET /api/walk/last`, and **Settings → Test walk**
- Request-like scheduled tasks run through the read-only agent and save bounded answers on the task
- `jarvis-task-running` / `jarvis-task-result` events with task status in Tasks and answers in chat
- Locally generated bridge pairing token, shown in desktop Settings and stored by the Android companion

### Changed
- Android Test connection now checks an authenticated endpoint instead of the public health route
- Android task cache round-trips agent status and last result fields

### Security
- Bridge browser origins are allow-listed and LAN clients must send `Authorization: Bearer <token>`
- A running LAN listener keeps requiring the token even if the setting is changed later
- The bridge token cannot be replaced through the settings API
- Page fetching validates public HTTP(S) hosts, DNS answers, and every redirect, and pins validated addresses for the connection

### Planned
- QR pairing for the Android companion
- Learning plans, voice, signed installers
