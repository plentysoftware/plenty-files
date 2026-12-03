package org.plentysoftware.files.safe

import android.content.Context
import android.os.Build
import androidx.biometric.BiometricManager
import androidx.biometric.BiometricPrompt
import androidx.core.content.ContextCompat
import androidx.fragment.app.FragmentActivity
import org.plentysoftware.files.R
import org.plentysoftware.files.activities.MainActivity
import org.plentysoftware.ui.PlentyDialogs
import org.fossify.commons.extensions.toast
import java.io.File

/**
 * The safe folder: a folder inside Plenty Files' own private storage, which no other app (and no other file
 * manager) can see, opened only after your fingerprint, face or the phone's screen lock. Files moved in leave
 * where they were; they're kept on this phone only (never synced or backed up anywhere).
 */
object SafeFolder {
    fun dir(c: Context) = File(c.filesDir, "Safe folder").apply { mkdirs() }

    /** Is [path] in the safe folder (after following ../ and links, so a way round it isn't one)? */
    fun isInside(c: Context, path: String): Boolean {
        val root = dir(c)
        return listOf(root.absolutePath, try { root.canonicalPath } catch (_: Exception) { root.absolutePath }).any { r ->
            val p = try { File(path).canonicalPath } catch (_: Exception) { path }
            p == r || p.startsWith("$r/") || path == r || path.startsWith("$r/")
        }
    }

    /** Asks for the fingerprint or screen lock, then opens the safe folder in Browse. */
    fun open(activity: MainActivity) {
        activity.openPath(dir(activity).absolutePath) // asks for the fingerprint or screen lock first
    }

    fun unlock(activity: FragmentActivity, then: () -> Unit) {
        val authenticators = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            BiometricManager.Authenticators.BIOMETRIC_STRONG or BiometricManager.Authenticators.DEVICE_CREDENTIAL
        } else {
            BiometricManager.Authenticators.BIOMETRIC_WEAK or BiometricManager.Authenticators.DEVICE_CREDENTIAL
        }
        if (BiometricManager.from(activity).canAuthenticate(authenticators) != BiometricManager.BIOMETRIC_SUCCESS) {
            PlentyDialogs.show(activity, activity.getString(R.string.f_safe_folder), activity.getString(R.string.f_safe_needs_lock), activity.getString(R.string.ok), {})
            return
        }
        val prompt = BiometricPrompt(activity, ContextCompat.getMainExecutor(activity), object : BiometricPrompt.AuthenticationCallback() {
            override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) = then()
        })
        prompt.authenticate(
            BiometricPrompt.PromptInfo.Builder()
                .setTitle(activity.getString(R.string.f_safe_folder))
                .setSubtitle(activity.getString(R.string.f_safe_unlock))
                .setAllowedAuthenticators(authenticators)
                .build()
        )
    }

    /** Moves files into the safe folder (asks to unlock first). Returns how many moved. */
    fun moveIn(activity: FragmentActivity, files: List<File>, done: (Int) -> Unit) {
        unlock(activity) {
            org.fossify.commons.helpers.ensureBackgroundThread {
                val to = dir(activity)
                var n = 0
                for (f in files) {
                    var target = File(to, f.name)
                    var i = 1
                    while (target.exists()) target = File(to, "${f.nameWithoutExtension} ($i)" + f.extension.let { if (it.isEmpty()) "" else ".$it" }).also { i++ }
                    val ok = f.renameTo(target) || try {
                        // a different drive: copy, check, then remove the original (it mustn't linger anywhere readable)
                        if (f.isDirectory) f.copyRecursively(target) else f.copyTo(target)
                        target.exists() && f.deleteRecursively()
                    } catch (_: Exception) {
                        false
                    }
                    if (ok) n++
                }
                try {
                    android.media.MediaScannerConnection.scanFile(activity, files.map { it.absolutePath }.toTypedArray(), null, null)
                } catch (_: Exception) {
                }
                activity.runOnUiThread {
                    activity.toast(activity.getString(R.string.f_safe_moved, n))
                    done(n)
                }
            }
        }
    }
}
