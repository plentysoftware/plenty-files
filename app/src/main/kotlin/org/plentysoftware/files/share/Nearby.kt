package org.plentysoftware.files.share

import android.content.Context
import java.util.concurrent.Executors

/**
 * Phones and computers nearby. Listening (and this phone's encrypted receiving server) only runs while a screen
 * that needs it is showing: the Share tab, Send or Receive. When the last one goes, both stop, so nothing on the
 * Wi-Fi can reach the phone and the battery isn't used.
 */
object Nearby {
    private const val FRESH = 5 * 60 * 1000L
    private val holders = HashSet<String>()
    // starting and stopping run one after another, in order, so a quick stop-then-start never ends up stopped
    private val worker = Executors.newSingleThreadExecutor()

    @Synchronized
    fun start(c: Context, who: String, changed: () -> Unit) {
        holders.add(who)
        if (!ShareSettings.localSend(c)) return
        LocalSend.onPeers = changed
        val app = c.applicationContext
        worker.execute {
            try {
                LocalSend.discover(app)
            } catch (_: Exception) {
            }
        }
    }

    @Synchronized
    fun stop(who: String) {
        if (!holders.remove(who) || holders.isNotEmpty()) return
        LocalSend.onPeers = null
        worker.execute {
            synchronized(this) { if (holders.isNotEmpty()) return@execute }
            LocalSend.stopDiscovery()
            LocalSend.stopServer()
        }
    }

    fun peers(): List<LocalSend.Peer> {
        val now = System.currentTimeMillis()
        return LocalSend.peers.values.filter { now - it.seen < FRESH }.sortedBy { it.alias.lowercase() }
    }
}
