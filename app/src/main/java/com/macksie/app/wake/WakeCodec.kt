package com.macksie.app.wake

import java.security.MessageDigest

/**
 * The wake's small language, shared byte-for-byte with the Core
 * (core/src/wake.rs) — the same discipline as the beacon codec:
 * pure JDK, no Android types, so plain JVM tests can hold both
 * sides to the one derivation.
 *
 * A wake is a knock, never a letter. The Core publishes to the
 * member's ntfy topic a body that is only `talk:<newest id>` —
 * no words, no names — and this codec knows exactly two things:
 * how a member's secret names their topic, and how to hear a
 * knock in ntfy's stream.
 */
object WakeCodec {

    /** Every wake topic begins with this, on both sides. */
    const val TOPIC_PREFIX = "mk-talk-"

    /** How much of the secret's hash names the topic: 32 hex chars. */
    const val TOPIC_HEX_CHARS = 32

    /**
     * The one derivation (core/src/wake.rs `topic_for_secret`):
     * SHA-256 of the secret's UTF-8 bytes, hex, first
     * [TOPIC_HEX_CHARS] characters, under [TOPIC_PREFIX]. The
     * Core's tests and these tests carry the same vector, so a
     * drift on either side fails loudly, never silently.
     */
    fun topicForSecret(secret: String): String {
        val digest = MessageDigest.getInstance("SHA-256")
            .digest(secret.toByteArray(Charsets.UTF_8))
        val hex = digest.joinToString("") { "%02x".format(it) }
        return TOPIC_PREFIX + hex.substring(0, TOPIC_HEX_CHARS)
    }

    /** `talk:<id>` -> the id; anything else -> null. */
    fun parseWakePayload(body: String): Long? {
        val trimmed = body.trim()
        if (!trimmed.startsWith("talk:")) return null
        return trimmed.removePrefix("talk:").toLongOrNull()?.takeIf { it >= 0 }
    }

    /** The reminder knock's exact body (Core's reminder sweep). */
    const val REMINDER_PAYLOAD = "reminder:due"

    /**
     * A parsed knock, by KIND. Talk behaviour is unchanged: a
     * `talk:<id>` body is [Talk] with the same id
     * [parseWakePayload] has always returned. Run 7 adds the
     * second kind the Core knocks: `reminder:due` — the reminder
     * sweep's knock, which carries NO id and NO item words (a
     * knock is never a letter). Before this, reminder knocks fell
     * through [parseWakePayload] as null and were dropped
     * silently; now they stand as [ReminderDue] so the ear can
     * raise the Reminders channel and refresh the planner.
     */
    sealed interface WakePayload {
        data class Talk(val id: Long) : WakePayload
        data object ReminderDue : WakePayload
    }

    /** Any known knock body -> its kind; anything else -> null. */
    fun parseWakeKind(body: String): WakePayload? {
        val trimmed = body.trim()
        if (trimmed == REMINDER_PAYLOAD) return WakePayload.ReminderDue
        return parseWakePayload(trimmed)?.let { WakePayload.Talk(it) }
    }

    /**
     * One stream line -> the knock it carries, by kind, or null.
     * Same gates as [wakeIdFromStreamLine]: a `message` event on
     * the member's own topic only.
     */
    fun wakeFromStreamLine(line: String, topic: String): WakePayload? {
        if (stringField(line, "event") != "message") return null
        if (stringField(line, "topic") != topic) return null
        val message = stringField(line, "message") ?: return null
        return parseWakeKind(message)
    }

    /** The ntfy message id of a stream line, when it carries one
     *  (the reminder knock has no id of its own, so the service
     *  dedupes reminder knocks by this). */
    fun streamMessageId(line: String): String? = stringField(line, "id")

    /**
     * One line of ntfy's JSON event stream -> the wake id it
     * carries, or null. Only a `message` event on the member's
     * own topic whose body is a wake counts; `open` and
     * `keepalive` events, other topics, and ordinary words are
     * all silence here.
     *
     * ntfy's lines are flat JSON objects; the three fields that
     * matter are lifted out directly (see [stringField]) rather
     * than pulling a JSON library into the codec — the beacon
     * codec keeps the same rule for the same reason.
     */
    fun wakeIdFromStreamLine(line: String, topic: String): Long? {
        if (stringField(line, "event") != "message") return null
        if (stringField(line, "topic") != topic) return null
        val message = stringField(line, "message") ?: return null
        return parseWakePayload(message)
    }

    /**
     * Minimal flat-string-field extraction from one JSON object:
     * finds `"name"` where it stands as a KEY (followed by a
     * colon — a value spelling the same word is walked past),
     * then its quoted value, honouring the two
     * escapes that can appear in the fields read here (`\"`,
     * `\\`). Not a JSON parser and not pretending to be one —
     * the wake fields (event names, topic names, `talk:<id>`)
     * never carry escapes at all.
     */
    internal fun stringField(json: String, name: String): String? {
        val key = "\"" + name + "\""
        var searchFrom = 0
        while (true) {
            var at = json.indexOf(key, searchFrom)
            if (at < 0) return null
            // A key is followed by a colon; a VALUE that happens
            // to spell the field's name (ntfy's own `"event":
            // "message"` is the standing trap) is not a key, and
            // the search walks on past it.
            var colon = at + key.length
            while (colon < json.length && json[colon] == ' ') colon++
            if (colon >= json.length || json[colon] != ':') {
                searchFrom = at + key.length
                continue
            }
            var valueAt = colon + 1
            while (valueAt < json.length && json[valueAt] == ' ') valueAt++
            if (valueAt >= json.length || json[valueAt] != '"') return null
            valueAt++
            val out = StringBuilder()
            while (valueAt < json.length) {
                val ch = json[valueAt]
                when {
                    ch == '\\' && valueAt + 1 < json.length -> {
                        out.append(json[valueAt + 1])
                        valueAt += 2
                    }
                    ch == '"' -> return out.toString()
                    else -> {
                        out.append(ch)
                        valueAt++
                    }
                }
            }
            return null
        }
    }
}
