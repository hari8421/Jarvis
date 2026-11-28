#!/usr/bin/env bash
# Run the checks used by CI, continuing past failures to produce a full summary.

set -uo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DESKTOP_DIR="$ROOT_DIR/apps/desktop"
ANDROID_DIR="$ROOT_DIR/apps/android"
RESULTS=""
FAILED=0

record() {
  local status="$1" label="$2" detail="${3:-}"
  RESULTS="${RESULTS}${status}  ${label}${detail:+ (${detail})}\n"
}

run_step() {
  local label="$1" dir="$2" code
  shift 2
  printf '\n==> %s\n' "$label"
  if (cd "$dir" && "$@"); then
    record PASS "$label"
  else
    code=$?
    record FAIL "$label" "exit $code"
    FAILED=$((FAILED + 1))
  fi
}

skip_step() {
  printf '\n==> %s: skipped\n' "$1"
  record SKIP "$1" "$2"
}

if [ -f "$DESKTOP_DIR/package.json" ]; then
  run_step 'Desktop: npm run check && npm run test' "$DESKTOP_DIR" bash -c 'npm run check && npm run test'
else
  skip_step 'Desktop checks/tests' 'no apps/desktop/package.json'
fi

if [ -f "$DESKTOP_DIR/src-tauri/Cargo.toml" ]; then
  run_step 'Rust: cargo test' "$DESKTOP_DIR" cargo test --manifest-path src-tauri/Cargo.toml
else
  skip_step 'Rust tests' 'no apps/desktop/src-tauri/Cargo.toml'
fi

if [ -x "$ANDROID_DIR/gradlew" ]; then
  # Android Gradle Plugin 8.7 supports JDK 17/21. Local machines may default to
  # a newer JDK, so prefer an installed compatible JDK when one is available.
  if [ -z "${JAVA_HOME:-}" ]; then
    for candidate in \
      /opt/homebrew/opt/openjdk@21/libexec/openjdk.jdk/Contents/Home \
      /opt/homebrew/opt/openjdk@17/libexec/openjdk.jdk/Contents/Home; do
      if [ -x "$candidate/bin/java" ]; then
        export JAVA_HOME="$candidate"
        break
      fi
    done
    if [ -z "${JAVA_HOME:-}" ] && command -v /usr/libexec/java_home >/dev/null 2>&1; then
      detected_java="$(/usr/libexec/java_home -v 21 2>/dev/null || /usr/libexec/java_home -v 17 2>/dev/null || true)"
      if [ -n "$detected_java" ]; then
        export JAVA_HOME="$detected_java"
      fi
    fi
  fi
  if [ -z "${ANDROID_HOME:-}" ] && [ -d "$HOME/Library/Android/sdk" ]; then
    export ANDROID_HOME="$HOME/Library/Android/sdk"
  fi
  # A clean build avoids stale Android resource intermediates on macOS.
  run_step 'Android: ./gradlew clean test --no-build-cache' "$ANDROID_DIR" ./gradlew clean test --no-build-cache
else
  if [ -f "$ANDROID_DIR/gradlew" ]; then
    skip_step 'Android tests' 'gradlew is not executable (run: chmod +x apps/android/gradlew)'
  else
    skip_step 'Android tests' 'no apps/android/gradlew'
  fi
fi

if command -v npx >/dev/null 2>&1; then
  run_step 'Contracts: OpenAPI + JSON Schema' "$ROOT_DIR" bash -c \
    'npx --yes @redocly/cli@latest lint packages/contracts/openapi.yaml && npx --yes ajv-cli@latest compile --spec=draft2020 -s packages/contracts/schema.json'
else
  skip_step 'Contract lint' 'npx not available'
fi

printf '\n--- Summary ---\n'
printf '%b' "$RESULTS"
if [ "$FAILED" -gt 0 ]; then
  printf '\n%d check(s) failed.\n' "$FAILED"
  exit 1
fi
printf '\nAll available checks passed.\n'
