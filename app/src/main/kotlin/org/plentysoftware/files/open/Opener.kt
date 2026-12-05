package org.plentysoftware.files.open

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.core.content.FileProvider
import org.plentysoftware.files.activities.DecompressActivity
import org.plentysoftware.files.activities.ReadTextActivity
import org.plentysoftware.files.office.DocViewerActivity
import java.io.File
import java.util.Locale

/**
 * Which files open in Plenty Files itself (see [Kinds]): PDFs in the PDF viewer and editor; text in the editor;
 * Word, Excel, PowerPoint, OpenDocument, RTF, CSV, Markdown, EPUB and saved web pages in the reading view;
 * pictures, songs and videos in the quick viewer; zips and other archives to look inside; apps (APKs) show their
 * details first. Calendar invites, contact cards and passes go to the Plenty app for them when it's installed.
 * Everything else goes to the app Android picks. Settings › Browsing can turn this off.
 */
object Opener {
    private const val PREF = "plenty_files_open_own"

    fun enabled(c: Context) = c.getSharedPreferences("Prefs", Context.MODE_PRIVATE).getBoolean(PREF, true)
    fun setEnabled(c: Context, on: Boolean) = c.getSharedPreferences("Prefs", Context.MODE_PRIVATE).edit().putBoolean(PREF, on).apply()

    fun kind(file: File, mime: String?): Kinds.Viewer = Kinds.viewer(file.extension.lowercase(Locale.ROOT), mime)

    /** Opens [file] in Plenty Files (or the Plenty app for it); null if it's for another app. */
    fun open(activity: Activity, file: File, mime: String?): Unit? {
        if (!enabled(activity)) return null
        val uri = Uri.fromFile(file)
        val ext = file.extension.lowercase(Locale.ROOT)
        Handoff.forExt(activity, ext)?.let { (_, pkg) ->
            val shared = try {
                FileProvider.getUriForFile(activity, "${activity.packageName}.provider", file)
            } catch (_: Exception) {
                return null
            }
            Handoff.openIn(activity, pkg, shared, mime ?: android.webkit.MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext))
            return Unit
        }
        val intent = when (kind(file, mime)) {
            Kinds.Viewer.PDF -> Intent(activity, org.plentysoftware.files.pdf.PdfActivity::class.java).setData(uri)
            Kinds.Viewer.TEXT -> Intent(activity, ReadTextActivity::class.java).setAction(Intent.ACTION_VIEW).setData(uri)
            Kinds.Viewer.OFFICE, Kinds.Viewer.MARKDOWN, Kinds.Viewer.EBOOK, Kinds.Viewer.WEB ->
                Intent(activity, DocViewerActivity::class.java).putExtra(DocViewerActivity.EXTRA_PATH, file.absolutePath)
            Kinds.Viewer.IMAGE, Kinds.Viewer.AUDIO, Kinds.Viewer.VIDEO ->
                Intent(activity, MediaActivity::class.java).putExtra(MediaActivity.EXTRA_PATH, file.absolutePath).setType(mime)
            Kinds.Viewer.ZIP -> Intent(activity, DecompressActivity::class.java).setAction(Intent.ACTION_VIEW).setData(uri)
            Kinds.Viewer.ARCHIVE -> Intent(activity, ArchiveActivity::class.java).putExtra(ArchiveActivity.EXTRA_PATH, file.absolutePath)
            Kinds.Viewer.APK -> {
                // an app: show what it is and what it asks for, with Install, before anything else
                ApkSheet.show(activity, file)
                return Unit
            }
            Kinds.Viewer.NONE -> return null
        }
        return try {
            activity.startActivity(org.plentysoftware.files.security.Inbound.mark(activity, intent))
        } catch (_: Exception) {
            null
        }
    }
}
