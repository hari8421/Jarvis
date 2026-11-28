# Roadmap

## Phase 0 — Foundation ✅

- Monorepo layout
- Architecture, agent protocol, privacy, setup docs
- OpenAPI contract and JSON schemas
- Vector/raster avatar
- CI skeleton for macOS, Windows, Android

## Phase 1 — Desktop MVP ✅ (implemented)

- Tauri windows: bottom dock + dashboard
- Autostart, global shortcut, tray menu, notifications
- Provider auto-detection for Ollama and LM Studio, preferring the loaded model
- Chat with tool-call loop and schedule-aware system prompt
- Natural recurrence parser and repeating task/reminder schedules
- Read-only tools: tasks, news, scrape, system info
- Mutating tools with confirmation: add/complete task, set reminder, open URL
- SQLite persistence
- Local bridge with health/models/chat/tasks/news/scrape endpoints
- Pulse scheduler with rotating bottom-dock cards
- Walking avatar triggered by due and repeating reminders/tasks
- Local bridge walk endpoints (`POST /api/walk`, `GET /api/walk/last`)
- React UI components and tests

Verified locally: `npm run check`, `npm test`, `npm run build`, `cargo test`, and a full Android `test assembleDebug` build.

## Phase 2 — Android companion hardening (QR pairing pending)

- Compose screens: chat, tasks, news, settings
- Ktor bridge client from OpenAPI contract
- Room offline cache
- WorkManager reminders + boot receiver
- Notification permission flow
- Pairing token authentication on the bridge
- QR pairing from desktop dashboard

## Phase 3 — Smarter daily use

- Learning plans with spaced repetition cards
- Calendar events (local .ics first, then Google Calendar opt-in)
- Email/inbox triage (opt-in, local summaries)
- Better scraper adapters (arXiv, GitHub, RSS, readability scoring)
- Voice wake word + push-to-talk
- Keyboard-driven command palette

## Phase 4 — Distribution & plugins

- Signed macOS/Windows installers
- Auto-update channel
- Plugin SDK for user-defined tools
- Theme marketplace and avatar variants
- Optional encrypted sync between devices

## Definition of done for each phase

- App launches with no manual config beyond model runner URL.
- All mutating actions show confirmation and can be denied.
- Docs and contract updated with every endpoint change.
- CI builds the affected platform artifact.
