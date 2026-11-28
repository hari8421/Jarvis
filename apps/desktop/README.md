# JARVIS Desktop

Tauri v2 desktop hub for macOS and Windows. It owns the local model providers, SQLite store, agent tool loop, pulse scheduler, tray/dock UI, and the local bridge used by the Android companion.

## Run

```bash
npm install
npm run tauri dev
```

## Checks

```bash
npm run check
npm test
npm run build
cargo test --manifest-path src-tauri/Cargo.toml
```

## Bundle

```bash
npm run tauri build
```

Artifacts: `src-tauri/target/release/bundle/`.

## Architecture map

| Path | Purpose |
| --- | --- |
| `src/` | React dock/dashboard UI |
| `src-tauri/src/lib.rs` | App setup, windows, plugins, tray, services |
| `src-tauri/src/providers.rs` | Ollama/LM Studio detection and chat |
| `src-tauri/src/agent.rs` | Tool-call loop and confirmation flow |
| `src-tauri/src/tools.rs` | Read-only and mutating tool implementations |
| `src-tauri/src/store.rs` | SQLite persistence and recurring due-time advancement |
| `src-tauri/src/schedule.rs` | Natural recurrence parsing and next-occurrence calculation |
| `src-tauri/src/bridge.rs` | Axum bridge matching `packages/contracts/openapi.yaml` |
| `src-tauri/src/scheduler.rs` | Bottom-dock pulse events, due reminders/tasks, walking cues |
