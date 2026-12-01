package com.macksie.app.beacon

/**
 * The smallest honest JSON reader/writer, written for the beacon codec.
 *
 * Why not a library: the announcement's Ed25519 proof is the exact
 * serde_json serialization of a fixed field list, so the writer must
 * reproduce serde_json's string escaping byte for byte (see
 * [escapeJsonString]); and the reader must run in plain JVM unit tests,
 * where org.json (an Android stub) cannot. The wire format is a flat
 * object of strings, numbers, and one nullable string — this file
 * reads general JSON values anyway, so nothing about the packet shape
 * is assumed beyond what the codec asks for.
 */
sealed interface JsonValue {
    data class Obj(val fields: Map<String, JsonValue>) : JsonValue
    data class Arr(val items: List<JsonValue>) : JsonValue
    data class Str(val value: String) : JsonValue

    /** A number kept as its raw token; range checks belong to the reader. */
    data class Num(val raw: String) : JsonValue
    data class Bool(val value: Boolean) : JsonValue
    data object Null : JsonValue
}

fun JsonValue?.asObject(): Map<String, JsonValue>? = (this as? JsonValue.Obj)?.fields

fun JsonValue?.asString(): String? = (this as? JsonValue.Str)?.value

/** An unsigned integer field within [range], or null when absent/mistyped/out of range. */
fun JsonValue?.asUnsigned(range: LongRange): Long? {
    val raw = (this as? JsonValue.Num)?.raw ?: return null
    if (raw.any { it !in '0'..'9' }) return null
    val value = raw.toLongOrNull() ?: return null
    return if (value in range) value else null
}

/**
 * Escapes a string exactly as serde_json does: `"` and `\` are
 * backslash-escaped, the usual control characters use their short
 * forms (\n \r \t \b \f), every other character below U+0020 becomes
 * \u00xx, and everything else — including non-ASCII — is emitted raw.
 */
fun escapeJsonString(value: String): String {
    val out = StringBuilder(value.length + 2)
    for (ch in value) {
        when (ch) {
            '"' -> out.append("\\\"")
            '\\' -> out.append("\\\\")
            '\n' -> out.append("\\n")
            '\r' -> out.append("\\r")
            '\t' -> out.append("\\t")
            '\b' -> out.append("\\b")
            '\u000C' -> out.append("\\f")
            else -> if (ch < ' ') {
                out.append("\\u")
                out.append(ch.code.toString(16).padStart(4, '0'))
            } else {
                out.append(ch)
            }
        }
    }
    return out.toString()
}

/** Parses one complete JSON document; null on any malformation. */
fun parseJson(text: String): JsonValue? {
    val parser = JsonParser(text)
    val value = parser.parseValue() ?: return null
    parser.skipWhitespace()
    return if (parser.atEnd()) value else null
}

private class JsonParser(private val text: String) {
    private var pos = 0

    fun atEnd(): Boolean = pos >= text.length

    fun skipWhitespace() {
        while (pos < text.length && (text[pos] == ' ' || text[pos] == '\t' ||
                text[pos] == '\n' || text[pos] == '\r')
        ) pos++
    }

    fun parseValue(): JsonValue? {
        skipWhitespace()
        if (pos >= text.length) return null
        return when (text[pos]) {
            '{' -> parseObject()
            '[' -> parseArray()
            '"' -> parseString()?.let { JsonValue.Str(it) }
            't' -> parseLiteral("true")?.let { JsonValue.Bool(true) }
            'f' -> parseLiteral("false")?.let { JsonValue.Bool(false) }
            'n' -> parseLiteral("null")?.let { JsonValue.Null }
            else -> parseNumber()
        }
    }

    private fun parseLiteral(word: String): Unit? {
        if (!text.startsWith(word, pos)) return null
        pos += word.length
        return Unit
    }

    private fun parseNumber(): JsonValue? {
        val start = pos
        if (pos < text.length && text[pos] == '-') pos++
        var sawDigit = false
        while (pos < text.length && text[pos].isDigit()) {
            pos++
            sawDigit = true
        }
        if (pos < text.length && text[pos] == '.') {
            pos++
            while (pos < text.length && text[pos].isDigit()) pos++
        }
        if (pos < text.length && (text[pos] == 'e' || text[pos] == 'E')) {
            pos++
            if (pos < text.length && (text[pos] == '+' || text[pos] == '-')) pos++
            var expDigit = false
            while (pos < text.length && text[pos].isDigit()) {
                pos++
                expDigit = true
            }
            if (!expDigit) return null
        }
        if (!sawDigit) return null
        return JsonValue.Num(text.substring(start, pos))
    }

    private fun parseString(): String? {
        if (pos >= text.length || text[pos] != '"') return null
        pos++
        val out = StringBuilder()
        while (pos < text.length) {
            val ch = text[pos]
            when {
                ch == '"' -> {
                    pos++
                    return out.toString()
                }
                ch == '\\' -> {
                    pos++
                    if (pos >= text.length) return null
                    when (text[pos]) {
                        '"' -> out.append('"')
                        '\\' -> out.append('\\')
                        '/' -> out.append('/')
                        'b' -> out.append('\b')
                        'f' -> out.append('\u000C')
                        'n' -> out.append('\n')
                        'r' -> out.append('\r')
                        't' -> out.append('\t')
                        'u' -> {
                            if (pos + 4 >= text.length) return null
                            val hex = text.substring(pos + 1, pos + 5)
                            val code = hex.toIntOrNull(16) ?: return null
                            out.append(code.toChar())
                            pos += 4
                        }
                        else -> return null
                    }
                    pos++
                }
                ch < ' ' -> return null // unescaped control characters are not JSON
                else -> {
                    out.append(ch)
                    pos++
                }
            }
        }
        return null
    }

    private fun parseObject(): JsonValue? {
        pos++ // consume '{'
        val fields = LinkedHashMap<String, JsonValue>()
        skipWhitespace()
        if (pos < text.length && text[pos] == '}') {
            pos++
            return JsonValue.Obj(fields)
        }
        while (true) {
            skipWhitespace()
            val key = parseString() ?: return null
            skipWhitespace()
            if (pos >= text.length || text[pos] != ':') return null
            pos++
            val value = parseValue() ?: return null
            fields[key] = value
            skipWhitespace()
            if (pos >= text.length) return null
            when (text[pos]) {
                ',' -> pos++
                '}' -> {
                    pos++
                    return JsonValue.Obj(fields)
                }
                else -> return null
            }
        }
    }

    private fun parseArray(): JsonValue? {
        pos++ // consume '['
        val items = ArrayList<JsonValue>()
        skipWhitespace()
        if (pos < text.length && text[pos] == ']') {
            pos++
            return JsonValue.Arr(items)
        }
        while (true) {
            val value = parseValue() ?: return null
            items.add(value)
            skipWhitespace()
            if (pos >= text.length) return null
            when (text[pos]) {
                ',' -> pos++
                ']' -> {
                    pos++
                    return JsonValue.Arr(items)
                }
                else -> return null
            }
        }
    }
}
