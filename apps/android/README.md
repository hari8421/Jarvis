# JARVIS Android

Native Kotlin/Compose companion for the JARVIS desktop hub. It mirrors the bridge contract in `packages/contracts/openapi.yaml`.

## Build

Open this directory in Android Studio, or:

```bash
export JAVA_HOME=/path/to/jdk17
export ANDROID_HOME=$HOME/Library/Android/sdk
./gradlew test assembleDebug
```

Debug APK: `app/build/outputs/apk/debug/app-debug.apk`.

## Configuration

In the app's **Settings** screen set the bridge URL:

- Emulator: `http://10.0.2.2:17890`
- Device on same Wi-Fi: `http://<computer-lan-ip>:17890`

Enable **Bridge → Expose on LAN** in the desktop dashboard first. Tap **Test connection** to verify.

## Architecture map

| Path | Purpose |
| --- | --- |
| `api/` | Ktor client + DTOs matching the OpenAPI contract |
| `data/` | Room entities/DAO, DataStore settings |
| `repository/` | Offline task cache and bridge operations |
| `viewmodel/` | StateFlow UI state |
| `ui/` | Compose screens and Material 3 theme |
| `notifications/` | Reminder worker, boot receiver, notification channel |
