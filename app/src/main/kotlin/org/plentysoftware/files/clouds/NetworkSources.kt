package org.plentysoftware.files.clouds

import android.content.Context

/** Opens the right kind of connection for an account. Call off the main thread: it connects straight away. */
object NetworkSources {
    fun open(c: Context, a: CloudAccount, secret: String?): Source = when (a.type) {
        CloudType.NEXTCLOUD, CloudType.OPENCLOUD, CloudType.OWNCLOUD, CloudType.SEAFILE, CloudType.WEBDAV ->
            WebDavSource(WebDavSource.baseFor(a.type, a.address, a.user), a.user, secret)
        CloudType.SMB -> SmbSource(a.address, a.port, a.user, secret, a.folder)
        CloudType.SFTP -> SftpSource(c, a.id, a.address, a.port, a.user, secret, a.folder)
        CloudType.FTP -> FtpSource(a.address, a.port, a.user, secret, a.extra.optBoolean("ftps", true), a.folder)
        CloudType.S3 -> S3Source(a.address, a.folder, a.user, secret ?: "", a.extra.optString("region"))
        CloudType.SAF -> SafSource(c, android.net.Uri.parse(a.address))
    }
}
