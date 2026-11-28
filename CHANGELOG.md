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

### Planned
- Pairing-token authentication for LAN bridge access
- Android parity hardening, learning plans, voice, signed installers
