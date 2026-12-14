package com.macksie.app.tv

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * Source and manifest checks for the TV face. No physical TV is involved:
 * these read the files the APK is built from.
 */
class TvTreeChecksTest {
    private val root: File = generateSequence(File("").absoluteFile) { it.parentFile }
        .first { File(it, "app/src/main/AndroidManifest.xml").isFile }
    private val main = File(root, "app/src/main")
    private val manifest = File(main, "AndroidManifest.xml").readText()
    private val tvSources = File(main, "java/com/macksie/app/tv").walkTopDown().filter { it.extension == "kt" }.toList()
    private val iptvSources = File(main, "java/com/macksie/app/iptv").walkTopDown().filter { it.extension == "kt" }.toList()

    /** The <activity> element for a class, by name. */
    private fun activityBlock(name: String): String {
        val start = manifest.indexOf("android:name=\"$name\"")
        assertTrue("$name declared", start > 0)
        val open = manifest.lastIndexOf("<activity", start)
        return manifest.substring(open, manifest.indexOf("</activity>", start))
    }

    @Test fun tvActivityIsTheLeanbackLauncherDoor() {
        val block = activityBlock(".tv.TvActivity")
        assertTrue(block.contains("android.intent.category.LEANBACK_LAUNCHER"))
        assertTrue(block.contains("android:exported=\"true\""))
        assertTrue(block.contains("android:banner=\"@drawable/tv_banner\""))
        assertTrue(File(main, "res/drawable/tv_banner.xml").isFile)
    }

    @Test fun phoneDoorStaysAndTvDoorIsNotAPhoneLauncher() {
        assertTrue(activityBlock(".MainActivity").contains("android.intent.category.LAUNCHER"))
        assertFalse(activityBlock(".tv.TvActivity").contains("category.LAUNCHER\""))
    }

    @Test fun touchscreenAndLeanbackAreNotRequired() {
        assertTrue(Regex("""android.hardware.touchscreen"\s+android:required="false"""").containsMatchIn(manifest))
        assertTrue(Regex("""android.software.leanback"\s+android:required="false"""").containsMatchIn(manifest))
    }

    @Test fun everyFeatureImpliedByAPermissionIsOptional() {
        // A TV usually has no camera/mic/GPS/telephony; a required feature would hide the app from it.
        for (f in listOf("camera", "microphone", "location", "location.gps", "telephony", "wifi")) {
            assertTrue(f, Regex("""android.hardware.${Regex.escape(f)}"\s+android:required="false"""").containsMatchIn(manifest))
        }
        assertFalse(Regex("""<uses-feature[^>]*required="true"""").containsMatchIn(manifest))
    }

    @Test fun noTouchOnlyGestureApisInTheTvFace() {
        for (f in tvSources) {
            val t = f.readText()
            for (banned in listOf("detectTapGestures", "detectDragGestures", "pointerInput", "transformable", "combinedClickable", "swipeable", "draggable", "HorizontalPager", "VerticalPager")) {
                assertFalse("${f.name} uses $banned", t.contains(banned))
            }
        }
    }

    @Test fun everyTvControlIsFocusableByConstruction() {
        // Interactive things are TvTarget/TvButton (focus ring + OK) or the house's own text fields.
        for (f in tvSources) {
            val t = f.readText()
            assertFalse("${f.name} uses a bare clickable outside the kit", f.name != "TvKit.kt" && Regex("""\.clickable\(""").containsMatchIn(t))
            assertFalse("${f.name} uses a bare Button", Regex("""\bButton\(|\bTextButton\(|\bOutlinedButton\(""").containsMatchIn(t))
        }
        val kit = File(main, "java/com/macksie/app/tv/TvKit.kt").readText()
        assertTrue(kit.contains("onFocusChanged") && kit.contains("BorderStroke(5.dp"))
    }

    @Test fun typeIsBigEnoughForTenFeet() {
        val kit = File(main, "java/com/macksie/app/tv/TvKit.kt").readText()
        val sizes = Regex("""fontSize = (\d+)\.sp""").findAll(kit).map { it.groupValues[1].toInt() }.toList()
        assertTrue(sizes.isNotEmpty())
        assertTrue("smallest $sizes", sizes.min() >= TvType.MIN_SP)
        for (f in tvSources) {
            for (m in Regex("""fontSize = (\d+)\.sp""").findAll(f.readText())) assertTrue(f.name, m.groupValues[1].toInt() >= TvType.MIN_SP)
        }
    }

    @Test fun purpleLawNoTealNoGoldChromeInTheTvFace() {
        for (f in tvSources) {
            val t = f.readText()
            assertFalse("${f.name} names teal", Regex("teal", RegexOption.IGNORE_CASE).containsMatchIn(t))
            assertFalse("${f.name} uses gold", Regex("Gold|Brass").containsMatchIn(t))
            // every raw colour literal must be purple/lavender/black/white/lavender-grey (R and B at least G)
            for (m in Regex("""Color\(0xFF([0-9A-Fa-f]{6})\)""").findAll(t)) {
                val v = m.groupValues[1]
                val r = v.substring(0, 2).toInt(16); val g = v.substring(2, 4).toInt(16); val b = v.substring(4, 6).toInt(16)
                assertTrue("${f.name} $v not teal/green", g <= r || g <= b)
                assertTrue("${f.name} $v is not blue-green", !(g > r && b > r))
            }
        }
        assertTrue(File(main, "res/drawable/tv_banner.xml").readText().contains("#5E2B97"))
    }

    @Test fun noLoggingAnywhereAerialOrIptvTouches() {
        for (f in tvSources + iptvSources) {
            val t = f.readText()
            assertFalse("${f.name} logs", Regex("""\bLog\.[a-z]\(|println\(|Timber|printStackTrace|System\.out""").containsMatchIn(t))
        }
    }

    @Test fun aerialHasNoRoadToACoreOrAnotherMember() {
        val vault = File(main, "java/com/macksie/app/tv/AerialVault.kt").readText()
        for (banned in listOf("HttpURLConnection", "URL(", "okhttp", "pushToCore", "pullFromCore", "saveIptv", "setIptv", "SharedPreferences", "sessionManager", "TrollRepository")) {
            assertFalse("vault mentions $banned", vault.contains(banned))
        }
        for (f in tvSources) {
            val t = f.readText()
            for (banned in listOf("pushToCore", "pullFromCore", "saveIptv", "setIptv", "IptvStore", "SharedPreferences")) {
                assertFalse("${f.name} mentions $banned", t.contains(banned))
            }
        }
    }

    @Test fun noCredentialsOrProviderAddressesAreShippedInTheTvFaceOrItsTests() {
        // Provider-style URLs with a user:pass path or query are the IPTV tell.
        val tell = Regex("""https?://[^\s"']+/(live|movie|series)/[^/\s"']+/[^/\s"']+/""")
        val query = Regex("""[?&]username=[^&\s"']+&password=""")
        val tests = File(root, "app/src/test/java/com/macksie/app/tv").walkTopDown().filter { it.extension == "kt" }
        for (f in tvSources + tests) {
            val t = f.readText()
            assertFalse("${f.name} has a provider-shaped address", tell.containsMatchIn(t) || query.containsMatchIn(t))
        }
        // Test fixtures in this lane use only .invalid addresses.
        for (f in tests) for (m in Regex("""https?://[a-z0-9.\-]+""").findAll(f.readText())) {
            assertTrue("${f.name}: ${m.value}", m.value.endsWith(".invalid") || m.value == "https://" || m.value == "http://")
        }
    }

    @Test fun theTvFaceBuildsOnTheSharedCoreAndPlayerNotAFork() {
        val root = File(main, "java/com/macksie/app/tv/TvActivity.kt").readText()
        for (shared in listOf("app.sessionManager", "app.localTroll", "app.libraryRepository", "app.harpRepository", "app.playerHost", "DeviceJoinScreen", "KeepScreen")) {
            assertTrue(shared, root.contains(shared))
        }
        assertTrue(File(main, "java/com/macksie/app/tv/TvAerial.kt").readText().contains("app.iptvRepository"))
    }

    @Test fun troll_isWorkingAndKeepIsNameAndPasswordOnly() {
        val activity = File(main, "java/com/macksie/app/tv/TvActivity.kt").readText()
        assertTrue(activity.contains("app.localTroll.standing()"))
        // The Keep step is the house's own: name + password, no roundtable assignment on this face.
        for (f in tvSources) assertFalse(f.name, Regex("roundtable", RegexOption.IGNORE_CASE).containsMatchIn(f.readText()))
    }
}
