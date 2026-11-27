# Build artifacts

## macOS

Built locally from `apps/desktop`:

```bash
npm run tauri build
```

Output:

- `apps/desktop/src-tauri/target/release/bundle/macos/JARVIS.app`
- `apps/desktop/src-tauri/target/release/bundle/dmg/JARVIS_0.1.0_aarch64.dmg`

Tauri's styled DMG script can time out on newer macOS versions because it uses Finder AppleScript. If that happens, the `.app` bundle is already complete and a plain DMG can be created from it:

```bash
APP=apps/desktop/src-tauri/target/release/bundle/macos/JARVIS.app
OUT=apps/desktop/src-tauri/target/release/bundle/dmg/JARVIS_0.1.0_aarch64.dmg
hdiutil create -volname JARVIS -srcfolder "$APP" -ov -format UDZO "$OUT"
```

## Windows

Windows cannot be bundled from macOS. The same source is built on `windows-latest` by `.github/workflows/desktop.yml`; the run produces `JARVIS_0.1.0_x64-setup.exe` (NSIS) and `JARVIS_0.1.0_x64_en-US.msi`. Download them with:

```bash
gh run download <run-id> -n desktop-windows-latest
```

CI also builds the macOS bundle on `macos-13` (Intel); the Apple Silicon `.app`/`.dmg` are built locally from this repository.

## Android

```bash
cd apps/android
./gradlew test assembleDebug
```

Output:

- `apps/android/app/build/outputs/apk/debug/app-debug.apk`

Signed release APK/AAB is a Phase 4 task.

## Verification status

| Target | Status |
| --- | --- |
| Frontend typecheck/tests/build | Pass |
| Rust tests | Pass |
| macOS `.app` | Pass |
| macOS `.dmg` | Pass via direct `hdiutil` fallback |
| Android unit tests + debug APK | Pass |
| Windows `.msi` + `.exe` installers | Pass via CI (`desktop-windows-latest` artifact) |
| OpenAPI + JSON Schema lint | Pass |
