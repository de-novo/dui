// What Compose answers about a drawn case, written as the facts of the measured file: colors
// as hex, the frames of the texts a composable lays out, and a button's style as Material 3
// resolves it in the case's states.
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.material3.ButtonColors
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import kotlin.math.roundToInt

private fun channel(value: Float) = (value * 255).roundToInt().coerceIn(0, 255).toString(16).padStart(2, '0')

/** A color as #rrggbb, or #rrggbbaa when it is not opaque. */
fun hex(color: Color): String {
    val rgb = "#${channel(color.red)}${channel(color.green)}${channel(color.blue)}"
    return if (color.alpha >= 1f) rgb else rgb + channel(color.alpha)
}

fun number(value: Float): Double = (value * 10000.0).roundToInt() / 10000.0

fun rect(rect: Rect): Map<String, Any> =
    mapOf("x" to number(rect.left), "y" to number(rect.top), "width" to number(rect.width), "height" to number(rect.height))

/** A shape's corner at a size, as far as its outline says: a stadium is half the height. */
fun corner(shape: Shape, size: Size): Any {
    val outline = shape.createOutline(size, LayoutDirection.Ltr, Density(1f))
    return when (outline) {
        is Outline.Rounded -> {
            val radius = outline.roundRect.topLeftCornerRadius.x
            if (radius * 2 >= size.height) "stadium" else number(radius)
        }
        is Outline.Rectangle -> 0.0
        is Outline.Generic -> "path"
    }
}

/** The corners of a shape at a size, clockwise from the top left. */
fun corners(shape: Shape, size: Size): Any = when (val outline = shape.createOutline(size, LayoutDirection.Ltr, Density(1f))) {
    is Outline.Rounded -> outline.roundRect.run { listOf(topLeftCornerRadius, topRightCornerRadius, bottomRightCornerRadius, bottomLeftCornerRadius) }.map { number(it.x) }
    is Outline.Rectangle -> 0.0
    is Outline.Generic -> "path"
}

private fun padding(values: PaddingValues): Map<String, Any> = mapOf(
    "left" to number(values.calculateLeftPadding(LayoutDirection.Ltr).value),
    "top" to number(values.calculateTopPadding().value),
    "right" to number(values.calculateRightPadding(LayoutDirection.Ltr).value),
    "bottom" to number(values.calculateBottomPadding().value),
)

fun textStyle(text: TextStyle): Map<String, Any> = mapOf(
    "fontSize" to number(text.fontSize.value),
    "lineHeight" to number(text.lineHeight.value),
    "fontWeight" to (text.fontWeight?.weight ?: 400),
    "letterSpacing" to number(text.letterSpacing.value),
)

/** The style of a Material 3 button as Compose resolves it in the case's states. */
@Composable
fun buttonStyle(states: Set<String>, colors: ButtonColors, contentPadding: PaddingValues, border: BorderStroke?): Map<String, Any> {
    val enabled = "disabled" !in states
    val text = MaterialTheme.typography.labelLarge
    val minimum = Size(ButtonDefaults.MinWidth.value, ButtonDefaults.MinHeight.value)
    val side = (border?.brush as? SolidColor)?.let { mapOf("width" to number(border.width.value), "color" to hex(it.value)) }
    return buildMap {
        put("background", hex(if (enabled) colors.containerColor else colors.disabledContainerColor))
        put("foreground", hex(if (enabled) colors.contentColor else colors.disabledContentColor))
        put("padding", padding(contentPadding))
        put("minimumSize", mapOf("width" to number(minimum.width), "height" to number(minimum.height)))
        put("corner", corner(ButtonDefaults.shape, minimum))
        side?.let { put("side", it) }
        put("text", textStyle(text))
    }
}
