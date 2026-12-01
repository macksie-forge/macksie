package com.macksie.app.rooms

import java.io.IOException
import kotlinx.coroutines.delay

/**
 * The fake Rooms road, for the suites and the bench: the
 * Core's own shapes and sentences, kept in memory. One
 * public room stands open beside its board, its host
 * standing in it; the acts move the standing state the way
 * the roads do — join stands you in the room, a line joins
 * the kept stretch, a pin keeps a line, the host's close
 * shuts the room. A family member is refused whole, in the
 * Core's own sentence, before anything is read or written.
 */
class FakeRoomsRepository(
    private val member: String = "maxwell",
    private val family: Boolean = false,
) : RoomsRepository {

    private var nextId = 3L
    private var standingRoom: ChatRoom = OPEN_ROOM
    private val joined = mutableSetOf<String>()

    private fun gate() {
        if (family) throw IOException(RoomsWords.FAMILY_WORDS)
    }

    override suspend fun rooms(): RoomsList {
        delay(30)
        gate()
        return RoomsList(member = member, rooms = listOf(standingRoom.copy(messages = null)))
    }

    override suspend fun room(topicId: String): ChatRoom {
        delay(30)
        gate()
        if (topicId != standingRoom.topicId || !standingRoom.open) {
            throw IOException("No open room stands beside that board.")
        }
        return standingRoom
    }

    override suspend fun open(
        topicId: String,
        door: String,
        invited: List<String>,
        allowTrolls: Boolean,
        slowSeconds: Long,
    ): ChatRoom {
        delay(30)
        gate()
        if (member != standingRoom.host) {
            throw IOException("Only the board's host may open its room.")
        }
        standingRoom = standingRoom.copy(
            door = door,
            invited = invited,
            allowTrolls = allowTrolls,
            slowSeconds = slowSeconds,
            open = true,
        )
        return standingRoom
    }

    override suspend fun close(topicId: String): ChatRoom {
        delay(30)
        gate()
        standingRoom = standingRoom.copy(open = false, presence = emptyList())
        joined.clear()
        return standingRoom
    }

    override suspend fun join(topicId: String, wornName: String) {
        delay(30)
        gate()
        val worn = wornName.trim().ifBlank { member }
        joined.add(topicId)
        if (standingRoom.presence.none { it.member == member }) {
            standingRoom = standingRoom.copy(
                presence = standingRoom.presence + RoomPresence(member, worn, 1_796_500_000L),
            )
        }
    }

    override suspend fun leave(topicId: String) {
        delay(30)
        gate()
        joined.remove(topicId)
        standingRoom = standingRoom.copy(
            presence = standingRoom.presence.filter { it.member != member },
        )
    }

    override suspend fun heartbeat(topicId: String) {
        delay(30)
        gate()
        if (topicId !in joined) throw IOException("You do not stand in this room.")
    }

    override suspend fun post(topicId: String, body: String): RoomMessage {
        delay(30)
        gate()
        if (topicId !in joined) throw IOException("You do not stand in this room.")
        val mine = standingRoom.myPresence(member)
        val line = RoomMessage(
            id = nextId++,
            author = member,
            wornName = mine?.wornName ?: member,
            body = body,
            at = 1_796_500_100L,
            pinned = false,
        )
        val kept = ((standingRoom.messages ?: emptyList()) + line)
            .takeLast(standingRoom.keptStretch)
        standingRoom = standingRoom.copy(messages = kept)
        return line
    }

    override suspend fun pin(topicId: String, messageId: Long) {
        delay(30)
        gate()
        standingRoom = standingRoom.copy(
            messages = standingRoom.messages?.map {
                if (it.id == messageId) it.copy(pinned = true) else it
            },
        )
    }

    override suspend fun mark(topicId: String, messageId: Long, mark: String) {
        delay(30)
        gate()
    }

    companion object {
        /** The standing fixture room, in the road's own
         *  shape: a public room beside the knight's board,
         *  the host standing in it, two lines kept. */
        val OPEN_ROOM = ChatRoom(
            topicId = "plaza:knight:time",
            name = "The Knight's Table",
            host = "knight",
            door = "public",
            invited = emptyList(),
            allowTrolls = false,
            slowSeconds = 0,
            open = true,
            keptStretch = 50,
            presence = listOf(
                RoomPresence(member = "knight", wornName = "Sir Knight", joinedAt = 1_796_400_000L),
                RoomPresence(member = "dame", wornName = "dame", joinedAt = 1_796_450_000L),
            ),
            messages = listOf(
                RoomMessage(
                    id = 1,
                    author = "knight",
                    wornName = "Sir Knight",
                    body = "The room stands open. Speak as it happens.",
                    at = 1_796_460_000L,
                    pinned = true,
                ),
                RoomMessage(
                    id = 2,
                    author = "dame",
                    wornName = "dame",
                    body = "Standing here a moment, then the road.",
                    at = 1_796_470_000L,
                    pinned = false,
                ),
            ),
        )
    }
}
