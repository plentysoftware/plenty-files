package org.plentysoftware.files.share

import java.io.DataInputStream
import java.io.DataOutputStream
import java.io.EOFException
import java.io.InputStream
import java.io.OutputStream
import java.nio.ByteBuffer
import java.security.KeyFactory
import java.security.KeyPair
import java.security.KeyPairGenerator
import java.security.MessageDigest
import java.security.PrivateKey
import java.security.SecureRandom
import java.security.spec.ECGenParameterSpec
import java.security.spec.PKCS8EncodedKeySpec
import java.security.spec.X509EncodedKeySpec
import java.util.Base64
import javax.crypto.Cipher
import javax.crypto.KeyAgreement
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec

/**
 * Files sent to someone through Plenty Connect, sealed on this phone so only their phones can open them. The
 * server only ever holds the sealed bytes and their size: not the file, not its name.
 *
 * - Each phone with Plenty Files has an "inbox" key pair (P-256, the same kind the rest of Plenty Connect uses).
 *   Its private half never leaves the phone (it's kept encrypted by Android's key store).
 * - Sending makes a new random file key, seals the file with it (AES-256-GCM, in 64 KB pieces that can't be
 *   reordered, dropped or cut short), seals the name the same way, and seals the file key once for each of the
 *   other person's phones (ECDH with a one-off key, then HKDF-SHA256, then AES-256-GCM).
 *
 * Format of a sealed file: "PLP1", then pieces of [length (4 bytes)][12-byte IV][ciphertext+16-byte tag], where
 * each piece's extra data is its number (8 bytes) and whether it's the last (1 byte). It must end with a last piece.
 */
object Parcel {
    private const val MAGIC = "PLP1"
    const val PIECE = 64 * 1024
    private const val INFO_KEY = "plenty-parcel-v1 key"
    private val random = SecureRandom()

    fun b64u(b: ByteArray): String = Base64.getUrlEncoder().withoutPadding().encodeToString(b)
    fun unb64u(s: String): ByteArray = Base64.getUrlDecoder().decode(s)

    // ------------------------------------------------------------------ inbox keys

    fun newInbox(): KeyPair = KeyPairGenerator.getInstance("EC").apply { initialize(ECGenParameterSpec("secp256r1"), random) }.generateKeyPair()

    fun privateKey(pkcs8: ByteArray): PrivateKey = KeyFactory.getInstance("EC").generatePrivate(PKCS8EncodedKeySpec(pkcs8))

    /** Seals [fileKey] for the phone whose inbox key is [recipient] (its public key, base64url SPKI). */
    fun wrap(fileKey: ByteArray, recipient: String): String {
        val spki = unb64u(recipient)
        val pub = KeyFactory.getInstance("EC").generatePublic(X509EncodedKeySpec(spki))
        val eph = newInbox()
        val secret = KeyAgreement.getInstance("ECDH").run {
            init(eph.private)
            doPhase(pub, true)
            generateSecret()
        }
        val mine = eph.public.encoded
        val k = hkdf(secret, mine + spki, INFO_KEY.toByteArray())
        val sealed = seal(k, fileKey, "key".toByteArray())
        val out = java.io.ByteArrayOutputStream()
        DataOutputStream(out).apply {
            writeShort(mine.size)
            write(mine)
            write(sealed)
        }
        return b64u(out.toByteArray())
    }

    /** Opens a file key sealed for this phone ([mine] is this phone's private key, [myPublic] its public key). */
    fun unwrap(wrapped: String, mine: PrivateKey, myPublic: ByteArray): ByteArray {
        val b = unb64u(wrapped)
        val inp = DataInputStream(b.inputStream())
        val n = inp.readUnsignedShort()
        if (n <= 0 || n > 512) throw IllegalArgumentException("bad key")
        val eph = ByteArray(n).also { inp.readFully(it) }
        val rest = inp.readBytes()
        val pub = KeyFactory.getInstance("EC").generatePublic(X509EncodedKeySpec(eph))
        val secret = KeyAgreement.getInstance("ECDH").run {
            init(mine)
            doPhase(pub, true)
            generateSecret()
        }
        val k = hkdf(secret, eph + myPublic, INFO_KEY.toByteArray())
        return open(k, rest, "key".toByteArray())
    }

    // ------------------------------------------------------------------ the file and its name

    fun newFileKey(): ByteArray = ByteArray(32).also { random.nextBytes(it) }

    fun sealName(fileKey: ByteArray, name: String): String = b64u(seal(fileKey, name.toByteArray(), "name".toByteArray()))
    fun openName(fileKey: ByteArray, sealed: String): String = safeName(String(open(fileKey, unb64u(sealed), "name".toByteArray())))

    /**
     * A name that's safe to save under in a folder, whatever the sender's phone said: no folder parts ("/", "\\"),
     * no control characters, not "." or "..", not starting with a dot (a hidden file), and not too long.
     */
    fun safeName(name: String, fallback: String = "File"): String {
        val clean = name.map { ch -> if (ch == '/' || ch == '\\' || ch.code < 0x20 || ch.code == 0x7f) '_' else ch }.joinToString("")
            .trim().trimStart('.').trim()
        if (clean.isEmpty()) return fallback
        if (clean.length <= MAX_NAME) return clean
        // keep the ending (".pdf") when cutting a long name short
        val ext = clean.substringAfterLast('.', "").takeIf { it.isNotEmpty() && it.length <= 10 && it != clean }?.let { ".$it" } ?: ""
        return clean.take(MAX_NAME - ext.length).trimEnd() + ext
    }

    /** The longest name a parcel is saved under (Android's own limit is 255 bytes). */
    const val MAX_NAME = 120

    /** How big the sealed file will be, for a file of [size] bytes. */
    fun sealedSize(size: Long): Long {
        val pieces = if (size == 0L) 1L else (size + PIECE - 1) / PIECE
        return MAGIC.length + pieces * (4 + 12 + 16) + size
    }

    /**
     * Seals [input] into [output]; returns the sealed bytes' SHA-256 as base64url (43 characters), the form Plenty
     * Connect checks the upload against (POST /api/v1/parcels `sha256`, and X-Content-SHA256 on the body).
     */
    fun sealStream(fileKey: ByteArray, input: InputStream, output: OutputStream, progress: (Long) -> Unit = {}): String {
        val md = MessageDigest.getInstance("SHA-256")
        fun put(b: ByteArray) {
            md.update(b)
            output.write(b)
        }
        put(MAGIC.toByteArray())
        val buf = ByteArray(PIECE)
        var next = ByteArray(PIECE)
        var have = readFull(input, buf)
        var index = 0L
        var done = 0L
        while (true) {
            val nextHave = if (have == PIECE) readFull(input, next) else 0
            val last = nextHave <= 0
            val sealed = seal(fileKey, buf.copyOf(have), aad(index, last))
            put(ByteBuffer.allocate(4).putInt(sealed.size).array())
            put(sealed)
            done += have
            progress(done)
            if (last) break
            System.arraycopy(next, 0, buf, 0, nextHave)
            have = nextHave
            index++
            next = ByteArray(PIECE)
        }
        output.flush()
        return b64u(md.digest())
    }

    /** Opens a sealed file from [input] into [output]. Throws if anything was changed, reordered or cut off. */
    fun openStream(fileKey: ByteArray, input: InputStream, output: OutputStream) {
        val inp = DataInputStream(input)
        val magic = ByteArray(4).also { inp.readFully(it) }
        if (String(magic) != MAGIC) throw IllegalArgumentException("not a sealed file")
        var index = 0L
        while (true) {
            val n = try {
                inp.readInt()
            } catch (_: EOFException) {
                throw IllegalArgumentException("cut short")
            }
            if (n < 28 || n > PIECE + 28) throw IllegalArgumentException("bad piece")
            val piece = ByteArray(n).also { inp.readFully(it) }
            // a piece opens only at its own place, and the "last" mark can't be moved
            val plain = try {
                open(fileKey, piece, aad(index, false))
            } catch (_: Exception) {
                val p = open(fileKey, piece, aad(index, true))
                output.write(p)
                if (inp.read() != -1) throw IllegalArgumentException("extra after the end")
                output.flush()
                return
            }
            output.write(plain)
            index++
        }
    }

    private fun readFull(input: InputStream, buf: ByteArray): Int {
        var got = 0
        while (got < buf.size) {
            val n = input.read(buf, got, buf.size - got)
            if (n < 0) break
            got += n
        }
        return got
    }

    private fun aad(index: Long, last: Boolean) = ByteBuffer.allocate(9).putLong(index).put(if (last) 1 else 0).array()

    // ------------------------------------------------------------------ AES-GCM and HKDF

    private fun seal(key: ByteArray, plain: ByteArray, aad: ByteArray): ByteArray {
        val iv = ByteArray(12).also { random.nextBytes(it) }
        val c = Cipher.getInstance("AES/GCM/NoPadding")
        c.init(Cipher.ENCRYPT_MODE, SecretKeySpec(key, "AES"), GCMParameterSpec(128, iv))
        c.updateAAD(aad)
        return iv + c.doFinal(plain)
    }

    private fun open(key: ByteArray, blob: ByteArray, aad: ByteArray): ByteArray {
        if (blob.size < 28) throw IllegalArgumentException("too short")
        val c = Cipher.getInstance("AES/GCM/NoPadding")
        c.init(Cipher.DECRYPT_MODE, SecretKeySpec(key, "AES"), GCMParameterSpec(128, blob, 0, 12))
        c.updateAAD(aad)
        return c.doFinal(blob, 12, blob.size - 12)
    }

    /** HKDF-SHA256 (RFC 5869), 32 bytes. */
    fun hkdf(ikm: ByteArray, salt: ByteArray, info: ByteArray): ByteArray {
        val mac = javax.crypto.Mac.getInstance("HmacSHA256")
        mac.init(SecretKeySpec(if (salt.isEmpty()) ByteArray(32) else salt, "HmacSHA256"))
        val prk = mac.doFinal(ikm)
        mac.init(SecretKeySpec(prk, "HmacSHA256"))
        mac.update(info)
        mac.update(1)
        return mac.doFinal()
    }
}
