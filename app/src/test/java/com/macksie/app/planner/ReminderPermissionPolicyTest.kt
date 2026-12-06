package com.macksie.app.planner

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The notification-permission decision (run 16, finding 4).
 * Before this run the planner never asked for POST_NOTIFICATIONS,
 * so on Android 13+ a saved reminder's knock was dropped by the
 * phone in silence. These pin the decision: ask exactly when a
 * reminder was saved and its knock could not be shown.
 */
class ReminderPermissionPolicyTest {

    @Test
    fun beforeAndroid13ThereIsNoPermissionToAskFor() {
        assertEquals(
            ReminderPermissionPolicy.Standing.NOT_NEEDED,
            ReminderPermissionPolicy.standing(sdkInt = 32, permissionGranted = false),
        )
        assertFalse(
            ReminderPermissionPolicy.shouldAskOnSave(
                sdkInt = 32, permissionGranted = false, remindAt = 1_800_000_000L,
            ),
        )
    }

    @Test
    fun android13WithoutThePermissionStandsOff() {
        assertEquals(
            ReminderPermissionPolicy.Standing.OFF,
            ReminderPermissionPolicy.standing(sdkInt = 33, permissionGranted = false),
        )
        assertEquals(
            ReminderPermissionPolicy.Standing.OFF,
            ReminderPermissionPolicy.standing(sdkInt = 35, permissionGranted = false),
        )
    }

    @Test
    fun android13WithThePermissionStandsAllowed() {
        assertEquals(
            ReminderPermissionPolicy.Standing.ALLOWED,
            ReminderPermissionPolicy.standing(sdkInt = 33, permissionGranted = true),
        )
        assertFalse(
            ReminderPermissionPolicy.shouldAskOnSave(
                sdkInt = 33, permissionGranted = true, remindAt = 1_800_000_000L,
            ),
        )
    }

    @Test
    fun askExactlyWhenAReminderWasSavedAndTheKnockCannotShow() {
        assertTrue(
            ReminderPermissionPolicy.shouldAskOnSave(
                sdkInt = 34, permissionGranted = false, remindAt = 1_800_000_000L,
            ),
        )
        // Saving an item with no reminder never asks.
        assertFalse(
            ReminderPermissionPolicy.shouldAskOnSave(
                sdkInt = 34, permissionGranted = false, remindAt = null,
            ),
        )
    }

    @Test
    fun theOffLineAndMissedKnockWordsArePlain() {
        assertTrue(PlannerWords.NOTIFICATIONS_OFF_LINE.contains("Notifications are off"))
        assertTrue(PlannerWords.NOTIFICATIONS_OFF_LINE.contains("cannot knock"))
        assertEquals("ALLOW NOTIFICATIONS", PlannerWords.NOTIFICATIONS_ALLOW)
        assertEquals(
            "One reminder came due while notifications were off, so it could not knock: \"Push-ups\".",
            PlannerWords.missedKnocksWords(1, "Push-ups"),
        )
        assertTrue(
            PlannerWords.missedKnocksWords(3, "Brush teeth")
                .startsWith("3 reminders came due while notifications were off"),
        )
    }
}
