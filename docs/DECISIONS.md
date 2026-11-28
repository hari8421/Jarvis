# Key decisions

## Why Tauri for desktop?

Tauri gives us native macOS/Windows windows with a small Rust core and a React UI. The bottom dock needs transparency, always-on-top positioning, tray integration, and autostart — all first-class Tauri capabilities. Compared with Electron, binaries are smaller and memory use is lower; compared with fully native Swift/WinUI, one codebase covers both desktop platforms.

## Why native Kotlin for Android?

The user already has Android Studio, and a native Compose app gives the best Android behavior for notifications, boot receivers, and WorkManager. The shared OpenAPI contract keeps it aligned with the desktop hub without forcing a cross-platform UI compromise.

## Why local model auto-detection?

Ollama and LM Studio are the two most common local runners. Probing both on startup removes setup friction while keeping a manual override for advanced users. No cloud provider is enabled by default.

## Why confirm mutating actions?

The chosen autonomy policy is **read + suggest, confirm actions**. A local model can be wrong; reminders, tasks, and URL openings change the user's environment. Pending actions have human-readable descriptions and short expiry, making agent behavior auditable.

## Why a local HTTP bridge?

The desktop app owns the model connections and database. A localhost bridge lets the Android companion use the same logic without duplicating Rust services or requiring a cloud relay. LAN exposure is opt-in and token-protected with a locally generated pairing secret.

## Why parse recurrence in Rust instead of trusting the model?

The model resolves one-off times, but repeat rules such as `every hour` or `monthly` are easy to get subtly wrong. `src-tauri/src/schedule.rs` parses and normalizes the phrase deterministically, stores the rule beside the item, and computes the next occurrence with calendar-aware arithmetic. This keeps `due_at` meaningful for the UI, the bridge, and the Android companion, and makes every repeat fire from the same source of truth.

## Why a bottom dock?

The request was for Jarvis to "walk through the system in the bottom part of screen in intervals." A slim, always-on-top dock is low-distraction and always reachable. It cycles through task, learning, news, and system cards without taking focus.

## Why no external image service for the avatar?

The image generation service was unavailable in this environment, so the avatar was authored as an SVG and rasterized locally. This also makes it deterministic and easy to retheme.
