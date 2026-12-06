#!/usr/bin/env bash

main() {
    ROOT="${MACKSIE_ROOT:-$HOME/macksie}"
    SDK="${ANDROID_SDK_ROOT:-$HOME/Android/Sdk}"
    ADB="$SDK/platform-tools/adb"

    APP_APK="$ROOT/android/app/build/outputs/apk/debug/app-debug.apk"
    TEST_APK="$ROOT/android/app/build/outputs/apk/androidTest/debug/app-debug-androidTest.apk"

    echo "========== MACKSIE EMULATOR PAIRING TEST =========="

    SERIAL=$(
        "$ADB" devices |
        awk '$1 ~ /^emulator-/ && $2 == "device" {
            print $1
            exit
        }'
    )

    if [ -z "$SERIAL" ]; then
        macksie-android --no-build || return 1

        SERIAL=$(
            "$ADB" devices |
            awk '$1 ~ /^emulator-/ && $2 == "device" {
                print $1
                exit
            }'
        )
    fi

    if [ -z "$SERIAL" ]; then
        echo "ERROR: No Android emulator is available."
        return 1
    fi

    echo "Emulator: $SERIAL"

    "$ADB" -s "$SERIAL" reverse --remove tcp:7332 \
        >/dev/null 2>&1 || true

    "$ADB" -s "$SERIAL" reverse tcp:7332 tcp:7332 \
        || return 1

    echo
    echo "========== BUILD APP AND TEST APK =========="

    (
        cd "$ROOT/android" &&
        ./gradlew \
            assembleDebug \
            assembleDebugAndroidTest
    ) || return 1

    echo
    echo "========== INSTALL APK FILES =========="

    "$ADB" -s "$SERIAL" install -r -t "$APP_APK" \
        || return 1

    "$ADB" -s "$SERIAL" install -r -t "$TEST_APK" \
        || return 1

    "$ADB" -s "$SERIAL" logcat -c \
        >/dev/null 2>&1 || true

    echo
    echo "========== CREATE PAIRING SESSION =========="

    PAIRING_JSON=$(
        curl -sS \
            -X POST \
            -H "Authorization: Bearer $(cat "${HOME}/.config/macksie/auth-token" 2>/dev/null)" \
            http://127.0.0.1:7331/api/v1/pairing/start
    ) || return 1

    PAIRING_CODE=$(
        printf '%s' "$PAIRING_JSON" |
        python3 -c '
import json
import sys
print(json.load(sys.stdin)["code"])
'
    ) || return 1

    echo "Pairing code: $PAIRING_CODE"

    echo
    echo "========== RUN ANDROID TESTS =========="

    TEST_OUTPUT=$(
        "$ADB" -s "$SERIAL" shell am instrument \
            -w \
            -r \
            -e baseUrl http://127.0.0.1:7332 \
            -e pairingCode "$PAIRING_CODE" \
            com.macksie.home.test/androidx.test.runner.AndroidJUnitRunner \
            2>&1
    )

    TEST_RESULT=$?

    printf '%s\n' "$TEST_OUTPUT"

    echo
    echo "========== TRUSTED DEVICE REGISTRY =========="

    DEVICES=$(
        curl -sS \
            -H "Authorization: Bearer $(cat "${HOME}/.config/macksie/auth-token" 2>/dev/null)" \
            http://127.0.0.1:7331/api/v1/trusted-devices \
            2>&1
    )

    printf '%s\n' "$DEVICES" |
        python3 -m json.tool 2>&1 || true

    ANDROID_REGISTERED=$(
        printf '%s' "$DEVICES" |
        python3 -c '
import json
import sys

try:
    devices = json.load(sys.stdin)
except Exception:
    print("no")
    raise SystemExit

print(
    "yes"
    if any(
        device.get("device_type") == "android"
        for device in devices
    )
    else "no"
)
'
    )

    echo
    echo "========== ANDROID LOGS =========="

    "$ADB" -s "$SERIAL" logcat -d -v time 2>&1 |
        grep -Ei \
            'macksie|instrumentation|AndroidRuntime|exception|failure|error' |
        tail -120 || true

    "$ADB" -s "$SERIAL" exec-out screencap -p \
        > /tmp/macksie-emulator-screen.png

    echo
    echo "========== RESULT =========="

    if (
        [ "$TEST_RESULT" -eq 0 ] &&
        printf '%s\n' "$TEST_OUTPUT" |
            grep -q 'OK (' &&
        [ "$ANDROID_REGISTERED" = "yes" ]
    ); then
        echo "PASS: Emulator paired as a trusted Android device."
        return 0
    fi

    echo "FAIL: Emulator pairing did not complete."
    return 1
}

main "$@"
