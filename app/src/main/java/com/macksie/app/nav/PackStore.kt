package com.macksie.app.nav

import org.json.JSONObject
import java.io.File
import java.io.FileInputStream
import java.util.zip.ZipInputStream

/**
 * The packs this phone holds, in its own files: one directory
 * per pack under `files/nav-packs/<id>/`, unpacked as the node
 * folded them — tiles.mbtiles, graph/, places.tsv, pack.json.
 * Everything the road does after the download is read from
 * here, offline.
 */
class PackStore(private val root: File) {

    fun packDir(id: String): File = File(root, id)

    /** A pack stands when its whole body is present: tiles,
     *  the routing graph, the search index, and its manifest. */
    fun isInstalled(id: String): Boolean {
        val dir = packDir(id)
        return File(dir, "pack.json").isFile &&
            File(dir, "tiles.mbtiles").isFile &&
            File(dir, "graph").isDirectory &&
            File(dir, "places.tsv").isFile
    }

    fun installedIds(): List<String> =
        root.listFiles()?.filter { it.isDirectory && isInstalled(it.name) }
            ?.map { it.name }?.sorted() ?: emptyList()

    fun manifest(id: String): JSONObject? =
        runCatching { JSONObject(File(packDir(id), "pack.json").readText()) }.getOrNull()

    fun tilesFile(id: String): File = File(packDir(id), "tiles.mbtiles")

    fun graphDir(id: String): File = File(packDir(id), "graph")

    fun placesFile(id: String): File = File(packDir(id), "places.tsv")

    /**
     * Unpack a downloaded pack zip into its directory. The old
     * body is replaced whole — a pack is one build, never a
     * patchwork. Entries are confined to the pack directory
     * (a path that climbs out is refused).
     */
    fun install(id: String, zipFile: File) {
        val dir = packDir(id)
        dir.deleteRecursively()
        dir.mkdirs()
        val canonicalRoot = dir.canonicalPath
        ZipInputStream(FileInputStream(zipFile)).use { zip ->
            var entry = zip.nextEntry
            while (entry != null) {
                val out = File(dir, entry.name)
                require(out.canonicalPath.startsWith(canonicalRoot)) {
                    "The pack carried a path that climbs out of its folder."
                }
                if (entry.isDirectory) {
                    out.mkdirs()
                } else {
                    out.parentFile?.mkdirs()
                    out.outputStream().use { zip.copyTo(it) }
                }
                zip.closeEntry()
                entry = zip.nextEntry
            }
        }
        check(isInstalled(id)) { "The pack unpacked without its whole body." }
    }

    fun remove(id: String) {
        packDir(id).deleteRecursively()
    }
}
