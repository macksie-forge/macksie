plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
    alias(libs.plugins.ksp)
}

android {
    namespace = "com.macksie.app"
    compileSdk {
        version = release(37) {
            minorApiLevel = 1
        }
    }

    defaultConfig {
        applicationId = "com.macksie.app"
        minSdk = 26
        targetSdk = 36
        versionCode = 1
        versionName = "0.1.0"

        // The account door's base URL. Dev default is the emulator's
        // view of the host loopback, where a dev Core listens on
        // 7331. Override at build time: -PmacksieApiBaseUrl=<url>.
        val apiBaseUrl = providers.gradleProperty("macksieApiBaseUrl")
            .orElse("http://10.0.2.2:7331").get()
        buildConfigField("String", "MACKSIE_API_BASE_URL", "\"$apiBaseUrl\"")

        // The wake house's base URL (the self-hosted ntfy). Only
        // a fallback: the home Core's own answer on /accounts/me
        // names the base it knocks on, and that answer wins —
        // this constant is where the phone reaches when the Core
        // names nothing. Override: -PmacksieWakeBaseUrl=<url>.
        val wakeBaseUrl = providers.gradleProperty("macksieWakeBaseUrl")
            .orElse("https://wake.macksie.com").get()
        buildConfigField("String", "MACKSIE_WAKE_BASE_URL", "\"$wakeBaseUrl\"")

        // The porch's base URL: the public entrance (the website's
        // house), which serves the public reading rooms to anyone,
        // anonymously. A different house from the account door
        // above — the two base URLs never trade paths.
        // Override: -PmacksieEntranceBaseUrl=<url>.
        val entranceBaseUrl = providers.gradleProperty("macksieEntranceBaseUrl")
            .orElse("https://macksie.com").get()
        buildConfigField("String", "MACKSIE_ENTRANCE_BASE_URL", "\"$entranceBaseUrl\"")
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
        }
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
        // GraphHopper's core speaks modern Java; desugaring
        // carries it onto every phone the house runs.
        isCoreLibraryDesugaringEnabled = true
    }

    packaging {
        resources {
            excludes += "/META-INF/{AL2.0,LGPL2.1}"
        }
    }
}

ksp {
    arg("room.schemaLocation", "$projectDir/schemas")
}

kotlin {
    compilerOptions {
        jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17)
    }
}

dependencies {
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    implementation(libs.androidx.lifecycle.runtime.compose)

    implementation(platform(libs.androidx.compose.bom))
    implementation(libs.androidx.compose.ui)
    implementation(libs.androidx.compose.ui.graphics)
    implementation(libs.androidx.compose.ui.tooling.preview)
    implementation(libs.androidx.compose.material3)
    debugImplementation(libs.androidx.compose.ui.tooling)

    // Device-side message store: Room over SQLCipher (see data/db).
    implementation(libs.androidx.room.runtime)
    implementation(libs.androidx.room.ktx)
    ksp(libs.androidx.room.compiler)
    implementation(libs.sqlcipher.android)

    implementation(libs.kotlinx.coroutines.android)

    // THE ROAD (space 28): MapLibre renders the pack's own
    // vector tiles; GraphHopper routes on the pack's graph,
    // on this phone, offline.
    implementation(libs.maplibre.android.sdk)
    implementation(libs.graphhopper.core)
    coreLibraryDesugaring(libs.desugar.jdk.libs)

    // Calls (calls-v1): WebRTC media, Stream's Android SDK.
    implementation(libs.stream.webrtc.android)

    // Meetings (slice M1): LiveKit is the media house — a dumb
    // pipe the Core commands with short-lived tokens. The
    // compose-components artifact carries no 2.31.0 on Maven
    // Central, so the stage renders through the SDK's own
    // TextureViewRenderer (see meetings/MeetingEngine.kt).
    implementation(libs.livekit.android)

    // Playback (completion item (b)): the house player — troll
    // media on the walls, the Ivy's films, the Harp's strings,
    // podcast voices, and the Channels (HLS through the entrance's
    // token gate). media3 is the platform's own player machinery.
    implementation(libs.androidx.media3.exoplayer)
    implementation(libs.androidx.media3.exoplayer.hls)
    implementation(libs.androidx.media3.ui)

    testImplementation(libs.junit)
    testImplementation(libs.org.json)
}

// Meetings (slice M1): LiveKit speaks protobuf-lite, and an older
// full protobuf-java rides in elsewhere in the tree — the two
// share class names and the duplicate-class check refuses both.
// The lite build is the Android-standard one, so the full build
// is shut out of every configuration and the lite one stands.
configurations.configureEach {
    exclude(group = "com.google.protobuf", module = "protobuf-java")
}
dependencies {
    implementation("com.google.protobuf:protobuf-javalite:3.25.9")
}
