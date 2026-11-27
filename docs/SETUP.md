# Setup

## 1. Install base tools

### macOS

```bash
# Homebrew (if needed)
/bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)"

brew install node rustup-android-sdk-platform-tools 2>/dev/null || true
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
xcode-select --install
```

Install [Android Studio](https://developer.android.com/studio) and SDK Platform 35+ if building Android.

### Windows

1. Install [Node.js 20+](https://nodejs.org), [Rust](https://rustup.rs), and [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with "Desktop development with C++".
2. Install [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/).
3. Install [Android Studio](https://developer.android.com/studio) with SDK Platform 35+.

## 2. Install a local model runner

### Ollama

```bash
curl -fsSL https://ollama.com/install.sh | sh
ollama pull llama3.2
ollama serve
```

### LM Studio

Download LM Studio, download a model (e.g. `Qwen2.5 7B Instruct`), then start the local server on port `1234`.

Jarvis auto-detects both and prefers Ollama.

## 3. Desktop app

```bash
cd apps/desktop
npm install
npm run check
npm run tauri dev
```

If `cargo` is missing, load Rust env:

```bash
source "$HOME/.cargo/env"
```

Build installer:

```bash
npm run tauri build
```

Artifacts appear under `apps/desktop/src-tauri/target/release/bundle/`.

## 4. Android app

Open `apps/android` in Android Studio and sync Gradle. If the wrapper jar is missing, generate it once:

```bash
cd apps/android
gradle wrapper --gradle-version 8.11.1
```

Then:

```bash
./gradlew assembleDebug
./gradlew test
```

On the device, open **Settings** and enter your computer's LAN IP:

```text
http://192.168.1.20:17890
```

Enable **Bridge → Expose on LAN** in the desktop dashboard first.

## 5. Verify

```bash
curl http://127.0.0.1:17890/health
curl http://127.0.0.1:17890/api/models
```

Expected:

```json
{"status":"ok","version":"0.1.0"}
```

## Troubleshooting

| Symptom | Fix |
| --- | --- |
| `No model runner detected` | Start Ollama or LM Studio; check ports 11434/1234. |
| Dock not visible | On macOS, check Stage Manager / full-screen spaces; toggle dashboard with shortcut. |
| Android cannot reach bridge | Use LAN IP (not `localhost`), same Wi-Fi, and enable LAN exposure. |
| Tauri build fails on macOS | Install Xcode CLT and reopen terminal. |
| Gradle fails with Java version | Use JDK 17 for Android Gradle Plugin compatibility. |
