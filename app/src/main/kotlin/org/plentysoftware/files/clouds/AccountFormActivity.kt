package org.plentysoftware.files.clouds

import android.app.Activity
import android.content.Intent
import android.os.Bundle
import android.text.InputType
import android.view.Gravity
import android.widget.CheckBox
import android.widget.EditText
import android.widget.LinearLayout
import org.plentysoftware.PlentyNet
import org.plentysoftware.files.R
import org.plentysoftware.files.activities.FilesBaseActivity
import org.plentysoftware.files.ui.FilesUi
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyUi
import org.fossify.commons.extensions.getProperTextColor
import org.fossify.commons.extensions.toast
import org.fossify.commons.helpers.ensureBackgroundThread
import org.json.JSONObject
import java.util.UUID

/**
 * Signing in to a cloud or share: just the boxes that type needs, then "Check and save" connects once and lists
 * the top folder before anything is kept, so a typo shows up straight away. Also used to type a password again
 * (an account that came from another phone through Plenty Connect has no password).
 */
class AccountFormActivity : FilesBaseActivity() {
    companion object {
        private const val TYPE = "type"
        private const val ACCOUNT = "account"

        fun open(activity: Activity, type: CloudType) =
            activity.startActivity(Intent(activity, AccountFormActivity::class.java).putExtra(TYPE, type.key))

        fun edit(activity: Activity, accountId: String) =
            activity.startActivity(Intent(activity, AccountFormActivity::class.java).putExtra(ACCOUNT, accountId))
    }

    private lateinit var type: CloudType
    private var existing: CloudAccount? = null
    private val fields = LinkedHashMap<String, EditText>()
    private var ftps: CheckBox? = null
    private var busy = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        existing = intent.getStringExtra(ACCOUNT)?.let { Clouds.get(this, it) }
        type = existing?.type ?: CloudType.of(intent.getStringExtra(TYPE) ?: "") ?: run { finish(); return }
        setupPage(getString(type.label))
        draw()
    }

    private fun box(key: String, label: Int, hint: String? = null, value: String = "", kind: Int = InputType.TYPE_CLASS_TEXT, info: Int? = null) {
        column.addView(PlentyUi.text(this, getString(label), 0.9f, PlentyTheme.textAccent(this), bold = true).apply { setPadding(dp(6), dp(16), dp(6), dp(6)) })
        val field = EditText(this).apply {
            setText(value)
            this.hint = hint
            contentDescription = getString(label)
            inputType = kind
            isSingleLine = true
            minHeight = dp(52)
            setTextColor(getProperTextColor())
            setPadding(dp(16), dp(10), dp(16), dp(10))
            background = PlentyUi.rounded(this@AccountFormActivity, PlentyUi.cardColor(this@AccountFormActivity), 16,
                stroke = PlentyTheme.mix(getProperTextColor(), PlentyUi.cardColor(this@AccountFormActivity), 0.8f))
            imeOptions = android.view.inputmethod.EditorInfo.IME_ACTION_NEXT
        }
        // hint words readable on the card (4.5:1)
        PlentyUi.readableHint(field)
        column.addView(field)
        if (info != null) column.addView(PlentyUi.text(this, getString(info), 0.8f, FilesUi.muted(this)).apply { setPadding(dp(6), dp(6), dp(6), 0) })
        fields[key] = field
    }

    private fun draw() {
        column.removeAllViews()
        val e = existing
        val text = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
        val uri = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI
        val pass = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
        val number = InputType.TYPE_CLASS_NUMBER
        box("name", R.string.c_name, getString(type.label), e?.name ?: "", InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_WORDS)
        when (type) {
            CloudType.NEXTCLOUD, CloudType.OPENCLOUD, CloudType.OWNCLOUD, CloudType.SEAFILE, CloudType.WEBDAV -> {
                box("address", R.string.c_address, getString(R.string.c_address_hint_web), e?.address ?: "", uri)
                box("user", R.string.c_user, null, e?.user ?: "", text)
                val selfHosted = type != CloudType.WEBDAV && type != CloudType.SEAFILE
                box("secret", if (selfHosted) R.string.c_app_password else R.string.c_password, null, "", pass, if (selfHosted) R.string.c_app_password_info else null)
            }
            CloudType.SMB -> {
                box("address", R.string.c_address, getString(R.string.c_address_hint_host), e?.address ?: "", uri)
                box("folder", R.string.c_share, getString(R.string.c_share_hint), e?.folder ?: "", text)
                box("user", R.string.c_user, null, e?.user ?: "", text)
                box("secret", R.string.c_password, null, "", pass)
                box("port", R.string.c_port, "445", (e?.port?.takeIf { it > 0 } ?: "").toString(), number)
            }
            CloudType.SFTP, CloudType.FTP -> {
                box("address", R.string.c_address, getString(R.string.c_address_hint_host), e?.address ?: "", uri)
                box("user", R.string.c_user, null, e?.user ?: "", text)
                box("secret", R.string.c_password, null, "", pass)
                box("folder", R.string.c_folder, "/", e?.folder ?: "", text)
                box("port", R.string.c_port, type.defaultPort.toString(), (e?.port?.takeIf { it > 0 } ?: "").toString(), number)
                if (type == CloudType.FTP) {
                    ftps = CheckBox(this).apply {
                        setText(R.string.c_secure_ftp)
                        isChecked = e?.extra?.optBoolean("ftps", true) ?: true
                        setTextColor(getProperTextColor())
                        minHeight = dp(52)
                    }
                    column.addView(ftps, FilesUi.lp(top = dp(10)))
                }
            }
            CloudType.S3 -> {
                box("address", R.string.c_address, "https://s3.example.com", e?.address ?: "", uri)
                box("folder", R.string.c_bucket, null, e?.folder ?: "", text)
                box("region", R.string.c_region, "us-east-1", e?.extra?.optString("region") ?: "", text)
                box("user", R.string.c_access_key, null, e?.user ?: "", text)
                box("secret", R.string.c_secret_key, null, "", pass)
            }
            CloudType.SAF -> finish()
        }
        if (e != null) column.addView(PlentyUi.text(this, getString(R.string.c_needs_password, e.name), 0.85f).apply { setPadding(dp(6), dp(14), dp(6), 0) })
        column.addView(FilesUi.button(this, getString(R.string.c_test_and_save), R.drawable.f_ic_tick, true) { save() }, FilesUi.lp(top = dp(24)))
        column.addView(PlentyUi.text(this, getString(R.string.c_note), 0.8f, FilesUi.muted(this)).apply { gravity = Gravity.CENTER; setPadding(dp(8), dp(14), dp(8), 0) })
    }

    private fun value(key: String) = fields[key]?.text?.toString()?.trim().orEmpty()

    private fun save() {
        if (busy) return
        val address = value("address")
        if (address.isEmpty()) return toast(getString(R.string.c_fill_in, getString(R.string.c_address)))
        if (type == CloudType.S3 && value("folder").isEmpty()) return toast(getString(R.string.c_fill_in, getString(R.string.c_bucket)))
        if (type == CloudType.SMB && value("folder").isEmpty()) return toast(getString(R.string.c_fill_in, getString(R.string.c_share)))
        if (address.startsWith("http://") && !PlentyNet.safeToUse(address)) {
            PlentyDialogs.show(this, getString(type.label), getString(R.string.c_plain_http), getString(R.string.ok), {})
            return
        }
        val extra = JSONObject()
        if (type == CloudType.S3) extra.put("region", value("region"))
        if (type == CloudType.FTP) extra.put("ftps", ftps?.isChecked ?: true)
        val account = CloudAccount(
            existing?.id ?: UUID.randomUUID().toString(), type,
            value("name").ifEmpty { hostName(address) }, address, value("user"), value("folder"), value("port").toIntOrNull() ?: 0, extra,
        )
        val secret = value("secret").ifEmpty { existing?.let { Secrets.get(this, it.id) } ?: "" }
        check(account, secret)
    }

    private fun hostName(address: String) = address.removePrefix("https://").removePrefix("http://").substringBefore('/').ifEmpty { getString(type.label) }

    private fun check(account: CloudAccount, secret: String) {
        busy = true
        toast(R.string.c_checking)
        ensureBackgroundThread {
            val problem: Any? = try {
                val s = NetworkSources.open(this, account, secret)
                try {
                    s.list(s.root)
                } finally {
                    s.close()
                }
                null
            } catch (k: SftpSource.NewKey) {
                k
            } catch (e: Exception) {
                (e as? SourceProblem)?.message ?: e.message ?: e.javaClass.simpleName
            }
            runOnUiThread {
                busy = false
                if (isDestroyed) return@runOnUiThread
                when (problem) {
                    null -> {
                        Clouds.put(this, account, secret)
                        toast(getString(R.string.c_added, account.name))
                        setResult(Activity.RESULT_OK)
                        // back to Browse, where the new place is listed
                        startActivity(Intent(this, org.plentysoftware.files.activities.MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP))
                        finish()
                    }
                    is SftpSource.NewKey -> PlentyDialogs.show(this, getString(type.label),
                        getString(if (problem.changed) R.string.c_fingerprint_changed else R.string.c_fingerprint_new, problem.fingerprint),
                        getString(R.string.c_trust), {
                            SftpSource.trust(this, account.id, problem.fingerprint)
                            check(account, secret)
                        }, getString(R.string.cancel))
                    else -> PlentyDialogs.show(this, getString(type.label), getString(R.string.c_cant_connect, problem.toString()), getString(R.string.ok), {})
                }
            }
        }
    }
}
