package family.plenty.files.share

import android.content.Context

/** The Share tab's list of phones and computers nearby: started when the tab shows, forgotten after a while. */
object Nearby {
    private const val FRESH = 5 * 60 * 1000L

    fun start(c: Context, changed: () -> Unit) {
        if (!ShareSettings.localSend(c)) return
        LocalSend.onPeers = changed
        org.fossify.commons.helpers.ensureBackgroundThread {
            try {
                LocalSend.discover(c)
            } catch (_: Exception) {
            }
        }
    }

    fun peers(): List<LocalSend.Peer> {
        val now = System.currentTimeMillis()
        return LocalSend.peers.values.filter { now - it.seen < FRESH }.sortedBy { it.alias.lowercase() }
    }
}
