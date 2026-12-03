package org.plentysoftware.files

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.plentysoftware.files.clouds.CloudAccount
import org.plentysoftware.files.clouds.CloudType
import org.plentysoftware.files.security.ZipPaths
import org.plentysoftware.files.sync.FilesSync
import java.io.File
import java.nio.file.Files

class ZipPathsTest {
    private val root = Files.createTempDirectory("zip").toFile()
    private val folder = File(root, "photos").apply { mkdirs() }

    @Test fun inside() {
        assertTrue(ZipPaths.isInside(folder.path, "${folder.path}/a.jpg"))
        assertTrue(ZipPaths.isInside(folder.path, "${folder.path}/sub/../b.jpg"))
        assertTrue(ZipPaths.isInside(folder.path, folder.path))
    }

    @Test fun zipSlipIsOutside() {
        assertFalse(ZipPaths.isInside(folder.path, "${folder.path}/../evil.txt"))
        assertFalse(ZipPaths.isInside(folder.path, "${folder.path}/../../../etc/passwd"))
        // a sibling folder whose name starts the same (photos2) is not inside photos
        assertFalse(ZipPaths.isInside(folder.path, "${folder.path}/../photos2/x"))
    }

    @Test fun badNames() {
        assertTrue(ZipPaths.isBadName("/data/x"))
        assertTrue(ZipPaths.isBadName("\\x"))
        assertTrue(ZipPaths.isBadName("a\u0000b"))
        assertFalse(ZipPaths.isBadName("folder/a.txt"))
    }
}

class FilesSyncTest {
    private fun cloud(id: String, name: String = id, type: CloudType = CloudType.WEBDAV, address: String = "https://$id.example") =
        CloudAccount(id, type, name, address, "sam", "", 0, JSONObject())

    @Test fun passwordsInAddressesAreTakenOut() {
        assertEquals("https://cloud.example/dav", FilesSync.withoutSignIn("https://sam:secret@cloud.example/dav"))
        assertEquals("sftp://nas.local:22", FilesSync.withoutSignIn("sftp://sam@nas.local:22"))
        assertEquals("192.168.1.10/share", FilesSync.withoutSignIn("sam:secret@192.168.1.10/share"))
        assertEquals("https://cloud.example/a@b", FilesSync.withoutSignIn("https://cloud.example/a@b"))
        assertEquals("192.168.1.10", FilesSync.withoutSignIn("192.168.1.10"))
    }

    @Test fun phoneOnlySettingsStayOnThePhone() {
        listOf("enable_root_access", "is_root_available", "home_folder", "sd_card_path_2", "otg_tree_uri_2", "view_type_folder_/storage/x",
            "plenty_files_share_name", "plenty_files_scan_folder", "plenty_files_share_folder", "file_column_cnt", "was_otg_handled_2",
            "protected_folder_path_0", "volume_name", "external_primary", "temporarily_show_hidden", "last_copy_path").forEach {
            assertTrue(it, FilesSync.isThisPhoneOnly(it))
        }
        listOf("show_hidden", "press_back_twice", "plenty_theme_mode", "font_size", "plenty_files_scan_auto", "plenty_files_open_own",
            "plenty_files_large_mb", "display_file_names").forEach {
            assertFalse(it, FilesSync.isThisPhoneOnly(it))
        }
    }

    @Test fun otherAppsFoldersAndJunkAreNotSynced() {
        assertNull(FilesSync.cleanCloud(cloud("a", type = CloudType.SAF)))
        assertNull(FilesSync.cleanCloud(cloud("")))
        val c = FilesSync.cleanCloud(CloudAccount("x", CloudType.S3, "n".repeat(500), "https://k:s@s3.example", "AKIA", "bucket", 99999,
            JSONObject().put("region", "ap-southeast-2").put("password", "nope")))!!
        assertEquals(100, c.name.length)
        assertEquals("https://s3.example", c.address)
        assertEquals(0, c.port)
        assertEquals("ap-southeast-2", c.extra.optString("region"))
        assertFalse(c.extra.has("password"))
    }

    @Test fun reinstallGetsEverythingBack() {
        // a new install has nothing; the server has two clouds: both come back
        val merged = FilesSync.mergeClouds(emptyList(), listOf(cloud("a"), cloud("b")), emptySet(), localWins = false)
        assertEquals(listOf("a", "b"), merged.map { it.id })
    }

    @Test fun nothingLostOrDoubled() {
        val merged = FilesSync.mergeClouds(listOf(cloud("a"), cloud("c")), listOf(cloud("a"), cloud("b")), emptySet(), localWins = true)
        assertEquals(listOf("a", "c", "b"), merged.map { it.id })
    }

    @Test fun removedStaysRemoved() {
        val merged = FilesSync.mergeClouds(listOf(cloud("a")), listOf(cloud("a"), cloud("b")), setOf("b"), localWins = false)
        assertEquals(listOf("a"), merged.map { it.id })
    }

    @Test fun unsentChangeHereWins() {
        val here = FilesSync.mergeClouds(listOf(cloud("a", "Home NAS")), listOf(cloud("a", "Old name")), emptySet(), localWins = true)
        assertEquals("Home NAS", here.single().name)
        val there = FilesSync.mergeClouds(listOf(cloud("a", "Old name")), listOf(cloud("a", "Home NAS")), emptySet(), localWins = false)
        assertEquals("Home NAS", there.single().name)
    }

    @Test fun thisPhonesAppFoldersAreKept() {
        val saf = cloud("s", type = CloudType.SAF)
        val merged = FilesSync.mergeClouds(listOf(saf), listOf(cloud("s", type = CloudType.WEBDAV)), emptySet(), localWins = false)
        assertEquals(CloudType.SAF, merged.single().type)
    }
}
