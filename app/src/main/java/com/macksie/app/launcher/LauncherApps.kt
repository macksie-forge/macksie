package com.macksie.app.launcher

import android.app.role.RoleManager
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ShortcutInfo
import android.graphics.Rect
import android.os.Build
import android.os.Process
import android.provider.MediaStore
import android.provider.Settings
import android.content.pm.LauncherApps as SystemLauncherApps

/**
 * The Android side of launcher mode (Slice B): reading the
 * phone's launchable apps, resolving the essentials, and the
 * Home-role questions. Everything here is a thin, honest wrapper
 * over the system's own machinery — Macksie launches the phone's
 * apps; it never reimplements or replaces them, and it never
 * removes or disables the stock launcher.
 */
object LauncherApps {

    /** Every launchable app on the phone, in the drawer's order.
     *  Macksie itself is left off the shelf — it is the face the
     *  drawer opens from. Visibility of these apps is granted by
     *  the manifest's <queries> for MAIN+LAUNCHER intents. */
    fun loadApps(context: Context): List<InstalledApp> {
        val pm = context.packageManager
        val intent = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER)
        val found = runCatching {
            pm.queryIntentActivities(intent, PackageManager.MATCH_ALL)
        }.getOrDefault(emptyList())
        val apps = found.mapNotNull { info ->
            val activity = info.activityInfo ?: return@mapNotNull null
            if (activity.packageName == context.packageName) return@mapNotNull null
            InstalledApp(
                label = info.loadLabel(pm).toString(),
                packageName = activity.packageName,
                activityName = activity.name,
            )
        }
        return sortApps(apps.distinctBy { it.packageName to it.activityName })
    }

    /** Open one of the phone's apps at its own front door. */
    fun launch(context: Context, app: InstalledApp) {
        val intent = Intent(Intent.ACTION_MAIN)
            .addCategory(Intent.CATEGORY_LAUNCHER)
            .setComponent(ComponentName(app.packageName, app.activityName))
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        runCatching { context.startActivity(intent) }
    }

    // -- The essentials -------------------------------------------
    //
    // The phone's core functions, resolved against the phone's
    // OWN defaults (its chosen dialer, its messages app, …).
    // A tile stands only if the phone answers for it.

    /** One essential: a stable key, and the intent that opens it.
     *  The tile wears the resolved app's OWN icon and name — the
     *  phone's speech about itself, borrowed by no sign of the
     *  house's. */
    data class Essential(val key: String, val intent: Intent)

    fun essentials(context: Context): List<Essential> {
        val pm = context.packageManager
        val byKey = mapOf(
            "phone" to Essential("phone", Intent(Intent.ACTION_DIAL)),
            "messages" to Essential(
                "messages",
                Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_APP_MESSAGING),
            ),
            // The camera: the system's own still-image door.
            "camera" to Essential("camera", Intent(MediaStore.INTENT_ACTION_STILL_IMAGE_CAMERA)),
            "settings" to Essential("settings", Intent(Settings.ACTION_SETTINGS)),
        )
        // A tile stands only if the phone answers for it; the
        // pinned order is EssentialPins' pure shaping.
        val present = byKey.filterValues { candidate ->
            runCatching {
                pm.resolveActivity(candidate.intent, PackageManager.MATCH_DEFAULT_ONLY)
            }.getOrNull() != null
        }.keys
        return EssentialPins.pin(present).map { byKey.getValue(it) }
    }

    /** The face of an essential: the icon and name of the app the
     *  phone itself would open for it, or null if it has none. */
    fun essentialFace(context: Context, essential: Essential): Pair<android.graphics.drawable.Drawable, String>? {
        val pm = context.packageManager
        val resolved = runCatching {
            pm.resolveActivity(essential.intent, PackageManager.MATCH_DEFAULT_ONLY)
        }.getOrNull() ?: return null
        val icon = runCatching { resolved.loadIcon(pm) }.getOrNull() ?: return null
        return icon to resolved.loadLabel(pm).toString()
    }

    fun openEssential(context: Context, essential: Essential) {
        runCatching {
            context.startActivity(
                essential.intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
            )
        }
    }

    // -- App shortcuts --------------------------------------------
    //
    // The long-press actions an app publishes for itself, read
    // through the system's LauncherApps road — the same road the
    // stock launchers walk. The platform guards it: the road
    // answers only the phone's CHOSEN home app, so a refusal here
    // is the platform's law, reported in plain words, never
    // worked around.

    /** One published shortcut: the app's own words for itself. */
    data class AppShortcut(
        val id: String,
        val packageName: String,
        val shortLabel: String,
        val longLabel: String,
    )

    /** A shortcuts answer: what the app published, or the
     *  platform's refusal in plain words. */
    sealed interface ShortcutsAnswer {
        data class Available(val shortcuts: List<AppShortcut>) : ShortcutsAnswer
        data class Refused(val reason: String) : ShortcutsAnswer
    }

    /** The ShortcutInfo behind each AppShortcut last read, kept
     *  so its icon can be drawn and it can be started. */
    private val shortcutCache = mutableMapOf<String, ShortcutInfo>()

    fun shortcuts(context: Context, packageName: String): ShortcutsAnswer {
        val service = context.getSystemService(SystemLauncherApps::class.java)
            ?: return ShortcutsAnswer.Refused("The phone offers no shortcut road.")
        val query = SystemLauncherApps.ShortcutQuery()
            .setPackage(packageName)
            .setQueryFlags(
                SystemLauncherApps.ShortcutQuery.FLAG_MATCH_DYNAMIC or
                    SystemLauncherApps.ShortcutQuery.FLAG_MATCH_MANIFEST or
                    SystemLauncherApps.ShortcutQuery.FLAG_MATCH_PINNED,
            )
        val found = try {
            service.getShortcuts(query, Process.myUserHandle())
        } catch (e: SecurityException) {
            return ShortcutsAnswer.Refused(
                "The phone shows an app's shortcuts only to its chosen home. " +
                    "Make Macksie the home app and they appear.",
            )
        } catch (e: Exception) {
            return ShortcutsAnswer.Refused("That app's shortcuts could not be read.")
        } ?: return ShortcutsAnswer.Available(emptyList())
        val shortcuts = found.filter { it.isEnabled }.map { info ->
            shortcutCache[packageName + "/" + info.id] = info
            AppShortcut(
                id = info.id,
                packageName = packageName,
                shortLabel = info.shortLabel?.toString()?.ifBlank { null }
                    ?: info.longLabel?.toString().orEmpty(),
                longLabel = info.longLabel?.toString().orEmpty(),
            )
        }
        return ShortcutsAnswer.Available(shortcuts)
    }

    /** A shortcut's own icon, as the system draws it. */
    fun shortcutIcon(context: Context, shortcut: AppShortcut): android.graphics.drawable.Drawable? {
        val service = context.getSystemService(SystemLauncherApps::class.java) ?: return null
        val info = shortcutCache[shortcut.packageName + "/" + shortcut.id] ?: return null
        return runCatching { service.getShortcutIconDrawable(info, 0) }.getOrNull()
    }

    /** Start one of an app's published shortcuts. */
    fun startShortcut(context: Context, shortcut: AppShortcut): Boolean {
        val service = context.getSystemService(SystemLauncherApps::class.java) ?: return false
        return runCatching {
            service.startShortcut(
                shortcut.packageName,
                shortcut.id,
                Rect(),
                null,
                Process.myUserHandle(),
            )
            true
        }.getOrDefault(false)
    }

    // -- The home role --------------------------------------------

    /** Is Macksie this phone's home app right now? */
    fun isDefaultHome(context: Context): Boolean {
        val intent = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_HOME)
        val resolved = runCatching {
            context.packageManager.resolveActivity(intent, PackageManager.MATCH_DEFAULT_ONLY)
        }.getOrNull() ?: return false
        return resolved.activityInfo?.packageName == context.packageName
    }

    /**
     * The intent that ASKS for the Home role — the system's own
     * asking, which the user may always refuse: the RoleManager's
     * request on Android 10+, the home-settings screen as the
     * fallback. Asking is all this ever does; choosing is the
     * user's act, in the system's own house.
     */
    fun homeRoleRequestIntent(context: Context): Intent {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            val roles = context.getSystemService(RoleManager::class.java)
            if (roles != null &&
                roles.isRoleAvailable(RoleManager.ROLE_HOME) &&
                !roles.isRoleHeld(RoleManager.ROLE_HOME)
            ) {
                return roles.createRequestRoleIntent(RoleManager.ROLE_HOME)
            }
        }
        return homeSettingsIntent(context)
    }

    /**
     * "My old home": the system's home-settings screen, where the
     * default home app is chosen — the plain-words escape hatch.
     * The stock launcher is never removed or disabled; this door
     * simply leads back to the choosing.
     */
    fun homeSettingsIntent(context: Context): Intent {
        val pm = context.packageManager
        val chain = listOf(
            Intent(Settings.ACTION_HOME_SETTINGS),
            Intent(Settings.ACTION_MANAGE_DEFAULT_APPS_SETTINGS),
            Intent(Settings.ACTION_SETTINGS),
        )
        return chain.firstOrNull { candidate ->
            runCatching {
                pm.resolveActivity(candidate, PackageManager.MATCH_DEFAULT_ONLY)
            }.getOrNull() != null
        } ?: Intent(Settings.ACTION_SETTINGS)
    }
}
