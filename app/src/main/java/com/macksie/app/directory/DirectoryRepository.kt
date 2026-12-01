package com.macksie.app.directory

/**
 * The business directory roads on the home Core
 * (BUSINESS-DIRECTORY.md §6). Every road rides the member
 * session and acts only as that member. Family accounts are
 * refused on every road, reads included, with the
 * directory's own family sentence; a node with no directory
 * shelved answers with the not-shelved sentence. Every
 * refusal arrives in the Core's own plain words and is
 * carried back whole.
 */
interface DirectoryRepository {
    /** The honesty surface: what the directory holds, from
     *  which release, and what it is. */
    suspend fun coverage(): DirectoryCoverage

    /** Businesses anchored in [placeId]'s subtree, one page:
     *  name order, or newest discussion first when
     *  [discussed] stands. [before] is the last business id
     *  of the previous page, in the list's sort order. */
    suspend fun businessesInPlace(
        placeId: String,
        discussed: Boolean = false,
        limit: Int = 50,
        before: String? = null,
    ): BusinessList

    /** Name search over the directory, scoped to [placeId]'s
     *  subtree when a place is given. */
    suspend fun search(
        query: String,
        placeId: String? = null,
        limit: Int = 50,
        before: String? = null,
    ): BusinessList

    /** One business's page: its facts, its sources, its thread's summary. */
    suspend fun business(bizId: String): BusinessPage

    /** One business's thread, one page. Honest-empty until
     *  the first comment founds it. */
    suspend fun comments(
        bizId: String,
        limit: Int = 50,
        before: String? = null,
    ): DirectoryThread

    /** Speak on a business's thread — founding it on the
     *  first comment. Any member may speak on any business.
     *  A comment may stand as a proposed correction. */
    suspend fun postComment(bizId: String, body: String, correction: Boolean = false): DirectoryComment

    /** Set one of the Ten Marks on a comment. The face offers
     *  Flag; the road takes any of the ten words. */
    suspend fun mark(bizId: String, postId: String, mark: String): DirectoryMarkAnswer
}
