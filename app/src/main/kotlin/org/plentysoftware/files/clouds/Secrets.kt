package org.plentysoftware.files.clouds

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Passwords, app passwords and access keys for your clouds, sealed with AES-256-GCM using a key made in the
 * phone's Android Keystore. That key never leaves the phone's secure hardware and can't be read even by Plenty
 * Files, so a copy of the app's files (a backup, a rooted phone's file browser) doesn't give the passwords away.
 * Secrets are never synced, exported or written to a settings file.
 */
object Secrets {
    private const val KEY = "plenty_files_secrets"
    private const val PREFS = "plenty_files_secrets"

    private fun key(): SecretKey {
        val ks = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (ks.getEntry(KEY, null) as? KeyStore.SecretKeyEntry)?.let { return it.secretKey }
        val gen = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        gen.init(
            KeyGenParameterSpec.Builder(KEY, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build()
        )
        return gen.generateKey()
    }

    private fun prefs(c: Context) = c.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    fun put(c: Context, id: String, secret: String?) {
        if (secret.isNullOrEmpty()) {
            prefs(c).edit().remove(name(id)).apply()
            return
        }
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, key())
        val sealed = cipher.iv + cipher.doFinal(secret.toByteArray(Charsets.UTF_8))
        prefs(c).edit().putString(name(id), Base64.encodeToString(sealed, Base64.NO_WRAP)).apply()
    }

    fun get(c: Context, id: String): String? {
        val stored = prefs(c).getString(name(id), null) ?: return null
        return try {
            val bytes = Base64.decode(stored, Base64.NO_WRAP)
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, bytes, 0, 12))
            String(cipher.doFinal(bytes, 12, bytes.size - 12), Charsets.UTF_8)
        } catch (_: Exception) {
            null
        }
    }

    fun remove(c: Context, id: String) = prefs(c).edit().remove(name(id)).apply()

    /** Named so settings exports and sync always leave it out (and it's useless off this phone anyway). */
    private fun name(id: String) = "secret_$id"
}
