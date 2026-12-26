// Opt-in Compose controls for independently varying the lengths in TextCases.kt.
package dui.host

import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import java.io.File

internal enum class ControlFace {
    Device, Fixture;

    val extra: Piece get() = when (this) {
        Device -> emptyMap()
        Fixture -> mapOf("family" to "Droid Sans Fallback")
    }

    fun facts(size: Int, line: Int) = styled(size, line).drop(if (this == Fixture) 1 else 0)

    fun text(size: Int, line: Int) = when (this) {
        Device -> style(size, line)
        Fixture -> style(size, line).copy(fontFamily = fixture)
    }

    companion object {
        private val fixture by lazy { FontFamily(Font(File(System.getProperty("dui.controlFont")))) }
    }
}

private fun lengths(face: ControlFace): List<StyleCase> {
    // Initialize the catalog in its normal order and reuse both retained originals.
    val catalog = styleCases.associateBy { it.name }
    val tag = if (face == ControlFace.Device) "" else "fixture_"
    val base = Spread(3, 2, 3, 2)
    fun box(key: String, spread: Spread) = behind(tag + key, spread, corner = 4, border = 2, face = face)
    return buildList {
        add(if (tag.isEmpty()) catalog.getValue("bullets_default") else bullets(tag + "default", 0.25, 0.25, face))
        add(bullets(tag + "gap", 0.25, 0.5, face))
        add(bullets(tag + "size", 0.5, 0.25, face))
        add(bullets(tag + "zero_gap", 0.25, 0.0, face))
        add(bullets(tag + "zero_size", 0.0, 0.25, face))
        add(if (tag.isEmpty()) catalog.getValue("text_background_border") else box("border", base))
        for ((variant, value) in listOf("zero" to 0, "more" to 7)) {
            add(box(variant + "_start", base.copy(left = value)))
            add(box(variant + "_top", base.copy(top = value)))
            add(box(variant + "_end", base.copy(right = value)))
            add(box(variant + "_bottom", base.copy(bottom = value)))
        }
    }
}

// Additional independent controls. The first pair gives diameters of 6 and
// 12 dp. A single marked word keeps the four sides clear of adjacent lines.
private fun extraLengths(): List<StyleCase> {
    val base = Spread(3, 2, 3, 2)
    fun word(key: String, spread: Spread) = behind(
        "word_$key", spread, corner = 4, border = 2,
        face = ControlFace.Fixture, size = 20, height = 26, marked = "ink",
    )
    return buildList {
        add(bullets("six", 0.3, 0.25))
        add(bullets("twelve", 0.6, 0.25))
        add(word("border", base))
        for ((variant, value) in listOf("zero" to 0, "more" to 5)) {
            add(word(variant + "_start", base.copy(left = value)))
            add(word(variant + "_top", base.copy(top = value)))
            add(word(variant + "_end", base.copy(right = value)))
            add(word(variant + "_bottom", base.copy(bottom = value)))
        }
    }
}

object LengthCases {
    @JvmStatic
    fun all(): List<Any> = (ControlFace.entries.flatMap(::lengths) + extraLengths()).map { case ->
        Spec("style", case.source) { context, _ -> composed(context, case.build) }
            .variant(case.name)
            .tree(case.tree)
    }
}
