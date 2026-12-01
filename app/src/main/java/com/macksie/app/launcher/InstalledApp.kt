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

/** The essentials pinned at the drawer's top, in their standing
 *  order: Phone, Messages, Camera, Settings. A tile stands only
 *  for an essential the phone actually has - this shaping is
 *  pure, so the suites pin it with fakes; the Android side only
 *  resolves which keys the phone answers for. */
object EssentialPins {
    val ORDER: List<String> = listOf("phone", "messages", "camera", "settings")

    /** The pinned order, kept to the essentials present. */
    fun pin(present: Collection<String>): List<String> =
        ORDER.filter { it in present }
}

/** A one-bit store: has the Home-role ask already happened?
 *  The screen backs it with SharedPreferences; the suites back
 *  it with a fake. */
interface AskedStore {
    fun read(): Boolean
    fun write(value: Boolean)
}

/**
 * The Home-role ask law (Slice B): ask ONCE, after first entry.
 * The claim is written before the system's asking opens, so
 * whatever the member answers - yes, no, or a dismissal - the
 * ask never happens again. A decline is persisted by the same
 * claim: answered is answered. If Macksie already stands as
 * home, there is nothing to ask.
 */
class HomeRoleGate(private val store: AskedStore) {
    fun shouldAsk(isDefaultHome: Boolean): Boolean =
        !store.read() && !isDefaultHome

    /** Claim the one ask. True only for the caller who may ask. */
    fun claim(isDefaultHome: Boolean): Boolean {
        if (!shouldAsk(isDefaultHome)) return false
        store.write(true)
        return true
    }
}

/** The persisted key of the Home-role claim, in one place. */
object HomeRoleAsk {
    const val PREF_KEY: String = "home-role-asked"
}
