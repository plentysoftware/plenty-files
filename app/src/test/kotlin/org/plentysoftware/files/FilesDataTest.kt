package org.plentysoftware.files

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.plentysoftware.files.clouds.CloudAccount
import org.plentysoftware.files.clouds.CloudType
import org.plentysoftware.files.data.FilesData

/** 0.20.1: saved clouds in Your data's Export and Move to a new phone. */
class FilesDataTest {
    private val nas = CloudAccount("nas", CloudType.WEBDAV, "Home NAS", "https://sam:secret@nas.local/dav", user = "sam", folder = "/photos")
    private val saf = CloudAccount("saf", CloudType.SAF, "Downloads in another app", "content://com.android.externalstorage.documents/tree/x")

    @Test
    fun cloudsGoWithoutPasswordsOrThisPhonesFolders() {
        val json = FilesData.cloudsJson(listOf(nas, saf))
        val text = json.toString()
        // a password written into the address is taken out
        assertTrue("secret" !in text)
        // a folder from another app on this phone means nothing on another phone
        assertTrue("content://" !in text)
        val back = FilesData.cloudsFrom(JSONObject(text))!!
        assertEquals(1, back.size)
        assertEquals("nas", back[0].id)
        assertEquals("https://nas.local/dav", back[0].address)
        assertEquals("sam", back[0].user)
        assertEquals("/photos", back[0].folder)
    }

    @Test
    fun onlyPlentyFilesFilesAreTaken() {
        assertNull(FilesData.cloudsFrom(JSONObject().put("app", "weather")))
        assertEquals(emptyList<CloudAccount>(), FilesData.cloudsFrom(JSONObject().put("app", "plenty-files")))
        // an address with a password in it, from a hand-made file, is cleaned on the way in too
        val made = JSONObject("""{"app":"plenty-files","clouds":[{"id":"x","type":"webdav","name":"X","address":"http://a:b@10.0.0.2/"}]}""")
        assertEquals("http://10.0.0.2/", FilesData.cloudsFrom(made)!![0].address)
    }
}
