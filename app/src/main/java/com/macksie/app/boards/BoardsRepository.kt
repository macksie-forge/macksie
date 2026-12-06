package com.macksie.app.boards

/**
 * The seed boards — the commons reading-and-speaking space.
 * Boards are the Core's public record inside the kingdom
 * (every member reads the same boards), so, like the Table,
 * this repository keeps no Room table of its own: reads go
 * to the Core each time and a per-phone copy could only
 * drift from the common truth. Every refusal arrives in the
 * Core's own plain words and is carried back whole.
 */
interface BoardsRepository {
    /** Every board a seed has founded, in founding order. */
    suspend fun boards(): List<BoardSummary>

    /** One board read whole. Throws the Core's own sentence
     *  if no seed founded a board under that name. */
    suspend fun board(topicId: String): BoardDetail

    /** Speak on a founded board. The session names the
     *  author. A demoted member's post is born held and the
     *  answer says so; a frozen account is refused in the
     *  Table's own sentence. With [parentPostId] the words
     *  stand as a reply to that post (one level deep); the
     *  parent post's author is notified once by the Core. */
    suspend fun post(topicId: String, body: String, parentPostId: String? = null): BoardPost
}
