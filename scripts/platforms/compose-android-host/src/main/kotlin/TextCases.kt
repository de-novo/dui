// Bullets of a list, and the box that is painted behind a part of a text.
package dui.host

import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.BackgroundAnnotation
import androidx.compose.ui.text.Bullet
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp

private fun em(value: Number) = mapOf("value" to value, "unit" to "em")

internal fun bullets(name: String, size: Double, gap: Double, face: ControlFace = ControlFace.Device) = StyleCase(
    "bullets_$name",
    "withBulletList(bullet = Bullet(RoundedCornerShape(50), width = $size.em, height = $size.em, padding = $gap.em))",
    element(
        "Text",
        face.facts(20, 26),
        listOf("First", "Second").map { text ->
            element(
                "Paragraph",
                listOf(
                    fact(
                        "ui.text.AnnotatedString.Builder.withBulletList",
                        mapOf(
                            "bullet.shape" to given(mapOf("shape" to "RoundedCornerShape", "corners" to 50)),
                            "bullet.width" to em(size), "bullet.height" to em(size), "bullet.padding" to em(gap),
                        ),
                    ),
                ),
                text = text,
            )
        },
        more = face.extra,
    ),
) {
    val bullet = Bullet(RoundedCornerShape(50), size.em, size.em, gap.em)
    BasicText(
        buildAnnotatedString {
            withBulletList(bullet = bullet) {
                withBulletListItem { append("First") }
                withBulletListItem { append("Second") }
            }
        },
        style = face.text(20, 26),
    )
}

private const val BEFORE = "The "
private const val MARKED = "marked words go on to another line"

internal data class Spread(val left: Int, val top: Int, val right: Int, val bottom: Int)

/** Words with a box behind them that spreads, joins its lines or has round corners and a border. */
internal fun behind(
    name: String,
    spread: Spread,
    merged: Boolean = false,
    corner: Int = 0,
    border: Int = 0,
    face: ControlFace = ControlFace.Device,
    size: Int = 16,
    height: Int = 28,
    marked: String = MARKED,
) = StyleCase(
    "text_background_$name",
    "BackgroundAnnotation(spread = SpreadValues(${spread.left}.dp, ${spread.top}.dp, ${spread.right}.dp, ${spread.bottom}.dp), mergeLines = $merged, cornerRadius = $corner.dp)",
    roomy(
        element(
            "Text",
            face.facts(size, height) + width(150),
            listOf(
                element("Span", emptyList(), text = BEFORE),
                element("Span", annotation(spread, merged, corner, border), text = marked),
            ),
            more = face.extra,
        ),
    ),
) {
    val line: Dp = border.dp
    val annotation = BackgroundAnnotation(
        sand,
        cornerRadius = corner.dp,
        spread = BackgroundAnnotation.SpreadValues(spread.left.dp, spread.top.dp, spread.right.dp, spread.bottom.dp),
        mergeLines = merged,
        border = if (border > 0) BackgroundAnnotation.Border(line, red) else null,
    )
    BasicText(
        buildAnnotatedString {
            append(BEFORE + marked)
            addDrawAnnotation(annotation, BEFORE.length, BEFORE.length + marked.length)
        },
        Modifier.padding(ROOM.dp).width(150.dp),
        face.text(size, height),
    )
}

private fun annotation(spread: Spread, merged: Boolean, corner: Int, border: Int) = listOf(
    fact("ui.text.BackgroundAnnotation.color", bytes(sand)),
    fact("ui.text.BackgroundAnnotation.cornerRadius", corner, "dp"),
    fact("ui.text.BackgroundAnnotation.spread", mapOf("left" to dp(spread.left), "top" to dp(spread.top), "right" to dp(spread.right), "bottom" to dp(spread.bottom))),
    fact("ui.text.BackgroundAnnotation.mergeLines", merged),
) + if (border == 0) emptyList() else listOf(
    fact("ui.text.BackgroundAnnotation.Border.width", border, "dp"),
    fact("ui.text.BackgroundAnnotation.Border.color", bytes(red)),
)

val textCases = listOf(
    bullets("default", 0.25, 0.25),
    bullets("large", 0.5, 0.75),
    behind("plain", Spread(0, 0, 0, 0)),
    behind("spread", Spread(4, 3, 7, 1)),
    behind("merged", Spread(4, 2, 4, 2), merged = true),
    behind("round", Spread(4, 2, 4, 2), corner = 6),
    behind("round_merged", Spread(4, 2, 4, 2), merged = true, corner = 6),
    behind("border", Spread(3, 2, 3, 2), corner = 4, border = 2),
)
