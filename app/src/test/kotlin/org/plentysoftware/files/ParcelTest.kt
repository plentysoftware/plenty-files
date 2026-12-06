package org.plentysoftware.files

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.plentysoftware.files.share.Parcel
import java.io.ByteArrayOutputStream
import java.util.Random

class ParcelTest {
    private fun bytes(n: Int) = ByteArray(n).also { Random(n.toLong()).nextBytes(it) }

    private fun roundTrip(size: Int) {
        val key = Parcel.newFileKey()
        val plain = bytes(size)
        val sealed = ByteArrayOutputStream()
        Parcel.sealStream(key, plain.inputStream(), sealed)
        assertEquals("size $size", Parcel.sealedSize(size.toLong()), sealed.size().toLong())
        val back = ByteArrayOutputStream()
        Parcel.openStream(key, sealed.toByteArray().inputStream(), back)
        assertArrayEquals("size $size", plain, back.toByteArray())
    }

    @Test fun sizes() {
        for (n in listOf(0, 1, 1000, Parcel.PIECE - 1, Parcel.PIECE, Parcel.PIECE + 1, Parcel.PIECE * 3, Parcel.PIECE * 3 + 17)) roundTrip(n)
    }

    private fun fails(block: () -> Unit) {
        try {
            block()
        } catch (_: Exception) {
            return
        }
        throw AssertionError("should have failed")
    }

    @Test fun tamperingIsCaught() {
        val key = Parcel.newFileKey()
        val sealed = ByteArrayOutputStream().also { Parcel.sealStream(key, bytes(Parcel.PIECE * 2 + 50).inputStream(), it) }.toByteArray()
        val pieceLen = 4 + 12 + Parcel.PIECE + 16
        // wrong key
        fails { Parcel.openStream(Parcel.newFileKey(), sealed.inputStream(), ByteArrayOutputStream()) }
        // one bit changed
        fails { Parcel.openStream(key, sealed.copyOf().also { it[100] = (it[100].toInt() xor 1).toByte() }.inputStream(), ByteArrayOutputStream()) }
        // cut short after the first piece (would otherwise look like a smaller file)
        fails { Parcel.openStream(key, sealed.copyOfRange(0, 4 + pieceLen).inputStream(), ByteArrayOutputStream()) }
        // first two pieces swapped
        val swapped = sealed.copyOfRange(0, 4) + sealed.copyOfRange(4 + pieceLen, 4 + 2 * pieceLen) + sealed.copyOfRange(4, 4 + pieceLen) + sealed.copyOfRange(4 + 2 * pieceLen, sealed.size)
        fails { Parcel.openStream(key, swapped.inputStream(), ByteArrayOutputStream()) }
        // something added after the end
        fails { Parcel.openStream(key, (sealed + byteArrayOf(1, 2, 3)).inputStream(), ByteArrayOutputStream()) }
    }

    @Test fun keysAndNames() {
        val phone = Parcel.newInbox()
        val other = Parcel.newInbox()
        val fileKey = Parcel.newFileKey()
        val wrapped = Parcel.wrap(fileKey, Parcel.b64u(phone.public.encoded))
        assertArrayEquals(fileKey, Parcel.unwrap(wrapped, phone.private, phone.public.encoded))
        fails { Parcel.unwrap(wrapped, other.private, other.public.encoded) }
        val name = Parcel.sealName(fileKey, "Holiday photos.zip")
        assertEquals("Holiday photos.zip", Parcel.openName(fileKey, name))
        assertTrue("names can't climb out of the folder", !Parcel.openName(fileKey, Parcel.sealName(fileKey, "../../x")).contains('/'))
    }

    @Test fun hashIsWhatTheServerChecks() {
        // Plenty Connect checks the upload against a base64url SHA-256 of the sealed bytes (43 characters, no padding)
        val sealed = ByteArrayOutputStream()
        val sha = Parcel.sealStream(Parcel.newFileKey(), bytes(100_000).inputStream(), sealed)
        val expected = java.util.Base64.getUrlEncoder().withoutPadding().encodeToString(java.security.MessageDigest.getInstance("SHA-256").digest(sealed.toByteArray()))
        assertEquals(expected, sha)
        assertTrue(Regex("^[A-Za-z0-9_-]{43}$").matches(sha))
    }

    @Test fun namesAreSafeToSaveUnder() {
        assertEquals("File", Parcel.safeName(".."))
        assertEquals("File", Parcel.safeName("."))
        assertEquals("File", Parcel.safeName("   "))
        assertEquals("bashrc", Parcel.safeName(".bashrc"))
        assertTrue(!Parcel.safeName("../../etc/passwd").contains('/'))
        assertTrue(!Parcel.safeName("a\\b").contains('\\'))
        assertTrue(Parcel.safeName("bad\u0000\u0007name.txt").none { it.code < 0x20 })
        val long = Parcel.safeName("x".repeat(400) + ".pdf")
        assertTrue(long.length <= Parcel.MAX_NAME)
        assertTrue(long.endsWith(".pdf"))
        assertEquals("Holiday photos.zip", Parcel.safeName("Holiday photos.zip"))
    }

    @Test fun parcelIds() {
        assertTrue(org.plentysoftware.files.share.ParcelClient.isParcelId("pcl_ABCDEFGHijklmn_-"))
        assertTrue(!org.plentysoftware.files.share.ParcelClient.isParcelId("pcl_short"))
        assertTrue(!org.plentysoftware.files.share.ParcelClient.isParcelId("pcl_ABCDEFGHijklmn/."))
        assertTrue(!org.plentysoftware.files.share.ParcelClient.isParcelId("../pcl_ABCDEFGHijklmn"))
    }
}
