package com.macksie.app.auth

/**
 * The seven tongues (PLAN.md §5). The entry ritual's first question —
 * "How do you speak?" — is answered with one of these, before the
 * three gifts are asked. [code] is the wire shape the Core stores on
 * the account; [ownName] is the tongue's own name for itself, which
 * is how the antechamber presents it: a member should recognize
 * their language the way it names itself, not by an English label.
 * Selwa, the invented tongue, stands last, as it does everywhere.
 */
enum class Tongue(
    val code: String,
    val ownName: String,
    val invented: Boolean = false,
) {
    ENGLISH("en", "English"),
    SPANISH("es", "Español"),
    FRENCH("fr", "Français"),
    GERMAN("de", "Deutsch"),
    PORTUGUESE("pt", "Português"),
    JAPANESE("ja", "日本語"),
    SELWA("selwa", "Selwa", invented = true);

    companion object {
        fun fromCode(raw: String?): Tongue? =
            entries.firstOrNull { it.code.equals(raw?.trim(), ignoreCase = true) }
    }
}
