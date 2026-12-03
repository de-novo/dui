package sh.dui.render

import android.graphics.Paint
import android.graphics.Typeface
import android.os.Build
import android.text.Layout
import android.text.StaticLayout
import android.text.TextPaint
import kotlin.math.max
import kotlin.math.roundToInt

data class AndroidRunMeasure(
    val width: Double,
    val ascent: Double,
    val descent: Double,
    val normalLineHeight: Double,
    val missingGlyphs: Int,
)

data class AndroidLayoutMeasure(
    val width: Double,
    val height: Double,
    val ascent: Double,
    val missingGlyphs: Int,
)

/** Shared Android font resolution, shaping and measurement used by the JSON-lines
 * measurer and by text-fragment painting. The implementation intentionally uses
 * android.text/android.graphics rather than Compose's layout objects so painting can
 * consume shared-layout coordinates without a second line-layout decision. */
object AndroidTextMeasure {
    private const val WideMeasureWidth = 1_000_000

    fun familyNames(stack: String): List<String> = stack.split(',').map { part ->
        part.trim().trim('"', '\'').trim()
    }.filter { it.isNotEmpty() }

    private fun unweightedTypeface(name: String?): Typeface = when (name?.lowercase()) {
        null, "", "system-ui", "ui-sans-serif", "sans-serif", "-apple-system", "blinkmacsystemfont", "segoe ui" -> Typeface.DEFAULT
        "serif" -> Typeface.SERIF
        "monospace", "ui-monospace" -> Typeface.MONOSPACE
        "sans" -> Typeface.SANS_SERIF
        else -> Typeface.create(name, Typeface.NORMAL)
    }

    fun typeface(family: String, weight: Double, italic: Boolean): Typeface {
        var base: Typeface? = null
        for (name in familyNames(family)) {
            val candidate = unweightedTypeface(name)
            val lower = name.lowercase()
            val generic = lower in setOf(
                "system-ui", "ui-sans-serif", "sans-serif", "-apple-system", "blinkmacsystemfont",
                "segoe ui", "serif", "monospace", "ui-monospace", "sans",
            )
            if (generic || candidate != Typeface.DEFAULT || base == null) {
                base = candidate
                if (generic || candidate != Typeface.DEFAULT) break
            }
        }
        val input = base ?: Typeface.DEFAULT
        val roundedWeight = weight.roundToInt().coerceIn(1, 1000)
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            Typeface.create(input, roundedWeight, italic)
        } else {
            val style = when {
                roundedWeight >= 600 && italic -> Typeface.BOLD_ITALIC
                roundedWeight >= 600 -> Typeface.BOLD
                italic -> Typeface.ITALIC
                else -> Typeface.NORMAL
            }
            Typeface.create(input, style)
        }
    }

    fun paint(
        family: String,
        size: Double,
        weight: Double,
        italic: Boolean,
        letterSpacing: Double,
    ): TextPaint = TextPaint(Paint.ANTI_ALIAS_FLAG or Paint.SUBPIXEL_TEXT_FLAG).apply {
        typeface = typeface(family, weight, italic)
        textSize = size.toFloat()
        if (size != 0.0) this.letterSpacing = (letterSpacing / size).toFloat()
    }

    private fun staticLayout(text: String, paint: TextPaint, width: Int): StaticLayout =
        StaticLayout.Builder.obtain(text, 0, text.length, paint, width)
            .setAlignment(Layout.Alignment.ALIGN_NORMAL)
            .setIncludePad(false)
            .setLineSpacing(0f, 1f)
            .setHyphenationFrequency(Layout.HYPHENATION_FREQUENCY_NONE)
            .build()

    fun missingGlyphCount(text: String, paint: Paint): Int {
        var missing = 0
        var index = 0
        while (index < text.length) {
            val codePoint = text.codePointAt(index)
            if (!Character.isWhitespace(codePoint) && codePoint != 0x200d && codePoint != 0xfe0f) {
                val glyphText = String(Character.toChars(codePoint))
                if (!paint.hasGlyph(glyphText)) missing += 1
            }
            index += Character.charCount(codePoint)
        }
        return missing
    }

    fun measureRun(
        text: String,
        family: String,
        size: Double,
        weight: Double,
        italic: Boolean,
        letterSpacing: Double,
    ): AndroidRunMeasure {
        if (text.isEmpty() || size <= 0.0) return AndroidRunMeasure(0.0, 0.0, 0.0, 0.0, 0)
        val paint = paint(family, size, weight, italic, letterSpacing)
        val layout = staticLayout(text, paint, WideMeasureWidth)
        var width = 0f
        for (line in 0 until layout.lineCount) width = max(width, layout.getLineWidth(line))
        val ascent = if (layout.lineCount > 0) -layout.getLineAscent(0).toDouble() else 0.0
        val descent = if (layout.lineCount > 0) layout.getLineDescent(0).toDouble() else 0.0
        val normalHeight = if (layout.lineCount > 0) {
            val lineHeight = layout.height.toDouble() / layout.lineCount.toDouble()
            lineHeight
        } else {
            max(size * 1.2, size)
        }
        return AndroidRunMeasure(
            width = width.toDouble(),
            ascent = ascent,
            descent = descent,
            normalLineHeight = max(normalHeight, size),
            missingGlyphs = missingGlyphCount(text, paint),
        )
    }

    private fun normalizedText(text: String, whiteSpace: String): String {
        if (whiteSpace.startsWith("pre")) return text
        val output = StringBuilder()
        var pendingSpace = false
        for (character in text) {
            if (character.isWhitespace()) {
                pendingSpace = true
            } else {
                if (pendingSpace && output.isNotEmpty()) output.append(' ')
                pendingSpace = false
                output.append(character)
            }
        }
        if (pendingSpace && output.isNotEmpty()) output.append(' ')
        if (text.firstOrNull()?.isWhitespace() == true && !output.startsWith(" ")) output.insert(0, ' ')
        return output.toString()
    }

    /** Measure the JSON-lines contract used by `dui layout-boxes`. Wrapping and
     * line-height composition mirror the shared harness; every font and shaping
     * decision is delegated to Android's text stack. */
    fun measureLayoutText(
        input: String,
        family: String,
        size: Double,
        weight: Double,
        italic: Boolean,
        letterSpacing: Double,
        explicitLineHeight: Double?,
        whiteSpace: String,
        availableWidth: Double?,
    ): AndroidLayoutMeasure {
        if (input.isEmpty() || size <= 0.0) return AndroidLayoutMeasure(0.0, 0.0, 0.0, 0)
        fun shaped(text: String) = measureRun(text, family, size, weight, italic, letterSpacing)
        fun lineHeight(measure: AndroidRunMeasure): Double {
            if (explicitLineHeight == null) {
                return if (measure.normalLineHeight > 0.0) measure.normalLineHeight else max(size * 1.2, size)
            }
            return max(explicitLineHeight, size)
        }

        val preserve = whiteSpace.startsWith("pre")
        val nowrap = whiteSpace == "nowrap" || whiteSpace == "pre"
        val normalized = normalizedText(input, whiteSpace)
        var missingGlyphs = 0

        if (nowrap || availableWidth == null) {
            if (preserve && normalized.contains('\n')) {
                var maxWidth = 0.0
                var ascent = 0.0
                var height = 0.0
                for (line in normalized.split('\n')) {
                    val measure = shaped(line)
                    maxWidth = max(maxWidth, measure.width)
                    ascent = max(ascent, measure.ascent)
                    height += lineHeight(measure)
                    missingGlyphs += measure.missingGlyphs
                }
                return AndroidLayoutMeasure(maxWidth, height, ascent, missingGlyphs)
            }
            val measure = shaped(normalized)
            return AndroidLayoutMeasure(measure.width, lineHeight(measure), measure.ascent, measure.missingGlyphs)
        }

        val limit = availableWidth
        val lines = mutableListOf<String>()
        for (hardLine in normalized.split('\n')) {
            var current = ""
            for (word in hardLine.split(' ').filter { it.isNotEmpty() }) {
                val candidate = if (current.isEmpty()) word else "$current $word"
                val width = shaped(candidate).width
                if (current.isNotEmpty() && width > limit) {
                    lines.add(current)
                    current = word
                } else {
                    current = candidate
                }
            }
            lines.add(current)
        }
        var maxWidth = 0.0
        var ascent = size * 0.8
        var height = 0.0
        for (line in lines) {
            val measure = shaped(line)
            maxWidth = max(maxWidth, measure.width)
            ascent = measure.ascent
            height += lineHeight(measure)
            missingGlyphs += measure.missingGlyphs
        }
        return AndroidLayoutMeasure(maxWidth, height, ascent, missingGlyphs)
    }
}
