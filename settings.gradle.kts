pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}
dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
        // LiveKit 2.31.0 (meetings, slice M1) pulls its audio-route
        // helper (com.github.davidliu:audioswitch) from JitPack —
        // the only artifact the house takes from there.
        maven { url = uri("https://jitpack.io") }
    }
}
rootProject.name = "Macksie"
include(":app")
