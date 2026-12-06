package org.plentysoftware.files.clouds

import okhttp3.Dns
import org.plentysoftware.PlentyNet
import java.net.InetAddress
import java.net.URI
import java.net.UnknownHostException

/**
 * Where Plenty Files may talk in the open. Anything not encrypted (http, plain FTP, SMB without encryption) is only
 * for servers on your own network (a NAS at home, a Tailscale address): a name is looked up, and every address it has
 * must be on your network (a name only sounds local; a search domain or a bad DNS answer can point it at the
 * internet). Everything else must be encrypted. Call off the main thread: it looks names up.
 */
object NetGuard {
    /** The words when an address isn't allowed in the open. */
    const val PLAIN_HTTP = "http is only for servers on your own network. Use https for anything on the internet."

    /** True for https, and for http to a server on your own network (looked up: every address must be local). */
    fun safeUrl(url: String): Boolean = PlentyNet.safeToConnect(url)

    /** Throws [SourceProblem] if [url] isn't [safeUrl]. */
    fun checkUrl(url: String) {
        if (!safeUrl(url)) throw SourceProblem(PLAIN_HTTP)
    }

    /** Is [host] (a name or a number) on your own network, every address it has? */
    fun isLocalHost(host: String): Boolean {
        val h = host.trim().trim('[', ']')
        if (h.isEmpty()) return false
        return PlentyNet.safeToConnect("http://" + (if (h.contains(':')) "[$h]" else h) + "/")
    }

    /**
     * For OkHttp: the addresses a name has, but for a plain http server only when every one is on your own network.
     * The check above looks the name up once; this makes sure the address actually used is the one that was checked
     * (a name can't answer "home" to the check and "internet" to the connection).
     */
    fun dnsFor(url: String): Dns {
        val plain = try {
            URI(url.trim()).scheme.equals("http", ignoreCase = true)
        } catch (_: Exception) {
            true
        }
        if (!plain) return Dns.SYSTEM
        return object : Dns {
            override fun lookup(hostname: String): List<InetAddress> {
                val all = Dns.SYSTEM.lookup(hostname)
                if (all.isEmpty() || !all.all { PlentyNet.isLocal(it) }) throw UnknownHostException("$hostname isn't on your own network")
                return all
            }
        }
    }
}
