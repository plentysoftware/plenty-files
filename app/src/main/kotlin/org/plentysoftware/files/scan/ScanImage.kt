package org.plentysoftware.files.scan

import android.graphics.Bitmap
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/**
 * The scanner's picture work, done on the phone (from Restock's receipt scanner, which works well on crumpled
 * receipts and packaging): find the page in the photo, straighten it (a perspective fix), and clean it up into
 * colour, grey or crisp black and white. Nothing is sent anywhere.
 *
 * Two ways of finding the page: the brightest large shape (paper on a darker table, Restock's way), and, when
 * that can't tell the page from what's under it (a white page on a white desk), its edges.
 */
object ScanImage {
    data class Pt(val x: Float, val y: Float)

    /** Top-left, top-right, bottom-right, bottom-left. */
    class Quad(val p: List<Pt>) {
        fun scaled(k: Float) = Quad(p.map { Pt(it.x * k, it.y * k) })
        fun scaled(kx: Float, ky: Float) = Quad(p.map { Pt(it.x * kx, it.y * ky) })
    }

    class Gray(val w: Int, val h: Int, val v: IntArray)

    fun gray(pixels: IntArray, w: Int, h: Int): Gray {
        val g = IntArray(w * h)
        for (i in g.indices) {
            val c = pixels[i]
            g[i] = (((c shr 16) and 0xFF) * 299 + ((c shr 8) and 0xFF) * 587 + (c and 0xFF) * 114) / 1000
        }
        return Gray(w, h, g)
    }

    fun gray(b: Bitmap): Gray {
        val px = IntArray(b.width * b.height)
        b.getPixels(px, 0, b.width, 0, 0, b.width, b.height)
        return gray(px, b.width, b.height)
    }

    /** Otsu's threshold: the grey level that best splits the picture into dark and light. */
    fun otsu(g: IntArray): Int {
        val hist = IntArray(256)
        for (v in g) hist[v.coerceIn(0, 255)]++
        val total = g.size
        var sum = 0.0
        for (i in 0 until 256) sum += i * hist[i].toDouble()
        var sumB = 0.0
        var wB = 0
        var best = 0.0
        var at = 127
        for (t in 0 until 256) {
            wB += hist[t]
            if (wB == 0) continue
            val wF = total - wB
            if (wF == 0) break
            sumB += t * hist[t].toDouble()
            val mB = sumB / wB
            val mF = (sum - sumB) / wF
            val between = wB.toDouble() * wF * (mB - mF) * (mB - mF)
            if (between > best) {
                best = between
                at = t
            }
        }
        return at
    }

    /** The whole picture, slightly inside the edges (when no page can be found). */
    fun fullQuad(w: Int, h: Int, inset: Float = 0.04f): Quad {
        val dx = w * inset
        val dy = h * inset
        return Quad(listOf(Pt(dx, dy), Pt(w - dx, dy), Pt(w - dx, h - dy), Pt(dx, h - dy)))
    }

    /** Finds the page in a small picture (about 400 px on the long side); corners in its pixels, or null. */
    fun findPaper(g: Gray): Quad? {
        brightShape(g)?.let { return it }
        return edgeShape(g)
    }

    private fun brightShape(g: Gray): Quad? {
        val (w, h) = g.w to g.h
        val t = otsu(g.v)
        val mask = BooleanArray(w * h)
        var count = 0
        for (i in mask.indices) if (g.v[i] > t) {
            mask[i] = true
            count++
        }
        if (count < w * h * 0.05 || count > w * h * 0.9) return null
        return largestShapeCorners(mask, w, h)
    }

    /**
     * For a page as light as what's under it: the page's outline shows up as edges. Edges are thickened a little,
     * everything reachable from the picture's border without crossing one is "outside", and the biggest region
     * left inside is the page.
     */
    private fun edgeShape(g: Gray): Quad? {
        val (w, h) = g.w to g.h
        val mag = IntArray(w * h)
        for (y in 1 until h - 1) for (x in 1 until w - 1) {
            val i = y * w + x
            val gx = -g.v[i - w - 1] - 2 * g.v[i - 1] - g.v[i + w - 1] + g.v[i - w + 1] + 2 * g.v[i + 1] + g.v[i + w + 1]
            val gy = -g.v[i - w - 1] - 2 * g.v[i - w] - g.v[i - w + 1] + g.v[i + w - 1] + 2 * g.v[i + w] + g.v[i + w + 1]
            mag[i] = abs(gx) + abs(gy)
        }
        val sorted = mag.copyOf().also { it.sort() }
        val cut = max(40, sorted[(sorted.size * 0.85).toInt()])
        val edge = BooleanArray(w * h)
        for (i in mag.indices) if (mag[i] >= cut) {
            val x = i % w
            val y = i / w
            for (dy in -1..1) for (dx in -1..1) {
                val nx = x + dx
                val ny = y + dy
                if (nx in 0 until w && ny in 0 until h) edge[ny * w + nx] = true
            }
        }
        // flood the outside from the border
        val outside = BooleanArray(w * h)
        val stack = IntArray(w * h)
        var top = 0
        fun push(i: Int) {
            if (!edge[i] && !outside[i]) {
                outside[i] = true
                stack[top++] = i
            }
        }
        for (x in 0 until w) {
            push(x)
            push((h - 1) * w + x)
        }
        for (y in 0 until h) {
            push(y * w)
            push(y * w + w - 1)
        }
        while (top > 0) {
            val p = stack[--top]
            val x = p % w
            val y = p / w
            if (x > 0) push(p - 1)
            if (x < w - 1) push(p + 1)
            if (y > 0) push(p - w)
            if (y < h - 1) push(p + w)
        }
        val inside = BooleanArray(w * h) { !outside[it] }
        val quad = largestShapeCorners(inside, w, h) ?: return null
        // the page should be a good part of the picture, but not all of it
        val area = polygonArea(quad)
        if (area < w * h * 0.12 || area > w * h * 0.98) return null
        return quad
    }

    private fun polygonArea(q: Quad): Float {
        var a = 0f
        for (i in 0 until 4) {
            val p = q.p[i]
            val n = q.p[(i + 1) % 4]
            a += p.x * n.y - n.x * p.y
        }
        return abs(a) / 2
    }

    /** The biggest connected region in [mask], and its four corners (the points furthest towards each corner). */
    private fun largestShapeCorners(mask: BooleanArray, w: Int, h: Int): Quad? {
        val label = IntArray(w * h)
        val stack = IntArray(w * h)
        var bestLabel = 0
        var bestSize = 0
        var next = 0
        for (start in mask.indices) {
            if (!mask[start] || label[start] != 0) continue
            next++
            var top = 0
            stack[top++] = start
            label[start] = next
            var size = 0
            while (top > 0) {
                val p = stack[--top]
                size++
                val x = p % w
                val y = p / w
                if (x > 0 && mask[p - 1] && label[p - 1] == 0) { label[p - 1] = next; stack[top++] = p - 1 }
                if (x < w - 1 && mask[p + 1] && label[p + 1] == 0) { label[p + 1] = next; stack[top++] = p + 1 }
                if (y > 0 && mask[p - w] && label[p - w] == 0) { label[p - w] = next; stack[top++] = p - w }
                if (y < h - 1 && mask[p + w] && label[p + w] == 0) { label[p + w] = next; stack[top++] = p + w }
            }
            if (size > bestSize) {
                bestSize = size
                bestLabel = next
            }
        }
        if (bestSize < w * h * 0.04) return null
        var tl = Triple(0, 0, Int.MAX_VALUE)
        var br = Triple(0, 0, Int.MIN_VALUE)
        var tr = Triple(0, 0, Int.MIN_VALUE)
        var bl = Triple(0, 0, Int.MIN_VALUE)
        for (p in label.indices) {
            if (label[p] != bestLabel) continue
            val x = p % w
            val y = p / w
            if (x + y < tl.third) tl = Triple(x, y, x + y)
            if (x + y > br.third) br = Triple(x, y, x + y)
            if (x - y > tr.third) tr = Triple(x, y, x - y)
            if (y - x > bl.third) bl = Triple(x, y, y - x)
        }
        val q = Quad(listOf(tl, tr, br, bl).map { Pt(it.first + 0.5f, it.second + 0.5f) })
        if (min(dist(q.p[0], q.p[1]), dist(q.p[1], q.p[2])) < min(w, h) * 0.12f) return null
        return q
    }

    fun dist(a: Pt, b: Pt) = hypot(a.x - b.x, a.y - b.y)

    /** The 3×3 matrix taking the unit square's corners to a quad. */
    private fun squareToQuad(q: Quad): DoubleArray {
        val (p0, p1, p2, p3) = q.p
        val dx1 = (p1.x - p2.x).toDouble()
        val dx2 = (p3.x - p2.x).toDouble()
        val dy1 = (p1.y - p2.y).toDouble()
        val dy2 = (p3.y - p2.y).toDouble()
        val sx = (p0.x - p1.x + p2.x - p3.x).toDouble()
        val sy = (p0.y - p1.y + p2.y - p3.y).toDouble()
        val den = dx1 * dy2 - dx2 * dy1
        val g = if (den != 0.0) (sx * dy2 - dx2 * sy) / den else 0.0
        val hh = if (den != 0.0) (dx1 * sy - sx * dy1) / den else 0.0
        return doubleArrayOf(
            p1.x - p0.x + g * p1.x, p3.x - p0.x + hh * p3.x, p0.x.toDouble(),
            p1.y - p0.y + g * p1.y, p3.y - p0.y + hh * p3.y, p0.y.toDouble(),
            g, hh, 1.0,
        )
    }

    /** The straightened page's size: its real proportions, at most [maxSide] px. */
    fun outputSize(q: Quad, maxSide: Int = 2600): Pair<Int, Int> {
        val wide = max(dist(q.p[0], q.p[1]), dist(q.p[3], q.p[2]))
        val tall = max(dist(q.p[0], q.p[3]), dist(q.p[1], q.p[2]))
        val k = min(1f, maxSide / max(wide, tall))
        return max(1, (wide * k).roundToInt()) to max(1, (tall * k).roundToInt())
    }

    /** Straightens the part of [src] inside [q] into a flat picture. */
    fun warp(src: Bitmap, q: Quad, maxSide: Int = 2600): Bitmap {
        val (W, H) = outputSize(q, maxSide)
        val sw = src.width
        val sh = src.height
        val d = IntArray(sw * sh)
        src.getPixels(d, 0, sw, 0, 0, sw, sh)
        val m = squareToQuad(q)
        val out = IntArray(W * H)
        for (y in 0 until H) {
            val v = (y + 0.5) / H
            for (x in 0 until W) {
                val u = (x + 0.5) / W
                val z = m[6] * u + m[7] * v + 1
                val fx = ((m[0] * u + m[1] * v + m[2]) / z - 0.5).coerceIn(0.0, sw - 1.001)
                val fy = ((m[3] * u + m[4] * v + m[5]) / z - 0.5).coerceIn(0.0, sh - 1.001)
                val x0 = fx.toInt()
                val y0 = fy.toInt()
                val ax = fx - x0
                val ay = fy - y0
                val i00 = y0 * sw + x0
                val c00 = d[i00]
                val c10 = d[min(i00 + 1, d.size - 1)]
                val c01 = d[min(i00 + sw, d.size - 1)]
                val c11 = d[min(i00 + sw + 1, d.size - 1)]
                var px = 0xFF shl 24
                for (shift in intArrayOf(16, 8, 0)) {
                    val a = (c00 shr shift) and 0xFF
                    val b = (c10 shr shift) and 0xFF
                    val c = (c01 shr shift) and 0xFF
                    val e = (c11 shr shift) and 0xFF
                    val topV = a + (b - a) * ax
                    val bot = c + (e - c) * ax
                    px = px or (((topV + (bot - topV) * ay).toInt().coerceIn(0, 255)) shl shift)
                }
                out[y * W + x] = px
            }
        }
        return Bitmap.createBitmap(out, W, H, Bitmap.Config.ARGB_8888)
    }

    enum class Look { AUTO, COLOUR, GREY, BLACK_WHITE }

    /** Crisp black and white, like a photocopy: each pixel compared with the brightness around it. */
    fun blackAndWhite(src: Bitmap, strength: Int = 12): Bitmap {
        val w = src.width
        val h = src.height
        val g = gray(src).v
        val sum = LongArray((w + 1) * (h + 1))
        for (y in 0 until h) {
            var row = 0L
            for (x in 0 until w) {
                row += g[y * w + x]
                sum[(y + 1) * (w + 1) + x + 1] = sum[y * (w + 1) + x + 1] + row
            }
        }
        val r = max(8, (min(w, h) / 40f).roundToInt())
        val out = IntArray(w * h)
        for (y in 0 until h) {
            val y0 = max(0, y - r)
            val y1 = min(h, y + r + 1)
            for (x in 0 until w) {
                val x0 = max(0, x - r)
                val x1 = min(w, x + r + 1)
                val area = (x1 - x0) * (y1 - y0)
                val s = sum[y1 * (w + 1) + x1] - sum[y0 * (w + 1) + x1] - sum[y1 * (w + 1) + x0] + sum[y0 * (w + 1) + x0]
                val v = if (g[y * w + x] < s.toDouble() / area - strength) 0 else 255
                out[y * w + x] = (0xFF shl 24) or (v shl 16) or (v shl 8) or v
            }
        }
        return Bitmap.createBitmap(out, w, h, Bitmap.Config.ARGB_8888)
    }

    fun greyscale(src: Bitmap): Bitmap {
        val g = gray(src)
        val out = IntArray(g.v.size) { val v = g.v[it]; (0xFF shl 24) or (v shl 16) or (v shl 8) or v }
        return Bitmap.createBitmap(out, src.width, src.height, Bitmap.Config.ARGB_8888)
    }

    /** Colour, with the paper's tint and shadows evened out so white looks white. */
    fun brighten(src: Bitmap): Bitmap {
        val w = src.width
        val h = src.height
        val px = IntArray(w * h)
        src.getPixels(px, 0, w, 0, 0, w, h)
        // the paper's colour: the bright end of each channel
        fun level(shift: Int): Int {
            val hist = IntArray(256)
            for (c in px) hist[(c shr shift) and 0xFF]++
            var acc = 0
            for (v in 255 downTo 0) {
                acc += hist[v]
                if (acc > px.size * 0.05) return max(v, 64)
            }
            return 255
        }
        val lr = level(16)
        val lg = level(8)
        val lb = level(0)
        for (i in px.indices) {
            val c = px[i]
            val r = (((c shr 16) and 0xFF) * 255 / lr).coerceAtMost(255)
            val g = (((c shr 8) and 0xFF) * 255 / lg).coerceAtMost(255)
            val b = ((c and 0xFF) * 255 / lb).coerceAtMost(255)
            px[i] = (0xFF shl 24) or (r shl 16) or (g shl 8) or b
        }
        return Bitmap.createBitmap(px, w, h, Bitmap.Config.ARGB_8888)
    }

    /** Auto: black and white for pages that are mostly text, cleaned-up colour for anything with colour in it. */
    fun auto(src: Bitmap): Bitmap {
        val small = Bitmap.createScaledBitmap(src, max(1, src.width / 8), max(1, src.height / 8), true)
        val px = IntArray(small.width * small.height)
        small.getPixels(px, 0, small.width, 0, 0, small.width, small.height)
        var coloured = 0
        for (c in px) {
            val r = (c shr 16) and 0xFF
            val g = (c shr 8) and 0xFF
            val b = c and 0xFF
            if (max(r, max(g, b)) - min(r, min(g, b)) > 48) coloured++
        }
        return if (coloured > px.size * 0.04) brighten(src) else blackAndWhite(src)
    }

    fun apply(src: Bitmap, look: Look): Bitmap = when (look) {
        Look.AUTO -> auto(src)
        Look.COLOUR -> brighten(src)
        Look.GREY -> greyscale(src)
        Look.BLACK_WHITE -> blackAndWhite(src)
    }

    fun rotate(src: Bitmap, quarterTurns: Int): Bitmap {
        val t = ((quarterTurns % 4) + 4) % 4
        if (t == 0) return src
        val m = android.graphics.Matrix().apply { postRotate(90f * t) }
        return Bitmap.createBitmap(src, 0, 0, src.width, src.height, m, true)
    }

    /** A small copy for finding the page (long side about [max] px), and how much smaller it is. */
    fun shrink(src: Bitmap, max: Int = 400): Pair<Bitmap, Float> {
        val k = min(1f, max.toFloat() / max(src.width, src.height))
        if (k >= 1f) return src to 1f
        return Bitmap.createScaledBitmap(src, max(1, (src.width * k).roundToInt()), max(1, (src.height * k).roundToInt()), false) to k
    }

    /** Finds the page in a full-size photo; the corners are in the photo's pixels. */
    fun detect(photo: Bitmap): Quad {
        val (small, k) = shrink(photo)
        val q = findPaper(gray(small)) ?: return fullQuad(photo.width, photo.height)
        // pull the corners a touch inwards so no table edge shows
        val cx = q.p.map { it.x }.average().toFloat()
        val cy = q.p.map { it.y }.average().toFloat()
        val pulled = Quad(q.p.map { Pt(it.x + (cx - it.x) * 0.01f, it.y + (cy - it.y) * 0.01f) })
        return pulled.scaled(1f / k)
    }
}
