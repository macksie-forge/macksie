#!/usr/bin/env bash

main() {
    ROOT="${MACKSIE_ROOT:-$HOME/macksie}"
    SDK="${ANDROID_SDK_ROOT:-$HOME/Android/Sdk}"
    AVD_NAME="${MACKSIE_AVD:-macksie-dev-api35}"

    ADB="$SDK/platform-tools/adb"
    EMULATOR="$SDK/emulator/emulator"
    APK="$ROOT/android/app/build/outputs/apk/debug/app-debug.apk"

    BUILD=1
    CLEAN=0

    for argument in "$@"; do
        case "$argument" in
            --no-build)
                BUILD=0
                ;;
            --clean)
                CLEAN=1
                ;;
            --help)
                echo "Usage: macksie-android [--no-build] [--clean]"
                echo
                echo "  --no-build  Reuse the existing APK"
                echo "  --clean     Clear Macksie app data and keys"
                return 0
                ;;
            *)
                echo "Unknown argument: $argument"
                return 1
                ;;
        esac
    done

    if [ ! -x "$ADB" ]; then
        echo "ERROR: adb not found at $ADB"
        return 1
    fi

    if [ ! -x "$EMULATOR" ]; then
        echo "ERROR: emulator not found at $EMULATOR"
        return 1
    fi

    echo "========== MACKSIE ANDROID DEV =========="
    echo "AVD:  $AVD_NAME"
    echo "Root: $ROOT"
    echo

    "$ADB" start-server >/dev/null 2>&1 || true

    SERIAL=$(
        "$ADB" devices |
        awk '$1 ~ /^emulator-/ && $2 == "device" {
            print $1
            exit
        }'
    )

    if [ -z "$SERIAL" ]; then
        if ! "$EMULATOR" -list-avds | grep -Fxq "$AVD_NAME"; then
            echo "ERROR: Android virtual device does not exist: $AVD_NAME"
            return 1
        fi

        echo "Starting Android emulator..."

        nohup "$EMULATOR" \
            @"$AVD_NAME" \
            -gpu host \
            -no-audio \
            -no-boot-anim \
            -no-snapshot-load \
            > /tmp/macksie-emulator.log 2>&1 &

        EMULATOR_PID=$!
        echo "Emulator process: $EMULATOR_PID"
    else
        echo "Using running emulator: $SERIAL"
    fi

    echo "Waiting for Android..."

    for attempt in $(seq 1 120); do
        SERIAL=$(
            "$ADB" devices |
            awk '$1 ~ /^emulator-/ && $2 == "device" {
                print $1
                exit
            }'
        )

        if [ -n "$SERIAL" ]; then
            BOOTED=$(
                "$ADB" -s "$SERIAL" shell \
                    getprop sys.boot_completed 2>/dev/null |
                    tr -d '\r'
            )

            if [ "$BOOTED" = "1" ]; then
                break
            fi
        fi

        printf '.'
        sleep 2
    done

    echo

    if [ -z "$SERIAL" ]; then
        echo "ERROR: Emulator did not become available."
        tail -80 /tmp/macksie-emulator.log 2>/dev/null
        return 1
    fi

    BOOTED=$(
        "$ADB" -s "$SERIAL" shell \
            getprop sys.boot_completed 2>/dev/null |
            tr -d '\r'
    )

    if [ "$BOOTED" != "1" ]; then
        echo "ERROR: Android did not finish booting."
        tail -80 /tmp/macksie-emulator.log 2>/dev/null
        return 1
    fi

    echo "Android ready: $SERIAL"

    echo
    echo "========== HOST CONNECTION =========="

    "$ADB" -s "$SERIAL" reverse --remove tcp:7332 \
        >/dev/null 2>&1 || true

    "$ADB" -s "$SERIAL" reverse tcp:7332 tcp:7332 || {
        echo "ERROR: Could not forward Core port 7332."
        return 1
    }

    echo "Macksie Core is available inside Android at:"
    echo "  http://127.0.0.1:7332"

    if [ "$BUILD" -eq 1 ]; then
        echo
        echo "========== INCREMENTAL BUILD =========="

        (
            cd "$ROOT/android" &&
            ./gradlew assembleDebug
        ) || {
            echo "ERROR: Android build failed."
            return 1
        }
    fi

    if [ ! -f "$APK" ]; then
        echo "ERROR: APK not found at:"
        echo "  $APK"
        return 1
    fi

    echo
    echo "========== INSTALL APK =========="

    "$ADB" -s "$SERIAL" install -r -t "$APK" || {
        echo "ERROR: APK installation failed."
        return 1
    }

    if [ "$CLEAN" -eq 1 ]; then
        echo
        echo "Clearing Macksie app data and cryptographic keys..."
        "$ADB" -s "$SERIAL" shell pm clear com.macksie.home \
            >/dev/null 2>&1 || true
    fi

    echo
    echo "========== LAUNCH MACKSIE =========="

    "$ADB" -s "$SERIAL" logcat -c 2>/dev/null || true
    "$ADB" -s "$SERIAL" shell am force-stop com.macksie.home

    "$ADB" -s "$SERIAL" shell am start \
        -n com.macksie.home/.MainActivity || {
            echo "ERROR: Could not launch Macksie."
            return 1
        }

    sleep 3

    echo
    echo "========== CAPTURE DEVELOPMENT EVIDENCE =========="

    "$ADB" -s "$SERIAL" exec-out screencap -p \
        > /tmp/macksie-emulator-screen.png

    "$ADB" -s "$SERIAL" shell \
        uiautomator dump /sdcard/macksie-window.xml \
        >/dev/null 2>&1 || true

    "$ADB" -s "$SERIAL" exec-out \
        cat /sdcard/macksie-window.xml \
        > /tmp/macksie-emulator-ui.xml 2>/dev/null || true

    "$ADB" -s "$SERIAL" logcat -d -v time 2>&1 |
        grep -Ei \
            'macksie|AndroidRuntime|FATAL EXCEPTION|crash|exception' \
        > /tmp/macksie-android-log.txt || true

    echo
    echo "========== READY =========="
    echo "Serial:       $SERIAL"
    echo "APK:          $APK"
    echo "Core URL:     http://127.0.0.1:7332"
    echo "Screenshot:   /tmp/macksie-emulator-screen.png"
    echo "UI hierarchy: /tmp/macksie-emulator-ui.xml"
    echo "Android logs: /tmp/macksie-android-log.txt"
}

main "$@"
