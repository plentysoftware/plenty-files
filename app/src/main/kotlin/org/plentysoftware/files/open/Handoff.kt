package org.plentysoftware.files.open

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import org.fossify.commons.extensions.toast
import org.plentysoftware.files.R

/**
 * Handing files to the rest of the Plenty Apps family when they're on the phone: calendar invites to Plenty
 * Calendar, contact cards to Plenty Contacts (or Talk), passes and tickets to Plenty Wallet, photos to Plenty
 * Gallery for editing and songs to Plenty Music. If the Plenty app isn't installed, Android's own "open with"
 * shows instead, as before.
 */
object Handoff {
    /** extension → the Plenty apps that take it, best first (by app name, without the org.plentysoftware. part). */
    private val BY_EXT = mapOf(
        "ics" to listOf("calendar"), "ical" to listOf("calendar"), "ifb" to listOf("calendar"),
        "vcf" to listOf("contacts", "talk", "phone"), "vcard" to listOf("contacts", "talk", "phone"),
        "pkpass" to listOf("wallet"), "pkpasses" to listOf("wallet"),
    )

    private val NAMES = mapOf(
        "calendar" to R.string.ho_calendar, "contacts" to R.string.ho_contacts, "talk" to R.string.ho_talk, "phone" to R.string.ho_phone,
        "wallet" to R.string.ho_wallet, "gallery" to R.string.ho_gallery, "music" to R.string.ho_music,
    )

    private fun installed(c: Context, app: String): String? {
        for (pkg in listOf("org.plentysoftware.$app", "org.plentysoftware.$app.debug")) {
            try {
                c.packageManager.getPackageInfo(pkg, 0)
                return pkg
            } catch (_: PackageManager.NameNotFoundException) {
            }
        }
        return null
    }

    /** The Plenty app (its label and package) that should open a file with extension [ext], if one is installed. */
    fun forExt(c: Context, ext: String): Pair<String, String>? {
        for (app in BY_EXT[ext.lowercase()] ?: return null) {
            val pkg = installed(c, app) ?: continue
            return c.getString(NAMES.getValue(app)) to pkg
        }
        return null
    }

    /** "Edit in Gallery" for pictures, "Play in Music" for songs, when those apps are installed. */
    fun plentyFor(c: Context, viewer: Kinds.Viewer): Pair<String, String>? = when (viewer) {
        Kinds.Viewer.IMAGE, Kinds.Viewer.VIDEO -> installed(c, "gallery")?.let { c.getString(if (viewer == Kinds.Viewer.IMAGE) R.string.ho_edit_gallery else R.string.ho_gallery) to it }
        Kinds.Viewer.AUDIO -> installed(c, "music")?.let { c.getString(R.string.ho_music) to it }
        else -> null
    }

    /** Opens [uri] in [pkg]; if that app can't take it after all, Android's "open with" shows instead. */
    fun openIn(a: Activity, pkg: String, uri: Uri, mime: String?) {
        val i = Intent(Intent.ACTION_VIEW).setDataAndType(uri, mime ?: "*/*").setPackage(pkg).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        try {
            a.startActivity(i)
        } catch (_: Exception) {
            try {
                a.startActivity(Intent.createChooser(i.setPackage(null), null))
            } catch (_: Exception) {
                a.toast(R.string.dv_no_app)
            }
        }
    }
}
