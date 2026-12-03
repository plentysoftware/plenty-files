package org.plentysoftware.files.storage

import android.annotation.SuppressLint
import android.app.usage.StorageStatsManager
import android.content.Context
import android.os.Build
import android.os.Environment
import android.os.StatFs
import android.os.storage.StorageManager
import android.os.storage.StorageVolume
import android.provider.MediaStore
import org.plentysoftware.files.helpers.APK_MIME
import org.plentysoftware.files.helpers.archiveMimeTypes
import org.plentysoftware.files.helpers.extraAudioMimeTypes
import org.plentysoftware.files.helpers.extraDocumentMimeTypes
import org.fossify.commons.extensions.getLongValue
import org.fossify.commons.extensions.getStringValue
import org.fossify.commons.extensions.internalStoragePath
import org.fossify.commons.extensions.queryCursor
import java.io.File
import java.util.Locale

/**
 * The places files live on this phone: its own storage, SD cards and USB drives (each with its size and free
 * space), and how much each kind of file takes up. Everything is read on the phone; nothing leaves it.
 */
object Places {
    enum class Kind { PHONE, SD_CARD, USB }

    class Place(
        val kind: Kind,
        val name: String,
        val path: String,
        /** MediaStore's name for the volume ("external_primary", or the card's id), for the by-type screens. */
        val volume: String,
        val total: Long,
        val free: Long,
        val removable: Boolean,
    ) {
        val used get() = (total - free).coerceAtLeast(0)
        val usedFraction get() = if (total <= 0) 0f else used.toFloat() / total
    }

    /** Every storage place mounted right now: this phone first, then SD cards, then USB drives. */
    @SuppressLint("NewApi")
    fun all(context: Context): List<Place> {
        val out = ArrayList<Place>()
        val sm = context.getSystemService(Context.STORAGE_SERVICE) as StorageManager
        val volumes: List<StorageVolume> = try {
            sm.storageVolumes
        } catch (_: Exception) {
            emptyList()
        }
        for (v in volumes) {
            if (v.state != Environment.MEDIA_MOUNTED && v.state != Environment.MEDIA_MOUNTED_READ_ONLY) continue
            val dir = directory(context, v) ?: continue
            if (v.isPrimary) {
                val (total, free) = primarySpace(context, dir)
                out.add(Place(Kind.PHONE, context.getString(org.plentysoftware.files.R.string.f_this_phone), dir.absolutePath, MediaStore.VOLUME_EXTERNAL_PRIMARY, total, free, false))
            } else {
                val desc = try {
                    v.getDescription(context)
                } catch (_: Exception) {
                    null
                }
                val usb = isUsb(v, desc)
                val stat = space(dir)
                val volumeName = v.uuid?.lowercase(Locale.US) ?: continue
                out.add(
                    Place(
                        if (usb) Kind.USB else Kind.SD_CARD,
                        desc?.takeIf { it.isNotBlank() } ?: context.getString(if (usb) org.plentysoftware.files.R.string.f_usb_drive else org.plentysoftware.files.R.string.f_sd_card),
                        dir.absolutePath, volumeName, stat.first, stat.second, true,
                    )
                )
            }
        }
        if (out.none { it.kind == Kind.PHONE }) {
            val dir = File(context.internalStoragePath)
            val (total, free) = primarySpace(context, dir)
            out.add(0, Place(Kind.PHONE, context.getString(org.plentysoftware.files.R.string.f_this_phone), dir.absolutePath, MediaStore.VOLUME_EXTERNAL_PRIMARY, total, free, false))
        }
        return out.sortedBy { it.kind.ordinal }
    }

    /**
     * USB drives and SD cards look the same to apps; the phone's own description usually says which
     * ("SanDisk USB drive", "SD card"). Anything not obviously an SD card that isn't the phone is counted as USB.
     */
    private fun isUsb(v: StorageVolume, desc: String?): Boolean {
        val d = desc?.lowercase(Locale.ROOT) ?: return false
        if ("usb" in d || "otg" in d || "drive" in d && "sd" !in d) return true
        val path = try {
            v.toString().lowercase(Locale.ROOT)
        } catch (_: Exception) {
            ""
        }
        return "usb" in path
    }

    @SuppressLint("NewApi")
    private fun directory(context: Context, v: StorageVolume): File? {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) return v.directory
        if (v.isPrimary) return File(context.internalStoragePath)
        val uuid = v.uuid ?: return null
        return File("/storage/$uuid").takeIf { it.exists() }
    }

    private fun space(dir: File): Pair<Long, Long> = try {
        val s = StatFs(dir.absolutePath)
        s.totalBytes to s.availableBytes
    } catch (_: Exception) {
        dir.totalSpace to dir.freeSpace
    }

    private fun primarySpace(context: Context, dir: File): Pair<Long, Long> = try {
        val ssm = context.getSystemService(Context.STORAGE_STATS_SERVICE) as StorageStatsManager
        ssm.getTotalBytes(StorageManager.UUID_DEFAULT) to ssm.getFreeBytes(StorageManager.UUID_DEFAULT)
    } catch (_: Exception) {
        space(dir)
    }

    // ------------------------------------------------------------------ what's taking up the space

    enum class Category { IMAGES, VIDEOS, AUDIO, DOCUMENTS, APKS, ARCHIVES, OTHER }

    class Breakdown(val sizes: Map<Category, Long>, val downloads: Long, val counts: Map<Category, Int>) {
        val files get() = sizes.values.sum()
    }

    fun category(mime: String?, name: String): Category {
        val m = mime?.lowercase(Locale.ROOT)
        if (m == null) {
            return if (name.endsWith(".apk", true)) Category.APKS else Category.OTHER
        }
        return when {
            m == APK_MIME || name.endsWith(".apk", true) -> Category.APKS
            m.startsWith("image/") -> Category.IMAGES
            m.startsWith("video/") -> Category.VIDEOS
            m.startsWith("audio/") || m in extraAudioMimeTypes -> Category.AUDIO
            m.startsWith("text/") || m in extraDocumentMimeTypes -> Category.DOCUMENTS
            m in archiveMimeTypes && m != "application/json" && m != "application/octet-stream" -> Category.ARCHIVES
            else -> Category.OTHER
        }
    }

    /** How much each kind of file takes up on one place ([volume] as in [Place.volume]). Call off the main thread. */
    fun breakdown(context: Context, volume: String): Breakdown {
        val sizes = Category.entries.associateWith { 0L }.toMutableMap()
        val counts = Category.entries.associateWith { 0 }.toMutableMap()
        var downloads = 0L
        val downloadDir = (Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS).absolutePath + "/").lowercase(Locale.ROOT)
        val projection = arrayOf(
            MediaStore.Files.FileColumns.SIZE,
            MediaStore.Files.FileColumns.MIME_TYPE,
            MediaStore.Files.FileColumns.DATA,
            MediaStore.Files.FileColumns.DISPLAY_NAME,
        )
        try {
            context.queryCursor(MediaStore.Files.getContentUri(volume), projection) { cursor ->
                try {
                    val size = cursor.getLongValue(MediaStore.Files.FileColumns.SIZE)
                    if (size <= 0) return@queryCursor
                    val path = cursor.getStringValue(MediaStore.Files.FileColumns.DATA) ?: return@queryCursor
                    val name = cursor.getStringValue(MediaStore.Files.FileColumns.DISPLAY_NAME) ?: path.substringAfterLast('/')
                    val mime = cursor.getStringValue(MediaStore.Files.FileColumns.MIME_TYPE)
                    if (mime == null && File(path).isDirectory) return@queryCursor
                    val c = category(mime, name)
                    sizes[c] = sizes.getValue(c) + size
                    counts[c] = counts.getValue(c) + 1
                    if (path.lowercase(Locale.ROOT).startsWith(downloadDir)) downloads += size
                } catch (_: Exception) {
                }
            }
        } catch (_: Exception) {
        }
        return Breakdown(sizes, downloads, counts)
    }

    fun downloadsPath(): String = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS).absolutePath
}
