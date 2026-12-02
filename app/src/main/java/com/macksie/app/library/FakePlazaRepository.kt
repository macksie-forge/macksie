package com.macksie.app.library

/**
 * The Plaza wall's fake, in the Core fixture's own voice (the
 * sibling tree's http_library_plaza.rs): the harbour picture
 * the lab owner knight put up, and a HEIC the wall refuses.
 * The gates stand in the Core's order — family first, then
 * the owner, then the kind — and every refusal is the Core's
 * own sentence, whole. The wall's bytes are the stripped
 * copy's: the fixture's clean JPEG, never the EXIF original.
 */
class FakePlazaRepository(
    private val member: String = "knight",
    private val owner: String = "knight",
    private val family: Boolean = false,
) : PlazaActs {

    private val wall = mutableListOf<PlazaEntry>()

    override suspend fun publish(path: String): PlazaEntry {
        if (family) throw LibraryRepository.LibraryFailure(PlazaWords.FAMILY_WORDS)
        if (!member.equals(owner, ignoreCase = true)) {
            throw LibraryRepository.LibraryFailure(PlazaWords.OWNER_WORDS)
        }
        if (PlazaWords.unstrippableWords(path) != null) {
            throw LibraryRepository.LibraryFailure(PlazaWords.UNSTRIPPABLE_WORDS)
        }
        wall.firstOrNull { it.path == path }?.let { return it }
        val entry = PlazaEntry(
            id = "lab-wall-1",
            path = path,
            name = path.substringAfterLast('/'),
            size = CLEAN_JPEG.size.toLong(),
            publishedAt = 1_700_000_000L,
            by = member.lowercase(),
        )
        wall += entry
        return entry
    }

    override suspend fun unpublish(path: String): PlazaEntry {
        if (family) throw LibraryRepository.LibraryFailure(PlazaWords.FAMILY_WORDS)
        if (!member.equals(owner, ignoreCase = true)) {
            throw LibraryRepository.LibraryFailure(PlazaWords.OWNER_WORDS)
        }
        val entry = wall.firstOrNull { it.path == path }
            ?: throw LibraryRepository.LibraryFailure(PlazaWords.NOT_PUBLISHED_WORDS)
        wall -= entry
        return entry
    }

    override suspend fun plazaWall(): PlazaWall = PlazaWall(items = wall.toList(), total = wall.size)

    override suspend fun plazaBytes(id: String): ByteArray {
        if (wall.none { it.id == id }) {
            throw LibraryRepository.LibraryFailure(PlazaWords.NOT_PUBLISHED_WORDS)
        }
        return CLEAN_JPEG.copyOf()
    }

    companion object {
        /** The fixture's stripped JPEG: SOI, the JFIF APP0, the
         *  quantisation table, and the scan tail — the EXIF
         *  APP1 and the comment segment the full fixture
         *  carries are gone, exactly as the Core's strip
         *  leaves it. */
        val CLEAN_JPEG: ByteArray = byteArrayOf(
            0xFF.toByte(), 0xD8.toByte(),
            0xFF.toByte(), 0xE0.toByte(), 0x00, 0x07, 0x4A, 0x46, 0x49, 0x46, 0x00,
            0xFF.toByte(), 0xDB.toByte(), 0x00, 0x12,
        ) + ByteArray(16) { 7 } + byteArrayOf(
            0xFF.toByte(), 0xDA.toByte(), 0x00, 0x08, 1, 2, 3, 0xFF.toByte(), 0x00, 9,
            0xFF.toByte(), 0xD9.toByte(),
        )
    }
}
