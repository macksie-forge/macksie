package com.macksie.app.launcher

/**
 * The pin law, in one place (Launcher Slice C): which butterfly
 * spaces may carry a member's pinned phone app, and what may be
 * named as one. This mirrors the Core's `set_pins` validation
 * exactly, so the app never asks the Core to write a map the Core
 * must refuse — and the Core remains the law if the two ever
 * drift. Pure, so the suites can pin it.
 */
object PinSpaces {

    /** The wings carry pins: spaces 1..32 — never 22 (Dù's post),
     *  never 33 (the centre). */
    val OFFERED: List<Int> = (1..32).filter { it != 22 }

    fun canPin(space: Int): Boolean = space in 1..32 && space != 22

    /** An app's package name, as the Core reads one: non-empty,
     *  at most 256 characters, letters/digits/dot/underscore/
     *  hyphen (ASCII), never opening or closing with a dot. */
    fun isPackageNameLike(value: String): Boolean =
        value.isNotEmpty() &&
            value.length <= 256 &&
            !value.startsWith('.') &&
            !value.endsWith('.') &&
            value.all {
                it in 'a'..'z' || it in 'A'..'Z' || it in '0'..'9' ||
                    it == '.' || it == '_' || it == '-'
            }
}
