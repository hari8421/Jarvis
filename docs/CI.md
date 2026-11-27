# CI and local checks

The repository uses GitHub Actions for the Tauri desktop app, the Android companion, and the shared contracts. Workflows live in `.github/workflows/`; the helper scripts in `scripts/` run the same checks locally.

| Workflow | Triggers | Job |
| --- | --- | --- |
| `desktop.yml` | Push to `main`/`develop`, PRs, manual — when `apps/desktop/**`, `packages/contracts/**`, or the workflow changes | macOS 14 + Windows matrix |
| `android.yml` | Push, PR, manual — when `apps/android/**` or the workflow changes | Ubuntu, JDK 17 |
| `contracts.yml` | Push, PR, manual — when `packages/contracts/**` or the workflow changes | Ubuntu, Node 20 |

All three workflows can also be started from the **Actions** tab with **Run workflow**.

## Desktop (`desktop.yml`)

Runs on `macos-14` and `windows-latest` in parallel (`fail-fast: false`, so one OS failing does not cancel the other).

1. Checkout, Node.js 20, stable Rust via `dtolnay/rust-toolchain@stable`, and a Cargo cache via `Swatinem/rust-cache@v2` scoped to `apps/desktop/src-tauri`.
2. Platform prerequisites:
   - **macOS**: Xcode Command Line Tools are preinstalled on `macos-14`; the job verifies them with `xcode-select -p`.
   - **Windows**: the job checks the WebView2 Runtime registry entries and the MSVC toolset via `vswhere.exe`. GitHub-hosted Windows images normally have both; if either is missing the job installs it with Chocolatey (`webview2runtime`, `visualstudio2022buildtools` with the VS workload).
3. From `apps/desktop`: `npm ci || npm install` (the fallback covers a not-yet-committed lockfile), `npm run check`, `npm run test`, `cargo test --manifest-path src-tauri/Cargo.toml`, `npm run tauri build`.
4. Uploads `apps/desktop/src-tauri/target/release/bundle/**` as artifacts named `desktop-macos-14` and `desktop-windows-latest`, retained for 14 days. The upload step uses `if: always()` and `if-no-files-found: ignore`, so a failed build does not hide other diagnostics — but an empty artifact means the build did not finish.

macOS typically produces a `.dmg` (Apple Silicon on `macos-14`); Windows produces an `.msi` and/or `.exe` installer.

## Android (`android.yml`)

Runs on `ubuntu-latest` with Temurin JDK 17 via `actions/setup-java@v4`. It makes `apps/android/gradlew` executable, runs `./gradlew test`, then `./gradlew assembleDebug`, and uploads `apps/android/app/build/outputs/apk/debug/**` as `android-debug-apk` (14-day retention, `if-no-files-found: ignore`).

## Contracts (`contracts.yml`)

Runs on `ubuntu-latest` with Node.js 20:

```bash
npx --yes @redocly/cli@latest lint packages/contracts/openapi.yaml
npx --yes ajv-cli@latest compile --spec=draft2020 -s packages/contracts/schema.json
npx --yes ajv-cli@latest validate --spec=draft2020 -s packages/contracts/schema.json -d '{"messages":[{"role":"user","content":"ping"}]}'
```

**Why the schema command differs from the original suggestion.** `ajv-cli` interprets `-d '{}'` as a *file path* (it fails with `Cannot find data file {}`), and an empty object would fail the schema anyway because `messages` is required. The workflow instead (a) compiles the schema, which proves it is a valid Draft 2020-12 schema, and (b) validates a minimal valid chat envelope. Both commands were verified locally against the current `packages/contracts/schema.json`.

Redocly lint currently reports warnings (mostly `operation-4xx-response` for read-only endpoints). Warnings do not fail the step; errors do. Remove the warnings by adding documented 4XX responses to the OpenAPI contract if stricter linting is wanted later.

## Downloading artifacts

1. Open the repository's **Actions** tab and select a run from the workflow list.
2. Scroll to **Artifacts** at the bottom of the run page.
3. Download `desktop-macos-14`, `desktop-windows-latest`, or `android-debug-apk` and unzip the file.
4. Install the macOS/Windows bundle as usual, or copy the debug `.apk` to a device with USB debugging / `adb install app-debug.apk`.

Artifacts expire after 14 days. Only users with access to the repository can download them.

## Local equivalents

From the repository root (macOS/Linux, or Git Bash on Windows):

```bash
./scripts/bootstrap.sh   # check tools, copy icons into existing asset dirs, npm install
./scripts/check.sh       # all available checks, with a pass/fail/skip summary
./scripts/dev-desktop.sh # npm run tauri dev in apps/desktop
```

`bootstrap.sh` never overwrites existing files and skips directories that do not exist yet, so it is safe to re-run while the apps are being scaffolded. `check.sh` skips steps whose files are not present, continues after failures, exits non-zero if any step failed, and prints a final summary.

Manual equivalents:

| CI step | Local command |
| --- | --- |
| Desktop typecheck + tests | `cd apps/desktop && npm run check && npm run test` |
| Rust tests | `cd apps/desktop && cargo test --manifest-path src-tauri/Cargo.toml` |
| Tauri bundle | `cd apps/desktop && npm run tauri build` (output under `src-tauri/target/release/bundle/`) |
| Android tests / APK | `cd apps/android && ./gradlew test && ./gradlew assembleDebug` |
| Contract checks | the three commands in the Contracts section above |

The workflows assume `apps/desktop/package.json` exposes `check`, `test`, and `tauri` scripts, `apps/desktop/src-tauri/Cargo.toml` exists, and `apps/android/gradlew` plus an `app` module exist. These directories are being created in parallel; the scripts degrade gracefully until they land, while CI steps expect them to be present in the committed tree.
