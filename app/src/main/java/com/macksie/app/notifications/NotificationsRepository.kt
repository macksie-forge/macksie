package com.macksie.app.notifications

/** The notification roads on the home Core: the member's own
 *  inbox only, newest first. Read and dismiss act on one of the
 *  caller's own ids; any other id answers non-200. */
interface NotificationsRepository {
    suspend fun list(): List<MacksieNotification>
    suspend fun markRead(id: String)
    suspend fun dismiss(id: String)
}
