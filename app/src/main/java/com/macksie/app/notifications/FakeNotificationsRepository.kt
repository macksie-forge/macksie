package com.macksie.app.notifications

import kotlinx.coroutines.delay
import java.util.UUID

/** The sandbox inbox: the whole road walked locally. Seeded
 *  newest first, as the road answers. */
class FakeNotificationsRepository(
    seed: List<MacksieNotification> = emptyList(),
) : NotificationsRepository {

    private val items = seed.toMutableList()
    private var clock = 1_796_000_000L

    /** Test/face helper: stand a new notification at the head. */
    fun stand(
        kind: String,
        summary: String,
        sourceIdentity: String = "",
        payload: String = "",
    ): MacksieNotification {
        val item = MacksieNotification(
            id = UUID.randomUUID().toString(),
            kind = kind,
            owner = "me",
            sourceIdentity = sourceIdentity,
            summary = summary,
            payload = payload,
            createdAtUnix = ++clock,
            read = false,
        )
        items.add(0, item)
        return item
    }

    override suspend fun list(): List<MacksieNotification> {
        delay(20)
        return items.sortedByDescending { it.createdAtUnix }
    }

    override suspend fun markRead(id: String) {
        delay(20)
        val index = items.indexOfFirst { it.id == id }
        if (index < 0) throw IllegalStateException("No such notification.")
        items[index] = items[index].copy(read = true)
    }

    override suspend fun dismiss(id: String) {
        delay(20)
        if (!items.removeAll { it.id == id }) {
            throw IllegalStateException("No such notification.")
        }
    }
}
