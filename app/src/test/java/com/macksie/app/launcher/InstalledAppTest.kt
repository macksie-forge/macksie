package com.macksie.app.launcher

import org.junit.Assert.assertEquals
import org.junit.Test

/**
 * The ALL APPS drawer's whole logic is sorting and seeking
 * (Launcher Slice B); both are proven here without a phone.
 */
class InstalledAppTest {

    private fun app(label: String, pkg: String = "com.example." + label.lowercase()) =
        InstalledApp(label = label, packageName = pkg, activityName = ".Main")

    @Test
    fun sortIsAlphabeticalAndCaseIndifferent() {
        val sorted = sortApps(listOf(app("camera"), app("Bank"), app("apple"), app("Calendar")))
        assertEquals(listOf("apple", "Bank", "Calendar", "camera"), sorted.map { it.label })
    }

    @Test
    fun sortBreaksTiesByPackageSoTheOrderNeverShuffles() {
        val a = app("Files", "org.zeta.files")
        val b = app("Files", "com.alpha.files")
        assertEquals(listOf(b, a), sortApps(listOf(a, b)))
        assertEquals(listOf(b, a), sortApps(listOf(b, a)))
    }

    @Test
    fun blankSeekShowsTheWholeShelf() {
        val apps = listOf(app("One"), app("Two"))
        assertEquals(apps, filterApps(apps, ""))
        assertEquals(apps, filterApps(apps, "   "))
    }

    @Test
    fun seekNarrowsByNameCaseAside() {
        val apps = listOf(app("Camera"), app("Calendar"), app("Maps"))
        assertEquals(listOf("Camera", "Calendar"), filterApps(apps, "ca").map { it.label })
        assertEquals(listOf("Maps"), filterApps(apps, "MAPS").map { it.label })
        assertEquals(emptyList<InstalledApp>(), filterApps(apps, "zzz"))
    }
}
