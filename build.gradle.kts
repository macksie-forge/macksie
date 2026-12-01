// Root build file. Versions live in gradle/libs.versions.toml.
// AGP 9 has built-in Kotlin support: the kotlin-android plugin is NOT applied.
plugins {
    alias(libs.plugins.android.application) apply false
    alias(libs.plugins.kotlin.compose) apply false
    alias(libs.plugins.ksp) apply false
}
