package dev.cellweft.ui

import android.graphics.Paint
import android.graphics.Rect
import android.graphics.Typeface
import android.os.LocaleList
import kotlin.math.round

// One profile per resolved text size and locale. Every drawing plane gets
// its own mutable Paint so that horizontal fitting cannot affect the probes.
internal class GridFont(val size: Float, locales: LocaleList) {
    private val template = Paint(Paint.ANTI_ALIAS_FLAG or Paint.SUBPIXEL_TEXT_FLAG).apply {
        typeface = Typeface.MONOSPACE
        if (!locales.isEmpty) textLocales = locales
        textSize = size
        textAlign = Paint.Align.CENTER
        strokeCap = Paint.Cap.SQUARE
    }
    private val base = -(template.ascent() + template.descent()) / 2
    private val regular = shift(template)
    private val strong = shift(Paint(template).apply { isFakeBoldText = true })

    fun newPaint() = Paint(template)

    fun baseline(text: String, bold: Boolean): Float {
        if (text.isEmpty()) return base
        when (text.codePointAt(0)) {
            in 0x2e80..0x2fdf, in 0x3000..0x303f, in 0x31c0..0x31ef, in 0x3400..0x4dbf,
            in 0x4e00..0x9fff, in 0xf900..0xfaff, in 0xfe10..0xfe19, in 0xfe30..0xfe6f,
            in 0xff01..0xff60, in 0x20000..0x2fa1f, in 0x30000..0x3347f ->
                if ('\ufe0f' !in text) return base + if (bold) strong else regular
        }
        return base
    }

    private fun shift(paint: Paint): Float {
        if (!paint.hasGlyph("国") || !paint.hasGlyph("中")) return 0f
        val ink = Rect()
        fun center(sample: String): Float {
            paint.getTextBounds(sample, 0, sample.length, ink)
            return if (ink.isEmpty) Float.NaN else ink.exactCenterY()
        }
        val dy = center("H08") - center("国中")
        return if (dy.isFinite()) round(dy).coerceIn(-size / 4, size / 4) else 0f
    }
}
