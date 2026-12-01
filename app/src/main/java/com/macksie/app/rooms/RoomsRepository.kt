package com.macksie.app.rooms

/**
 * The Rooms roads on the home Core (routes/rooms.rs). Every
 * road rides the member session and acts only as that
 * member. A refusal arrives in the Core's own plain words
 * and is carried back whole — the family sentence included.
 */
interface RoomsRepository {

    /** The open rooms this member's name may read. */
    suspend fun rooms(): RoomsList

    /** One room, with its kept stretch of talk. */
    suspend fun room(topicId: String): ChatRoom

    /** Open the room beside a board I host. */
    suspend fun open(
        topicId: String,
        door: String,
        invited: List<String>,
        allowTrolls: Boolean,
        slowSeconds: Long,
    ): ChatRoom

    /** Close my room (the host's act). */
    suspend fun close(topicId: String): ChatRoom

    /** Stand in a room, under a worn name (blank = my own). */
    suspend fun join(topicId: String, wornName: String)

    /** Step out of a room. */
    suspend fun leave(topicId: String)

    /** Keep my standing in a room (presence fades without
     *  it — the Core sweeps the quiet after ninety seconds). */
    suspend fun heartbeat(topicId: String)

    /** Speak a line in a room I stand in. */
    suspend fun post(topicId: String, body: String): RoomMessage

    /** Pin a line to the room's board (the host's road from
     *  ephemeral to standing). */
    suspend fun pin(topicId: String, messageId: Long)

    /** Place one of the Ten Marks on a line. */
    suspend fun mark(topicId: String, messageId: Long, mark: String)
}
