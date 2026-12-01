package com.macksie.app.nav

import android.content.Context
import java.io.BufferedReader
import java.io.InputStreamReader
import java.net.InetAddress
import java.net.ServerSocket
import java.net.URLDecoder
import java.util.concurrent.Executors
import kotlin.concurrent.thread

/**
 * THE ROAD — the map's letters, served from the app itself.
 *
 * MapLibre draws street and place names from glyph tiles
 * (signed-distance-field protobufs) fetched over HTTP from a
 * `glyphs` URL in the style. The road works with no network
 * at all, so the letters must live in the app: the Noto Sans
 * Regular ranges the road's names are written in ride inside
 * the APK as assets, and this tiny loopback server hands them
 * to the map. Loopback only, read-only, no state — it serves
 * exactly the bundled ranges of exactly the bundled stack and
 * nothing else; the manifest's network rules already permit
 * cleartext to 127.0.0.1 and nowhere else.
 *
 * If the server cannot start, the map simply loads without
 * labels — the road degrades to the shapes it always had,
 * never to a dead screen.
 */
object GlyphPaths {
    /** The one bundled stack; the style asks for it by name. */
    const val STACK = "Noto Sans Regular"

    /** The bundled Unicode ranges: Latin through Latin
     *  Extended-B, plus the punctuation block (apostrophes,
     *  dashes, the road's whole vocabulary). Ranges outside
     *  this set answer 404 and those letters simply do not
     *  draw — an honest limit, named in the build record. */
    val RANGES: Set<String> = setOf(
        "0-255", "256-511", "512-767", "768-1023",
        "8192-8447", "8448-8703",
    )

    private val RANGE_FILE = Regex("""^(\d+)-(\d+)\.pbf$""")

    /**
     * Parse a glyph request path — `/glyphs/<stack>/<range>.pbf`
     * — into (stack, range) when it names something bundled,
     * null otherwise. The stack arrives URL-encoded
     * ("Noto%20Sans%20Regular"); a range must parse, start
     * below its end, and be one of the bundled set. Anything
     * else — climbs, strangers, other stacks — is refused here,
     * before any asset is touched.
     */
    fun parse(path: String): Pair<String, String>? {
        val clean = path.substringBefore('?').substringBefore('#')
        val parts = clean.split('/').filter { it.isNotEmpty() }
        if (parts.size != 3 || parts[0] != "glyphs") return null
        val stack = runCatching { URLDecoder.decode(parts[1], "UTF-8") }.getOrNull() ?: return null
        if (stack != STACK) return null
        val match = RANGE_FILE.matchEntire(parts[2]) ?: return null
        val (start, end) = match.destructured
        if (start.toInt() >= end.toInt()) return null
        val range = "$start-$end"
        if (range !in RANGES) return null
        return stack to range
    }

    /** The asset path a parsed request is served from. */
    fun assetPath(stack: String, range: String): String = "glyphs/$stack/$range.pbf"
}

class GlyphServer(private val context: Context) {
    private var socket: ServerSocket? = null
    private var acceptThread: Thread? = null
    private val pool = Executors.newFixedThreadPool(4) { runnable ->
        Thread(runnable, "glyph-server").apply { isDaemon = true }
    }

    @Volatile
    private var running = false

    /**
     * Start serving on an ephemeral loopback port and return
     * the style's glyphs URL template, or null when the port
     * could not be had — the caller then builds a label-less
     * style, exactly as the road was before letters.
     */
    fun start(): String? {
        if (running) return url()
        return runCatching {
            val bound = ServerSocket(0, 16, InetAddress.getByName("127.0.0.1"))
            socket = bound
            running = true
            acceptThread = thread(name = "glyph-accept", isDaemon = true) { acceptLoop(bound) }
            url()
        }.getOrNull()
    }

    private fun url(): String? =
        socket?.let { "http://127.0.0.1:${it.localPort}/glyphs/{fontstack}/{range}.pbf" }

    fun stop() {
        running = false
        runCatching { socket?.close() }
        socket = null
        acceptThread = null
    }

    private fun acceptLoop(bound: ServerSocket) {
        while (running) {
            val client = runCatching { bound.accept() }.getOrNull() ?: break
            pool.execute { runCatching { serve(client) } }
        }
    }

    private fun serve(client: java.net.Socket) {
        client.use { socket ->
            socket.soTimeout = 5_000
            val reader = BufferedReader(InputStreamReader(socket.getInputStream(), Charsets.UTF_8))
            val requestLine = reader.readLine() ?: return
            // Drain the headers; the server reads nothing else.
            while (true) {
                val line = reader.readLine() ?: break
                if (line.isEmpty()) break
            }
            val path = requestLine.split(' ').getOrNull(1).orEmpty()
            val parsed = GlyphPaths.parse(path)
            val out = socket.getOutputStream()
            if (parsed == null) {
                writeResponse(out, 404, "text/plain", ByteArray(0))
                return
            }
            val bytes = runCatching {
                context.assets.open(GlyphPaths.assetPath(parsed.first, parsed.second)).use { it.readBytes() }
            }.getOrNull()
            if (bytes == null) {
                writeResponse(out, 404, "text/plain", ByteArray(0))
            } else {
                writeResponse(out, 200, "application/x-protobuf", bytes)
            }
        }
    }

    private fun writeResponse(out: java.io.OutputStream, status: Int, type: String, body: ByteArray) {
        val reason = if (status == 200) "OK" else "Not Found"
        val head = "HTTP/1.1 $status $reason\r\n" +
            "Content-Type: $type\r\n" +
            "Content-Length: ${body.size}\r\n" +
            "Cache-Control: public, max-age=31536000, immutable\r\n" +
            "Connection: close\r\n\r\n"
        out.write(head.toByteArray(Charsets.UTF_8))
        out.write(body)
        out.flush()
    }
}
