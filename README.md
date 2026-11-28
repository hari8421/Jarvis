# JARVIS

A personal assistant that lives at the bottom of your screen, learns with you, keeps your tasks and reminders straight, searches and scrapes the web when you ask, and delivers important tech news — powered by your own local models.

> **Status:** Phase 1 MVP implemented and verified. The dock includes a walking avatar triggered by due or repeating reminders and tasks, supports natural recurrence such as `every hour`, `monthly`, and `yearly`, and LM Studio's currently loaded model (e.g. `qwen/qwen3.5-9b`) is auto-selected. The repository contains the Tauri desktop hub, Kotlin Android companion, shared API contract, avatar assets, CI, and docs. Desktop checks, Rust tests, the full Android build, and contract lint all pass locally. Windows installers are produced by CI from the same source. See [ROADMAP](docs/ROADMAP.md).

---

## What it does

| Capability | Description |
| --- | --- |
| **Always-available dock** | A transparent, always-on-top strip at the bottom of the screen that cycles through useful cards; a walking avatar crosses above it when something is due. |
| **Walking avatar & sound** | A cinematic red-and-gold armored assistant greets you on launch, breathes, turns its head, blinks, and walks with coordinated arm/leg swings when reminders or scheduled tasks are due. Due events also play a short native chime (toggle in Settings). The dock portrait glows and scans; the walking figure has an aura, trail, and speech waves. The dock window is 190px tall so the full figure stays visible. Expand **Settings → Test walk** to preview it. |
| **Chat with local models** | Auto-detects **Ollama** (`11434`) and **LM Studio** (`1234`), prefers the model currently loaded in the runner, and lets you switch models. Generation requests stay open for up to five minutes, and reasoning-only replies are followed up with an explicit "give the final answer" request. A typing indicator shows while the model is working. |
| **Tasks & reminders** | Create, complete, delete, schedule, and review tasks; delete reminders in any state. Minute presets (`In 1m`, `In 5m`, `Every minute`, `Every 5m`, `Every 15m`) plus `In 10m`, `In 1h`, `Tomorrow 9 AM`, `Daily 9 AM`, `Hourly`, `Daily`, `Weekly`, and `Monthly` make schedules easy to set. A live plain-English preview confirms the result. Chat phrases like `in 5 minutes`, `after 10m`, and `1 hour 30 minutes from now` are converted to one-off due times. Adding shows immediate feedback and cannot leave the form stuck; a failed add keeps your text so you can retry. One-off and repeating schedules notify you, play a sound, and walk the avatar; creating them requires confirmation. |
| **Learning companion** | Suggests a short learning prompt during each "system walk-through" pulse. |
| **Tech news** | Pulls high-signal stories from the Hacker News API and summarizes them with your local model. |
| **Web search** | Research across DuckDuckGo instant answers, DuckDuckGo HTML, and Bing. Results are deduplicated by normalized URL, grouped by source domain, and enriched with readable highlights fetched from the top pages before the model replies. Search results are treated as untrusted data and can be cited by number. |
| **Weather** | A dedicated `get_weather` tool uses Open-Meteo for current conditions and a two-day outlook, with metric/imperial units. Weather questions are answered directly instead of falling into a tool loop. |
| **Web scraping** | Fetches a URL and extracts source, title, publication date, description, reading length, and clean article text, preferring `<article>`/`<main>` over navigation and cookie banners. Use it after a search when you need the full page. |
| **File attachments** | Attach up to five files with 📎 or drag them into chat (10 MB each). JARVIS extracts clean text from TXT, Markdown, JSON, CSV, logs, code, HTML/XML, PDF, and DOCX, then gives it to the local model as untrusted context with a truncation notice when needed. Images are attached as metadata; pixel inspection requires a vision-capable model. |
| **Tool-using agent** | The local model can call tools (`web_search`, `get_weather`, `news`, `scrape`, `list_tasks`, `list_reminders`, `add_task`, `set_reminder`, `delete_task`, `delete_reminder`, etc.). Mutating tools require an explicit confirmation. Repeated read-tool calls are blocked and the agent falls back to the data it already gathered. Model discovery uses a fast 5s probe; long generations get a separate 300s budget so LM Studio does not see an early client disconnect. |
| **Clean dashboard** | A two-column workspace keeps chat central and groups approvals, schedules, signal, and settings into a compact side rail. The chat log and side rail scroll independently; settings starts collapsed. |
| **Android companion** | Native Kotlin app using the same local bridge: chat, tasks, reminders, news, settings. |
| **Boot launch** | Desktop autostart via Tauri plugin; Android re-arms reminders after boot. |

### Safety model

**Read + suggest, confirm actions.** Jarvis may read pages, fetch news, list tasks and reminders, and inspect non-sensitive system info freely. It will **ask before** creating/completing/deleting tasks, setting/deleting reminders, or opening URLs. You can approve or deny any proposed action from the UI. The **Clear** button in the Agent header resets the visible conversation and any pending attachments.

---

## Architecture

```
┌─────────────────────────── Your machine ───────────────────────────┐
│                                                                     │
│  ┌──────────────────────┐        ┌──────────────────────────────┐  │
│  │ Tauri desktop app    │        │ Local model runners           │  │
│  │  React dock/dashboard│        │  Ollama  :11434               │  │
│  │  Rust service layer  │───────▶│  LM Studio :1234              │  │
│  └──────────┬───────────┘        └──────────────────────────────┘  │
│             │ 127.0.0.1:17890 (local bridge)                       │
│             ▼                                                       │
│  ┌──────────────────────┐        ┌──────────────────────────────┐  │
│  │ SQLite store         │        │ Android companion (LAN/Wi-Fi) │  │
│  │ tasks/reminders/settings      │  Kotlin + Compose             │  │
│  └──────────────────────┘        └──────────────────────────────┘  │
└─────────────────────────────────────────────────────────────────────┘
```

The desktop app is the **hub**. It owns the model providers, the local bridge, the scheduler, and the database. The Android app is a companion that talks to the hub over your LAN or directly to a local runner you configure.

Detailed docs: [ARCHITECTURE](docs/ARCHITECTURE.md), [AGENT PROTOCOL](docs/AGENT_PROTOCOL.md), [USER GUIDE](docs/USER_GUIDE.md), [BUILDS](docs/BUILDS.md), [CI](docs/CI.md), [TECH STACK](TECH_STACK.md).

---

## Repository layout

```
assets/avatar/            Vector + raster Jarvis avatar
apps/desktop/             Tauri v2 app (React TS frontend + Rust backend)
apps/android/             Kotlin/Compose Android companion
packages/contracts/       Shared OpenAPI + JSON schema
docs/                     Architecture, protocol, setup, roadmap, privacy
.github/workflows/        macOS, Windows, Android CI
```

---

## Quick start

### Prerequisites

- **Node.js 20+** and npm
- **Rust 1.78+** (`rustup`), plus platform Tauri prerequisites:
  - macOS: Xcode / Command Line Tools
  - Windows: Microsoft C++ Build Tools + WebView2 Runtime
- **Android Studio** with Android SDK 35+ and JDK 17+ (for the Android app)
- Optional but recommended: [Ollama](https://ollama.com) or [LM Studio](https://lmstudio.ai) with a model downloaded

Full setup notes: [docs/SETUP.md](docs/SETUP.md).

### Desktop (macOS / Windows)

```bash
cd apps/desktop
npm install
npm run tauri dev
```

Production bundle:

```bash
npm run tauri build
```

The dock starts at the bottom center and greets you by time of day. Click it to open the dashboard. Use `⌘/Ctrl + Shift + J` to toggle the dashboard. If LM Studio is open with a model loaded, that model is selected automatically. **Settings** starts collapsed — expand it to confirm the model override, bridge, or avatar options.

### Android

1. Open `apps/android` in Android Studio.
2. Let Gradle sync, then run the `app` configuration on a device or emulator.
3. In **Settings**, enter the desktop bridge address, e.g. `http://192.168.1.20:17890`.
4. Enable **Expose bridge on LAN** in the desktop Settings and restart the desktop app. Copy the generated pairing token from desktop Settings into the Android **Bridge pairing token** field.

Build from CLI once the Gradle wrapper is present:

```bash
cd apps/android
./gradlew assembleDebug
```

### Local bridge

The desktop app serves a local HTTP bridge on `127.0.0.1:17890` by default. Browser origins are restricted to the Tauri/desktop dev origins, and LAN exposure requires a locally generated pairing token. See [packages/contracts/openapi.yaml](packages/contracts/openapi.yaml) for every endpoint.

Health check:

```bash
curl http://127.0.0.1:17890/health
```

Create a repeating task over HTTP:

```bash
curl -X POST http://127.0.0.1:17890/api/tasks \
  -H 'content-type: application/json' \
  -d '{"title":"Review notes","recurrence":"every 2 weeks"}'
```

Preview the walking avatar over HTTP (also available from **Settings → Test walk**):

```bash
curl -X POST http://127.0.0.1:17890/api/walk \
  -H 'content-type: application/json' \
  -d '{"message":"Standing by","kind":"test"}'
```

The most recent cue is available at `GET /api/walk/last`.

When LAN exposure is enabled, send the pairing token with every `/api` request:

```bash
curl http://192.168.1.20:17890/api/tasks \
  -H 'Authorization: Bearer <pairing token>'
```

Request-like tasks such as “can you get me the best stocks to buy in India every 5 minutes” run through the read-only agent when due. The answer is saved on the task, posted to chat, shown on the dock, and sent as a notification. Mutating tools are not available to scheduled runs.

---

## Configuration

Settings are stored locally in SQLite and editable in the dashboard:

| Setting | Default | Meaning |
| --- | --- | --- |
| `provider` | `auto` | `auto`, `ollama`, or `lm_studio` |
| `ollama_base_url` | `http://127.0.0.1:11434` | Ollama endpoint |
| `lm_studio_base_url` | `http://127.0.0.1:1234` | LM Studio OpenAI-compatible endpoint |
| `model` | currently loaded model | Active model id; blank uses the loaded model automatically |
| `pulse_seconds` | `60` | Interval between bottom-dock cards |
| `notifications` | `true` | Show reminders and important pulse alerts |
| `sound_enabled` | `true` | Play a short native chime when something is due |
| `autostart` | `true` | Launch at login |
| `bridge_port` | `17890` | Local/Android bridge port |
| `bridge_expose_lan` | `false` | Bind `0.0.0.0` instead of `127.0.0.1` (restart required) |
| `bridge_token` | generated | Pairing secret required for LAN clients; read-only in Settings |

Environment overrides: `JARVIS_BRIDGE_PORT`, `JARVIS_PULSE_SECONDS`, `JARVIS_LOG_LEVEL`.

> Keep `bridge_expose_lan` off unless you are on a trusted network. LAN clients must authenticate with the generated pairing token, and changing exposure or the port requires a desktop restart. See [PRIVACY](docs/PRIVACY.md).

---

## Roadmap

- [x] Phase 0 — architecture, contracts, docs, avatar, CI skeleton
- [x] Phase 1 — functional desktop MVP (dock, walking avatar, chat, tools, tasks, news, bridge)
- [x] Phase 2 — Android companion parity + authenticated pairing (QR pairing pending)
- [ ] Phase 3 — learning plans, richer scrapers, calendar, inbox triage, voice
- [ ] Phase 4 — signed installers, auto-update, plugin marketplace

See [docs/ROADMAP.md](docs/ROADMAP.md) for the detailed breakdown.

---

## Contributing

This is a personal-product repo, but clean contributions are welcome:

1. Create a branch.
2. Keep desktop changes in `apps/desktop`, Android changes in `apps/android`, shared contracts in `packages/contracts`.
3. Run `npm run check` in `apps/desktop` and `./gradlew test` in `apps/android` with JDK 17 or 21. `./scripts/check.sh` runs the full suite and selects a compatible local JDK when available.
4. Update docs when behavior changes.

---

## License

Personal use by default. Add a license file if you want to share it publicly.
