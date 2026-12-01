package com.macksie.app.launcher

/**
 * One launchable app on this phone, as the ALL APPS drawer
 * (Launcher Slice B, APP-OPENING-AND-LAUNCHER.md §5) sees it:
 * its own name for itself, and the address that opens it.
 *
 * This file is deliberately free of Android imports — the
 * sorting and seeking below are the drawer's whole logic, and
 * they are proven by plain unit tests. The Android side (asking
 * the package manager, loading icons, firing intents) lives in
 * LauncherApps.kt and the drawer screen.
 */
data class InstalledApp(
    val label: String,
    val packageName: String,
    val activityName: String,
)

/** The drawer's order: alphabetical by the app's own name for
 *  itself, indifferent to case; ties fall to the package name so
 *  the order never shuffles between visits. */
fun sortApps(apps: List<InstalledApp>): List<InstalledApp> =
    apps.sortedWith(
        compareBy<InstalledApp, String>(String.CASE_INSENSITIVE_ORDER) { it.label }
            .thenBy { it.packageName },
    )

/** Seek: the drawer's search is search-first by canon — typing
 *  narrows the shelf to the names that carry the typed string,
 *  case aside. A blank seek shows the whole shelf. */
fun filterApps(apps: List<InstalledApp>, query: String): List<InstalledApp> {
    val needle = query.trim()
    if (needle.isEmpty()) return apps
    return apps.filter { it.label.contains(needle, ignoreCase = true) }
}
