package org.plentysoftware.files.open

import android.content.Context
import org.plentysoftware.files.R
import java.util.Locale

/**
 * Every kind of file Plenty Files knows: what to call it, and which of its own viewers opens it. One list, so the
 * opener, file info, search inside documents and the manifest's "open with" all agree.
 */
object Kinds {
    enum class Viewer { PDF, TEXT, MARKDOWN, OFFICE, EBOOK, WEB, IMAGE, AUDIO, VIDEO, ZIP, ARCHIVE, APK, NONE }

    data class Kind(val name: Int, val viewer: Viewer)

    private val K = HashMap<String, Kind>()

    private fun add(viewer: Viewer, name: Int, vararg ext: String) = ext.forEach { K[it] = Kind(name, viewer) }

    init {
        add(Viewer.PDF, R.string.k_pdf, "pdf")
        add(Viewer.MARKDOWN, R.string.k_markdown, "md", "markdown")
        add(Viewer.TEXT, R.string.k_text, "txt", "log", "ini", "conf", "cfg", "properties", "nfo")
        add(Viewer.TEXT, R.string.k_data, "json", "xml", "yaml", "yml", "toml")
        add(Viewer.TEXT, R.string.k_code, "sh", "py", "js", "kt", "java", "c", "cpp", "h", "css", "go", "rs", "rb", "php", "sql", "kts", "gradle")
        add(Viewer.TEXT, R.string.k_subtitles, "srt", "vtt")
        add(Viewer.OFFICE, R.string.k_table, "csv", "tsv")
        add(Viewer.WEB, R.string.k_web, "html", "htm", "xhtml")
        add(Viewer.OFFICE, R.string.k_word, "docx", "docm", "dotx")
        add(Viewer.OFFICE, R.string.k_excel, "xlsx", "xlsm", "xltx")
        add(Viewer.OFFICE, R.string.k_powerpoint, "pptx", "pptm", "ppsx")
        add(Viewer.OFFICE, R.string.k_odt, "odt", "ott")
        add(Viewer.OFFICE, R.string.k_ods, "ods", "ots")
        add(Viewer.OFFICE, R.string.k_odp, "odp", "otp")
        add(Viewer.OFFICE, R.string.k_rtf, "rtf")
        add(Viewer.EBOOK, R.string.k_epub, "epub")
        add(Viewer.IMAGE, R.string.k_image, "jpg", "jpeg", "png", "gif", "webp", "bmp", "heic", "heif", "avif", "ico")
        add(Viewer.WEB, R.string.k_drawing, "svg")
        add(Viewer.AUDIO, R.string.k_audio, "mp3", "m4a", "aac", "ogg", "oga", "opus", "flac", "wav", "wma", "amr", "mka", "mid", "midi")
        add(Viewer.VIDEO, R.string.k_video, "mp4", "m4v", "mkv", "webm", "mov", "3gp", "avi", "ts", "mpg", "mpeg", "wmv")
        add(Viewer.ZIP, R.string.k_zip, "zip")
        add(Viewer.ARCHIVE, R.string.k_archive, "7z", "rar", "tar", "gz", "tgz", "bz2", "tbz2", "xz", "txz", "zst", "lz4", "cab", "iso", "lzma", "cpio", "jar")
        add(Viewer.APK, R.string.k_apk, "apk")
        add(Viewer.NONE, R.string.k_calendar, "ics", "ical", "ifb")
        add(Viewer.NONE, R.string.k_contact, "vcf", "vcard")
        add(Viewer.NONE, R.string.k_pass, "pkpass", "pkpasses")
        add(Viewer.NONE, R.string.k_word_old, "doc")
        add(Viewer.NONE, R.string.k_excel_old, "xls")
        add(Viewer.NONE, R.string.k_powerpoint_old, "ppt")
    }

    /** Old Word/Excel/PowerPoint and anything else we have a name for but can't show. */
    fun of(ext: String): Kind? = K[ext.lowercase(Locale.ROOT)]

    /** "Word document (.docx)", or ".abc file" for things we don't know. */
    fun describe(c: Context, ext: String): String {
        if (ext.isEmpty()) return c.getString(R.string.k_unknown_plain)
        val k = of(ext) ?: return c.getString(R.string.k_unknown, ext.lowercase(Locale.ROOT))
        return c.getString(k.name) + " (." + ext.lowercase(Locale.ROOT) + ")"
    }

    /** Which viewer, going by the extension first and the type Android gave it second. */
    fun viewer(ext: String, mime: String?): Viewer {
        of(ext)?.let { return it.viewer }
        val m = mime ?: return Viewer.NONE
        return when {
            m == "application/pdf" -> Viewer.PDF
            m == "text/markdown" -> Viewer.MARKDOWN
            m == "text/html" -> Viewer.WEB
            m == "text/csv" -> Viewer.OFFICE
            m.startsWith("text/") -> Viewer.TEXT
            m.startsWith("image/") -> Viewer.IMAGE
            m.startsWith("audio/") -> Viewer.AUDIO
            m.startsWith("video/") -> Viewer.VIDEO
            m == "application/epub+zip" -> Viewer.EBOOK
            m == "application/zip" || m == "application/x-zip-compressed" -> Viewer.ZIP
            m in ARCHIVE_TYPES -> Viewer.ARCHIVE
            m in OFFICE_TYPES -> Viewer.OFFICE
            m == "application/vnd.android.package-archive" -> Viewer.APK
            else -> Viewer.NONE
        }
    }

    /** The extension that goes with an Android type, for files that came from another app with no name. */
    fun extFor(mime: String?): String? = when (mime) {
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document" -> "docx"
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" -> "xlsx"
        "application/vnd.openxmlformats-officedocument.presentationml.presentation" -> "pptx"
        "application/vnd.oasis.opendocument.text" -> "odt"
        "application/vnd.oasis.opendocument.spreadsheet" -> "ods"
        "application/vnd.oasis.opendocument.presentation" -> "odp"
        "application/rtf", "text/rtf" -> "rtf"
        "text/csv" -> "csv"
        "text/tab-separated-values" -> "tsv"
        "text/markdown" -> "md"
        "application/epub+zip" -> "epub"
        "application/x-7z-compressed" -> "7z"
        "application/x-rar-compressed", "application/vnd.rar" -> "rar"
        "application/x-tar" -> "tar"
        "application/gzip", "application/x-gzip" -> "gz"
        "application/x-bzip2" -> "bz2"
        "application/x-xz" -> "xz"
        "application/pdf" -> "pdf"
        else -> null
    }

    val OFFICE_TYPES = setOf(
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "application/vnd.oasis.opendocument.text",
        "application/vnd.oasis.opendocument.spreadsheet",
        "application/vnd.oasis.opendocument.presentation",
        "application/rtf", "text/rtf",
    )

    val ARCHIVE_TYPES = setOf(
        "application/x-7z-compressed", "application/x-rar-compressed", "application/vnd.rar", "application/x-tar",
        "application/gzip", "application/x-gzip", "application/x-bzip2", "application/x-xz", "application/zstd",
        "application/x-iso9660-image", "application/java-archive",
    )

    /** Kinds whose words go into search inside documents. */
    fun searchable(ext: String): Boolean = of(ext)?.viewer in setOf(Viewer.PDF, Viewer.TEXT, Viewer.MARKDOWN, Viewer.OFFICE, Viewer.EBOOK, Viewer.WEB)
}
