package org.plentysoftware.files.scan

import android.Manifest
import android.annotation.SuppressLint
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.net.Uri
import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.ImageButton
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.activity.result.contract.ActivityResultContracts
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageCapture
import androidx.camera.core.ImageCaptureException
import androidx.camera.core.Preview
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.core.content.ContextCompat
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import org.plentysoftware.files.R
import org.plentysoftware.files.activities.SimpleActivity
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyUi
import org.fossify.commons.extensions.toast
import org.fossify.commons.helpers.ensureBackgroundThread
import java.io.File
import java.util.concurrent.Executors
import kotlin.math.abs

/**
 * The scanner's camera, as designed: the camera fills the screen with the page's edges outlined as it's found,
 * Document, Receipt, ID card and Book along the bottom, the shutter, the pages taken so far (tap to review and
 * save) and From your photos. With Auto capture on, it takes the picture itself once the page holds still.
 * The camera is only asked for here, the first time you scan; photos never leave the phone.
 */
class ScanActivity : SimpleActivity() {
    companion object {
        /** About a second and a half of the page holding still before Auto capture takes it. */
        private const val STEADY = 14
        const val FROM_PHOTOS = "from_photos"
        const val ADDING = "adding"
    }

    private lateinit var preview: PreviewView
    private lateinit var outline: Outline
    private lateinit var count: TextView
    private lateinit var thumb: FrameLayout
    private lateinit var hint: TextView
    private val modeViews = LinkedHashMap<String, TextView>()
    private var capture: ImageCapture? = null
    private val analyser = Executors.newSingleThreadExecutor()
    private var flash = ImageCapture.FLASH_MODE_AUTO
    private var stable = 0
    private var lastQuad: ScanImage.Quad? = null
    private var lastShot = 0L
    private var taking = false
    /** After Auto capture takes a page it waits for a new page (or the page to move away) before taking another. */
    private var armed = true
    private var shotQuad: ScanImage.Quad? = null

    private val askCamera = registerForActivityResult(ActivityResultContracts.RequestPermission()) { ok ->
        if (ok) startCamera() else {
            toast(R.string.s_camera_needed)
            if (ScanSession.pages.isEmpty()) finish()
        }
    }

    private val pickPhotos = registerForActivityResult(ActivityResultContracts.GetMultipleContents()) { uris -> if (uris.isNotEmpty()) importPhotos(uris) }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (!intent.getBooleanExtra(ADDING, false) && savedInstanceState == null) ScanSession.clear(this)
        build()
        // Debug builds only: the screen check hands over sample pages so it can look at Save scan without a camera
        if (org.plentysoftware.files.BuildConfig.DEBUG && savedInstanceState == null) intent.getStringExtra("plenty_screens_pages")?.let { list ->
            ensureBackgroundThread {
                list.split(',').map { File(it) }.filter { it.isFile }.forEach { src ->
                    val f = File(ScanSession.dir(this), "page-${System.nanoTime()}.jpg")
                    src.copyTo(f, overwrite = true)
                    ScanSession.add(this, f, lookFor(ScanSession.mode))
                }
                runOnUiThread { review() }
            }
            return
        }
        if (intent.getBooleanExtra(FROM_PHOTOS, false) && savedInstanceState == null) {
            pickPhotos.launch("image/*")
        }
        if (ContextCompat.checkSelfPermission(this, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) startCamera()
        else if (!intent.getBooleanExtra(FROM_PHOTOS, false)) askCamera.launch(Manifest.permission.CAMERA)
    }

    override fun onResume() {
        super.onResume()
        updateCount()
    }

    override fun onDestroy() {
        super.onDestroy()
        analyser.shutdown()
    }

    private fun dp(v: Int) = PlentyUi.dp(this, v)

    private fun build() {
        val bar = PlentyTheme.shownBarColor(this)
        val on = PlentyTheme.onColor(bar)
        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setBackgroundColor(0xFF15120D.toInt()) }

        // top bar: close, title, flash, auto capture
        val top = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            background = PlentyUi.rounded(this@ScanActivity, bar, 28, top = false)
            setPadding(dp(6), 0, dp(10), dp(10))
        }
        ViewCompat.setOnApplyWindowInsetsListener(top) { v, i ->
            v.setPadding(v.paddingLeft, i.getInsets(WindowInsetsCompat.Type.statusBars()).top + dp(4), v.paddingRight, v.paddingBottom)
            i
        }
        top.addView(PlentyUi.iconButton(this, R.drawable.f_ic_plus, getString(R.string.cancel), on) { finish() }.apply { rotation = 45f })
        top.addView(PlentyUi.text(this, getString(R.string.f_tab_scan), 1.4f, on, bold = true), LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        lateinit var flashBtn: ImageButton
        flashBtn = PlentyUi.iconButton(this, R.drawable.f_ic_flash, getString(R.string.s_flash_auto), on) {
            flash = when (flash) {
                ImageCapture.FLASH_MODE_AUTO -> ImageCapture.FLASH_MODE_ON
                ImageCapture.FLASH_MODE_ON -> ImageCapture.FLASH_MODE_OFF
                else -> ImageCapture.FLASH_MODE_AUTO
            }
            capture?.flashMode = flash
            flashBtn.alpha = if (flash == ImageCapture.FLASH_MODE_OFF) 0.4f else 1f
            flashBtn.contentDescription = getString(when (flash) {
                ImageCapture.FLASH_MODE_ON -> R.string.s_flash_on
                ImageCapture.FLASH_MODE_OFF -> R.string.s_flash_off
                else -> R.string.s_flash_auto
            })
            toast(flashBtn.contentDescription.toString())
        }
        top.addView(flashBtn)
        // Auto capture is a clear On/Off switch: filled with a tick when it's on, outlined when it's off.
        val auto = PlentyUi.text(this, "", 0.82f, on, bold = true).apply {
            gravity = Gravity.CENTER
            minHeight = dp(40)
            setPadding(dp(14), 0, dp(14), 0)
            isClickable = true
            isFocusable = true
            fun paint() {
                val isOn = ScanSettings.autoCapture(this@ScanActivity)
                text = getString(if (isOn) R.string.s_auto_on else R.string.s_auto_off)
                setTextColor(if (isOn) bar else on)
                background = if (isOn) PlentyUi.rounded(this@ScanActivity, on, 20)
                else PlentyUi.rounded(this@ScanActivity, 0, 20).apply { setStroke(dp(2), (on and 0x00FFFFFF) or 0x99000000.toInt()) }
                ViewCompat.setStateDescription(this, getString(if (isOn) R.string.s_on else R.string.s_off))
                contentDescription = getString(R.string.s_auto_capture)
            }
            paint()
            setOnClickListener {
                val now = !ScanSettings.autoCapture(this@ScanActivity)
                ScanSettings.setAutoCapture(this@ScanActivity, now)
                paint()
                armed = true
                stable = 0
                hintFor(lastQuad != null)
                toast(if (now) R.string.s_auto_on_note else R.string.s_auto_off_note)
            }
        }
        top.addView(auto)
        root.addView(top)

        // the camera, with the outline over it
        val stage = FrameLayout(this)
        preview = PreviewView(this).apply { scaleType = PreviewView.ScaleType.FIT_CENTER }
        stage.addView(preview)
        outline = Outline(this)
        stage.addView(outline)
        hint = PlentyUi.text(this, getString(R.string.s_looking), 0.85f, Color.WHITE, bold = true).apply {
            background = PlentyUi.rounded(this@ScanActivity, 0xC815120D.toInt(), 18)
            setPadding(dp(14), dp(8), dp(14), dp(8))
        }
        stage.addView(hint, FrameLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.TOP or Gravity.CENTER_HORIZONTAL).apply { topMargin = dp(14) })
        root.addView(stage, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))

        // modes
        val modes = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER; setPadding(0, dp(10), 0, dp(10)) }
        listOf("document" to R.string.s_mode_document, "receipt" to R.string.s_mode_receipt, "id" to R.string.s_mode_id, "book" to R.string.s_mode_book).forEach { (id, label) ->
            val v = PlentyUi.text(this, getString(label), 0.85f, Color.WHITE, bold = true).apply {
                gravity = Gravity.CENTER
                minHeight = dp(40)
                setPadding(dp(14), 0, dp(14), 0)
                isClickable = true
                isFocusable = true
                setOnClickListener {
                    ScanSession.mode = id
                    paintModes()
                }
            }
            modeViews[id] = v
            modes.addView(v, LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { marginEnd = dp(6) })
        }
        paintModes()
        root.addView(modes)

        // bottom bar: pages, shutter, from photos
        val bottom = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            background = PlentyUi.rounded(this@ScanActivity, bar, 28, bottom = false)
            setPadding(dp(28), dp(16), dp(28), dp(16))
        }
        ViewCompat.setOnApplyWindowInsetsListener(bottom) { v, i ->
            v.setPadding(v.paddingLeft, v.paddingTop, v.paddingRight, i.getInsets(WindowInsetsCompat.Type.navigationBars()).bottom + dp(16))
            i
        }
        thumb = FrameLayout(this).apply {
            isClickable = true
            isFocusable = true
            contentDescription = getString(R.string.s_review)
            setOnClickListener { review() }
        }
        count = PlentyUi.text(this, "", 0.75f, Color.WHITE, bold = true).apply {
            gravity = Gravity.CENTER
            background = PlentyUi.rounded(this@ScanActivity, PlentyTheme.buttonColor(this@ScanActivity), 11)
        }
        thumb.addView(View(this).apply { background = PlentyUi.rounded(this@ScanActivity, 0xFFE8E2D4.toInt(), 6); rotation = 6f }, FrameLayout.LayoutParams(dp(42), dp(56), Gravity.CENTER))
        thumb.addView(View(this).apply { background = PlentyUi.rounded(this@ScanActivity, Color.WHITE, 6) }, FrameLayout.LayoutParams(dp(42), dp(56), Gravity.CENTER))
        thumb.addView(count, FrameLayout.LayoutParams(dp(24), dp(24), Gravity.TOP or Gravity.END))
        bottom.addView(thumb, LinearLayout.LayoutParams(dp(60), dp(68)))
        bottom.addView(View(this), LinearLayout.LayoutParams(0, 1, 1f))
        val shutter = FrameLayout(this).apply {
            background = android.graphics.drawable.GradientDrawable().apply { shape = android.graphics.drawable.GradientDrawable.OVAL; setStroke(dp(4), Color.WHITE) }
            isClickable = true
            isFocusable = true
            contentDescription = getString(R.string.s_take_photo)
            setOnClickListener { take() }
            addView(View(this@ScanActivity).apply {
                background = android.graphics.drawable.GradientDrawable().apply { shape = android.graphics.drawable.GradientDrawable.OVAL; setColor(Color.WHITE) }
            }, FrameLayout.LayoutParams(dp(62), dp(62), Gravity.CENTER))
        }
        bottom.addView(shutter, LinearLayout.LayoutParams(dp(78), dp(78)))
        bottom.addView(View(this), LinearLayout.LayoutParams(0, 1, 1f))
        bottom.addView(FrameLayout(this).apply {
            background = PlentyUi.rounded(this@ScanActivity, (on and 0x00FFFFFF) or 0x2E000000, 16)
            isClickable = true
            isFocusable = true
            contentDescription = getString(R.string.f_scan_from_photos)
            setOnClickListener { pickPhotos.launch("image/*") }
            addView(ImageView(this@ScanActivity).apply {
                setImageResource(R.drawable.f_ic_photos)
                imageTintList = android.content.res.ColorStateList.valueOf(on)
            }, FrameLayout.LayoutParams(dp(24), dp(24), Gravity.CENTER))
        }, LinearLayout.LayoutParams(dp(52), dp(52)))
        root.addView(bottom)
        setContentView(root)
        window.statusBarColor = bar
        window.navigationBarColor = bar
        updateCount()
    }

    private fun paintModes() {
        modeViews.forEach { (id, v) ->
            val on = id == ScanSession.mode
            v.setTextColor(if (on) PlentyTheme.buttonColor(this) else Color.WHITE)
            v.background = if (on) PlentyUi.rounded(this, Color.WHITE, 20) else PlentyUi.rounded(this, 0, 20).apply { setStroke(dp(1), 0x59FFFFFF) }
            ViewCompat.setStateDescription(v, if (on) getString(R.string.s_selected) else null)
        }
    }

    private fun updateCount() {
        if (!::count.isInitialized) return
        val n = ScanSession.pages.size
        count.text = n.toString()
        thumb.visibility = if (n > 0) View.VISIBLE else View.INVISIBLE
        thumb.contentDescription = resources.getQuantityString(R.plurals.s_pages, n, n) + ", " + getString(R.string.s_review)
    }

    @SuppressLint("UnsafeOptInUsageError")
    private fun startCamera() {
        val future = ProcessCameraProvider.getInstance(this)
        future.addListener({
            val provider = try {
                future.get()
            } catch (_: Exception) {
                toast(R.string.s_no_camera)
                return@addListener
            }
            val p = Preview.Builder().build().also { it.setSurfaceProvider(preview.surfaceProvider) }
            val c = ImageCapture.Builder()
                .setCaptureMode(ImageCapture.CAPTURE_MODE_MAXIMIZE_QUALITY)
                .setFlashMode(flash)
                .build()
            capture = c
            val a = ImageAnalysis.Builder()
                .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                .setOutputImageFormat(ImageAnalysis.OUTPUT_IMAGE_FORMAT_RGBA_8888)
                .build()
            a.setAnalyzer(analyser) { image ->
                try {
                    val bmp = image.toBitmap()
                    val turned = ScanImage.rotate(bmp, image.imageInfo.rotationDegrees / 90)
                    val (small, _) = ScanImage.shrink(turned, 320)
                    val q = ScanImage.findPaper(ScanImage.gray(small))
                    val w = small.width
                    val h = small.height
                    runOnUiThread { found(q, w, h) }
                } catch (_: Exception) {
                } finally {
                    image.close()
                }
            }
            try {
                provider.unbindAll()
                provider.bindToLifecycle(this, CameraSelector.DEFAULT_BACK_CAMERA, p, c, a)
            } catch (_: Exception) {
                toast(R.string.s_no_camera)
            }
        }, ContextCompat.getMainExecutor(this))
    }

    /** A page was looked for in the latest frame (corners in a [w]×[h] picture, or null). */
    private fun found(q: ScanImage.Quad?, w: Int, h: Int) {
        outline.show(q, w, h)
        if (q == null) {
            stable = 0
            lastQuad = null
            armed = true
            outline.progress(0f)
            hintFor(false)
            return
        }
        val prev = lastQuad
        val still = prev != null && close(q, prev, w, h, 0.02f)
        stable = if (still) stable + 1 else 0
        lastQuad = q
        // a different page (or the same one moved well away) can be taken again
        if (!armed && shotQuad != null && !close(q, shotQuad!!, w, h, 0.12f)) armed = true
        val auto = ScanSettings.autoCapture(this)
        outline.progress(if (auto && armed) (stable / STEADY.toFloat()).coerceAtMost(1f) else 0f)
        hintFor(true)
        if (auto && armed && stable >= STEADY && System.currentTimeMillis() - lastShot > 2500) {
            armed = false
            shotQuad = q
            take()
        }
    }

    private fun close(a: ScanImage.Quad, b: ScanImage.Quad, w: Int, h: Int, by: Float) =
        a.p.indices.all { i -> abs(a.p[i].x - b.p[i].x) < w * by && abs(a.p[i].y - b.p[i].y) < h * by }

    /** What the chip over the camera says, so you always know whether it'll take the picture itself. */
    private fun hintFor(found: Boolean) {
        val auto = ScanSettings.autoCapture(this)
        hint.text = getString(when {
            !found -> R.string.s_looking
            !auto -> R.string.s_found_tap
            armed -> R.string.s_found
            else -> R.string.s_taken_next
        })
    }

    private fun take() {
        val c = capture ?: return
        if (taking) return
        taking = true
        lastShot = System.currentTimeMillis()
        stable = 0
        val file = File(ScanSession.dir(this), "page-${System.currentTimeMillis()}.jpg")
        outline.flash()
        c.takePicture(ImageCapture.OutputFileOptions.Builder(file).build(), ContextCompat.getMainExecutor(this), object : ImageCapture.OnImageSavedCallback {
            override fun onImageSaved(output: ImageCapture.OutputFileResults) {
                ensureBackgroundThread {
                    ScanSession.add(this@ScanActivity, file, lookFor(ScanSession.mode))
                    runOnUiThread {
                        taking = false
                        updateCount()
                    }
                }
            }

            override fun onError(exception: ImageCaptureException) {
                taking = false
                toast(exception.message ?: getString(R.string.s_no_camera))
            }
        })
    }

    private fun lookFor(mode: String) = when (mode) {
        "receipt" -> ScanImage.Look.BLACK_WHITE
        "id" -> ScanImage.Look.COLOUR
        else -> ScanSettings.look(this)
    }

    private fun importPhotos(uris: List<Uri>) {
        toast(R.string.c_loading)
        ensureBackgroundThread {
            for (u in uris) {
                try {
                    val f = File(ScanSession.dir(this), "page-${System.nanoTime()}.jpg")
                    contentResolver.openInputStream(u)?.use { input -> f.outputStream().use { input.copyTo(it) } }
                    ScanSession.add(this, f, lookFor(ScanSession.mode))
                } catch (_: Exception) {
                }
            }
            runOnUiThread {
                updateCount()
                if (ScanSession.pages.isNotEmpty()) review()
            }
        }
    }

    private fun review() {
        if (ScanSession.pages.isEmpty()) return
        startActivity(Intent(this, ScanSaveActivity::class.java))
        finish()
    }

    override fun onBackPressedCompat(): Boolean {
        if (ScanSession.pages.isEmpty()) return false
        PlentyDialogs.show(this, getString(R.string.s_discard_title), getString(R.string.s_discard_body), getString(R.string.s_review), { review() },
            getString(R.string.s_discard), {
                ScanSession.clear(this)
                finish()
            })
        return true
    }

    /** The page's outline drawn over the camera. */
    private class Outline(c: Context) : View(c) {
        private var quad: ScanImage.Quad? = null
        private var srcW = 1
        private var srcH = 1
        private var flashAt = 0L
        private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeWidth = PlentyUi.dp(c, 3).toFloat(); color = 0xFF4CB277.toInt() }
        private val fill = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0x294CB277 }
        private val dot = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.WHITE }

        init {
            importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
        }

        fun show(q: ScanImage.Quad?, w: Int, h: Int) {
            quad = q
            srcW = w
            srcH = h
            invalidate()
        }

        private var done = 0f
        private val ring = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeWidth = PlentyUi.dp(c, 5).toFloat(); color = Color.WHITE; strokeCap = Paint.Cap.ROUND }

        /** How close Auto capture is to taking the picture (0 hides it): a ring that fills in the middle. */
        fun progress(f: Float) {
            if (f == done) return
            done = f
            invalidate()
        }

        fun flash() {
            flashAt = System.currentTimeMillis()
            invalidate()
        }

        override fun onDraw(canvas: Canvas) {
            if (System.currentTimeMillis() - flashAt < 150) {
                canvas.drawColor(0x66FFFFFF)
                postInvalidateDelayed(160)
            }
            val q = quad ?: return
            // the preview is fitted inside the view, keeping its shape
            val k = minOf(width.toFloat() / srcW, height.toFloat() / srcH)
            val ox = (width - srcW * k) / 2
            val oy = (height - srcH * k) / 2
            val pts = q.p.map { (ox + it.x * k) to (oy + it.y * k) }
            val path = Path().apply {
                moveTo(pts[0].first, pts[0].second)
                for (i in 1 until 4) lineTo(pts[i].first, pts[i].second)
                close()
            }
            canvas.drawPath(path, fill)
            canvas.drawPath(path, line)
            val r = PlentyUi.dp(context, 7).toFloat()
            pts.forEach { (x, y) ->
                canvas.drawCircle(x, y, r, dot)
                canvas.drawCircle(x, y, r, line)
            }
            if (done > 0f) {
                val cx = pts.map { it.first }.average().toFloat()
                val cy = pts.map { it.second }.average().toFloat()
                val rr = PlentyUi.dp(context, 26).toFloat()
                canvas.drawCircle(cx, cy, rr, Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0x6615120D })
                canvas.drawArc(cx - rr, cy - rr, cx + rr, cy + rr, -90f, 360f * done, false, ring)
            }
        }
    }
}
