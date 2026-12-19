package sh.dui.render

import androidx.compose.ui.graphics.Color
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

data class RenderEnvironment(
    val viewportWidth: Float,
    val viewportHeight: Float,
    val fontScale: Float = 1f,
    val colorScheme: String = "light",
    val colorSchemeUnproven: Boolean = false,
    val interaction: String? = null,
    val motionTimeMs: Float = 0f,
    val gestureProgress: Float = 0f,
    val scrollProgress: Float = 0f,
)

data class RenderIssue(val property: String, val text: String, val reason: String, val unrenderable: Boolean = false) {
    val detail: String get() = "${if (unrenderable) "unrenderable" else "unresolved"}: $property: $text - $reason"
}

data class ResolvedStyle(
    val values: MutableMap<String, StyleValue> = mutableMapOf(),
    val issues: MutableList<RenderIssue> = mutableListOf(),
    val declared: MutableSet<String> = mutableSetOf(),
) {
    fun keyword(property: String, fallback: String): String = (values[property] as? StyleValue.KeywordVal)?.value ?: fallback
    fun optionalKeyword(property: String): String? = (values[property] as? StyleValue.KeywordVal)?.value
    fun number(property: String, fallback: Float): Float = (values[property] as? StyleValue.NumberVal)?.value ?: fallback
    fun color(property: String): Color? = (values[property] as? StyleValue.ColorVal)?.value?.let(::duiColor)
    fun has(property: String) = values.containsKey(property)
    fun copyValuesOnly(): ResolvedStyle = ResolvedStyle(values.toMutableMap(), mutableListOf(), declared.toMutableSet())
}

enum class LengthAxis { Horizontal, Vertical, Font }

fun duiColor(value: String): Color? {
    if (!value.startsWith("#")) return null
    val digits = value.substring(1)
    val int = digits.toLongOrNull(16) ?: return null
    return when (digits.length) {
        6 -> Color(
            red = ((int shr 16) and 0xff).toFloat() / 255f,
            green = ((int shr 8) and 0xff).toFloat() / 255f,
            blue = (int and 0xff).toFloat() / 255f,
            alpha = 1f,
        )
        8 -> Color(
            red = ((int shr 24) and 0xff).toFloat() / 255f,
            green = ((int shr 16) and 0xff).toFloat() / 255f,
            blue = ((int shr 8) and 0xff).toFloat() / 255f,
            alpha = (int and 0xff).toFloat() / 255f,
        )
        else -> null
    }
}

class StyleResolver(
    private val tokens: Map<String, DesignToken>,
    val environment: RenderEnvironment,
    val rootFontSize: Float = 16f,
) {
    companion object {
        val inheritedProperties = setOf(
            "borderCollapse", "color", "fontFamily", "fontSize", "fontStyle", "fontWeight",
            "letterSpacing", "lineHeight", "lineSpacing", "textAlign", "textDecorationLine",
            "textTransform", "textUnderlineOffset", "textUnderlinePosition", "textDecorationSkipInk",
            "whiteSpace", "writingDirection", "fontOpticalSize",
        )
    }

    fun withRootFontSize(size: Float) = StyleResolver(tokens, environment, size)

    fun resolvedStyle(declarations: List<StyleDeclaration>, unresolvedStyle: List<UnresolvedStyleEntry> = emptyList(), parent: ResolvedStyle): ResolvedStyle {
        val result = ResolvedStyle()
        for (property in inheritedProperties) parent.values[property]?.let { result.values[property] = it }
        for (declaration in declarations) {
            declaration.whenCondition?.let { if (!conditionHolds(it)) continue }
            when (val resolved = resolveValue(declaration.value, declaration.property, parent)) {
                is ValueResolution.Value -> {
                    result.values[declaration.property] = resolved.value
                    result.declared.add(declaration.property)
                }
                is ValueResolution.Unresolved -> result.issues.add(resolved.issue)
            }
        }
        for (entry in unresolvedStyle) {
            result.issues.add(RenderIssue("unmappedStyle", entry.text, entry.reason))
        }
        return result
    }

    fun documentStyle(element: DocumentElementStyle?): ResolvedStyle = resolvedStyle(element?.style.orEmpty(), parent = ResolvedStyle())

    sealed interface ValueResolution {
        data class Value(val value: StyleValue) : ValueResolution
        data class Unresolved(val issue: RenderIssue) : ValueResolution
    }

    private fun resolveValue(value: StyleValue, property: String, parent: ResolvedStyle, depth: Int = 0): ValueResolution = when (value) {
        is StyleValue.UnresolvedVal -> ValueResolution.Unresolved(RenderIssue(property, value.text, value.reason))
        is StyleValue.TokenVal -> {
            if (depth >= 8) return ValueResolution.Unresolved(RenderIssue(property, value.token, "token recursion"))
            val nested = value.resolved ?: tokens[value.token]?.let { it.modes[environment.colorScheme] ?: it.value }
            if (nested == null) ValueResolution.Unresolved(RenderIssue(property, value.token, "missing token"))
            else resolveValue(nested, property, parent, depth + 1)
        }
        is StyleValue.KeywordVal -> if (value.value == "inherit") {
            parent.values[property]?.let { ValueResolution.Value(it) }
                ?: ValueResolution.Unresolved(RenderIssue(property, "inherit", "no inherited value"))
        } else ValueResolution.Value(value)
        else -> ValueResolution.Value(value)
    }

    fun conditionHolds(condition: StyleCondition): Boolean {
        condition.minWidth?.let {
            if (resolveLength(it, LengthAxis.Horizontal, rootFontSize, environment.viewportWidth, environment.viewportHeight) > environment.viewportWidth) return false
        }
        condition.maxWidth?.let {
            if (resolveLength(it, LengthAxis.Horizontal, rootFontSize, environment.viewportWidth, environment.viewportHeight) < environment.viewportWidth) return false
        }
        condition.interaction?.let { if (it != environment.interaction) return false }
        condition.colorScheme?.let { if (it != environment.colorScheme) return false }
        condition.expr?.let { expression ->
            val value = evaluate(expression) ?: return false
            condition.equals?.let { return jsonEquals(value, it) }
            return value.truthy
        }
        return true
    }

    fun evaluate(expr: Expr): JsonValue? = when (expr) {
        is Expr.Literal -> expr.value
        is Expr.ViewportMatches -> {
            if (expr.minWidth != null && resolveLength(expr.minWidth, LengthAxis.Horizontal, rootFontSize, environment.viewportWidth, environment.viewportHeight) > environment.viewportWidth) return JsonValue.Bool(false)
            if (expr.maxWidth != null && resolveLength(expr.maxWidth, LengthAxis.Horizontal, rootFontSize, environment.viewportWidth, environment.viewportHeight) < environment.viewportWidth) return JsonValue.Bool(false)
            JsonValue.Bool(true)
        }
        is Expr.Unary -> when (expr.operatorName) {
            "!" -> evaluate(expr.value)?.let { JsonValue.Bool(!it.truthy) }
            "-" -> (evaluate(expr.value) as? JsonValue.NumberVal)?.let { JsonValue.NumberVal(-it.value) }
            "+" -> (evaluate(expr.value) as? JsonValue.NumberVal)
            else -> null
        }
        is Expr.Binary -> evaluateBinary(expr)
        is Expr.Conditional -> evaluate(expr.condition)?.let { evaluate(if (it.truthy) expr.consequent else expr.alternate) }
        Expr.Undefined -> JsonValue.Null
        is Expr.Opaque -> null
    }

    private fun evaluateBinary(expr: Expr.Binary): JsonValue? {
        when (expr.operatorName) {
            "&&" -> {
                val left = evaluate(expr.left) ?: return null
                return if (!left.truthy) JsonValue.Bool(false) else evaluate(expr.right)
            }
            "||" -> {
                val left = evaluate(expr.left) ?: return null
                return if (left.truthy) left else evaluate(expr.right)
            }
            "??" -> {
                val left = evaluate(expr.left) ?: return null
                return if (left != JsonValue.Null) left else evaluate(expr.right)
            }
        }
        val left = evaluate(expr.left) ?: return null
        val right = evaluate(expr.right) ?: return null
        return when (expr.operatorName) {
            "===", "==" -> JsonValue.Bool(jsonEquals(left, right))
            "!==", "!=" -> JsonValue.Bool(!jsonEquals(left, right))
            "+" -> when {
                left is JsonValue.StringVal && right is JsonValue.StringVal -> JsonValue.StringVal(left.value + right.value)
                left is JsonValue.NumberVal && right is JsonValue.NumberVal -> JsonValue.NumberVal(left.value + right.value)
                else -> null
            }
            "-", "*", "/", "%" -> {
                val l = (left as? JsonValue.NumberVal)?.value ?: return null
                val r = (right as? JsonValue.NumberVal)?.value ?: return null
                when (expr.operatorName) {
                    "-" -> JsonValue.NumberVal(l - r)
                    "*" -> JsonValue.NumberVal(l * r)
                    "/" -> if (r == 0.0) null else JsonValue.NumberVal(l / r)
                    else -> if (r == 0.0) null else JsonValue.NumberVal(l % r)
                }
            }
            ">", ">=", "<", "<=" -> {
                val l = (left as? JsonValue.NumberVal)?.value ?: return null
                val r = (right as? JsonValue.NumberVal)?.value ?: return null
                JsonValue.Bool(when (expr.operatorName) {
                    ">" -> l > r
                    ">=" -> l >= r
                    "<" -> l < r
                    else -> l <= r
                })
            }
            "in" -> {
                val key = (left as? JsonValue.StringVal)?.value ?: return null
                val objectValue = (right as? JsonValue.ObjectVal) ?: return null
                JsonValue.Bool(objectValue.values.containsKey(key))
            }
            else -> null
        }
    }

    private fun jsonEquals(left: JsonValue, right: JsonValue): Boolean {
        if (left is JsonValue.NumberVal && right is JsonValue.NumberVal) return left.value == right.value
        return left == right
    }

    fun resolveLength(length: LengthValue, axis: LengthAxis, fontSize: Float, containerWidth: Float, containerHeight: Float): Float = when (length.unit) {
        "px", "dp" -> length.value
        "pt" -> length.value * 96f / 72f
        "sp" -> length.value * environment.fontScale
        "rem" -> length.value * rootFontSize
        "em" -> length.value * fontSize
        "percent" -> when (axis) {
            LengthAxis.Horizontal -> length.value * containerWidth / 100f
            LengthAxis.Vertical -> length.value * containerHeight / 100f
            LengthAxis.Font -> length.value * fontSize / 100f
        }
        "vw", "svw", "lvw", "dvw" -> length.value * environment.viewportWidth / 100f
        "vh", "svh", "lvh", "dvh" -> length.value * environment.viewportHeight / 100f
        "vmin" -> length.value * min(environment.viewportWidth, environment.viewportHeight) / 100f
        "vmax" -> length.value * max(environment.viewportWidth, environment.viewportHeight) / 100f
        else -> length.value
    }

    fun scalar(value: StyleValue?, axis: LengthAxis, fontSize: Float, containerWidth: Float, containerHeight: Float): Float? = when (value) {
        is StyleValue.LengthVal -> resolveLength(value.value, axis, fontSize, containerWidth, containerHeight)
        is StyleValue.ClampVal -> {
            val lo = resolveLength(value.value.min, axis, fontSize, containerWidth, containerHeight)
            val mid = resolveLength(value.value.preferred, axis, fontSize, containerWidth, containerHeight)
            val hi = resolveLength(value.value.max, axis, fontSize, containerWidth, containerHeight)
            mid.coerceIn(lo, hi)
        }
        else -> null
    }

    fun lineHeight(value: StyleValue?, fontSize: Float, containerWidth: Float, containerHeight: Float): Float? =
        (value as? StyleValue.NumberVal)?.let { it.value * fontSize } ?: scalar(value, LengthAxis.Font, fontSize, containerWidth, containerHeight)
}

fun applyUserAgentDefaults(input: ResolvedStyle, tag: String?, role: String?): ResolvedStyle {
    if (role != "link" && tag?.lowercase() != "a") return input
    if (!input.declared.contains("color")) input.values["color"] = StyleValue.ColorVal("#0000ee")
    if (!input.declared.contains("textDecorationLine")) input.values["textDecorationLine"] = StyleValue.KeywordVal("underline")
    return input
}

fun annotateDecorationDetailsUnsupported(input: ResolvedStyle): ResolvedStyle {
    val lines = input.optionalKeyword("textDecorationLine")
        ?.split(Regex("\\s+"))
        ?.filter { it.isNotEmpty() }
        ?.toSet()
        .orEmpty()
    val anyLine = lines.any { it == "underline" || it == "overline" || it == "line-through" }
    val underline = "underline" in lines
    val underlineOrOverline = underline || "overline" in lines
    val reasons = listOf(
        Triple("textDecorationColor", anyLine, "Compose text decoration does not expose a decoration color independent of the text color"),
        Triple("textDecorationStyle", anyLine, "Compose text decoration exposes line presence, not solid, double, dotted, dashed or wavy stroke pattern selection"),
        Triple("textDecorationThickness", anyLine, "Compose text decoration does not expose stroke thickness"),
        Triple("textUnderlineOffset", underline, "Compose text decoration does not expose underline offset"),
        Triple("textUnderlinePosition", underline, "Compose text decoration does not expose underline position"),
        Triple("textDecorationSkipInk", underlineOrOverline, "Compose text decoration does not expose skip-ink control"),
    )
    for ((property, relevant, reason) in reasons) {
        if (!relevant || !input.has(property)) continue
        if (input.issues.none { it.property == property && it.text == property && it.unrenderable }) {
            input.issues.add(RenderIssue(property, property, reason, true))
        }
    }
    return input
}

fun resolvedDocumentColorScheme(model: DuiModel, explicit: String?, viewportWidth: Float, viewportHeight: Float): Pair<String, Boolean> {
    if (explicit == "light" || explicit == "dark") return explicit to false
    model.documentStyle?.colorScheme?.let { if (it == "light" || it == "dark") return it to false }
    val root = model.documentStyle?.root ?: return "light" to true
    val resolver = StyleResolver(model.tokens, RenderEnvironment(viewportWidth, viewportHeight, colorScheme = "light"), 16f)
    var selected: String? = null
    for (declaration in root.style) {
        if (declaration.property != "colorScheme") continue
        val condition = declaration.whenCondition
        if (condition != null && (condition.interaction != null || condition.colorScheme != null || condition.expr != null)) continue
        if (condition != null && !resolver.conditionHolds(condition)) continue
        val value = when (val raw = declaration.value) {
            is StyleValue.KeywordVal -> raw.value
            is StyleValue.TokenVal -> (raw.resolved as? StyleValue.KeywordVal)?.value
            else -> null
        }
        if (value == "light" || value == "dark") selected = value
    }
    return (selected ?: "light") to (selected == null)
}

fun cubicBezierProgress(x1: Float, y1: Float, x2: Float, y2: Float, x: Float): Float {
    if (x <= 0f) return 0f
    if (x >= 1f) return 1f
    var low = 0f
    var high = 1f
    var t = x
    repeat(24) {
        t = (low + high) / 2f
        val u = 1f - t
        val cx = 3f * u * u * t * x1 + 3f * u * t * t * x2 + t * t * t
        if (cx < x) low = t else high = t
    }
    val u = 1f - t
    return 3f * u * u * t * y1 + 3f * u * t * t * y2 + t * t * t
}

fun activeMotionValue(motion: DuiMotion, resolver: StyleResolver, fontSize: Float): StyleValue? {
    if (resolver.environment.interaction == "reduced" && motion.reducedMotion != null) {
        return if (motion.reducedMotion.kind == "replacement") motion.reducedMotion.value else null
    }
    if (motion.triggerKind == "state" && motion.triggerCondition != null && !resolver.conditionHolds(motion.triggerCondition)) return motion.from
    var progress = when (motion.triggerKind) {
        "gesture" -> resolver.environment.gestureProgress
        "scroll" -> resolver.environment.scrollProgress
        else -> if (motion.durationMs <= 0f) 1f else (resolver.environment.motionTimeMs - motion.delayMs) / motion.durationMs
    }.coerceIn(0f, 1f)
    if (motion.triggerKind == "presence" && motion.triggerPhase == "exit") progress = 1f - progress
    val eased = when (motion.easingKind) {
        "linear" -> progress
        "ease" -> cubicBezierProgress(0.25f, 0.1f, 0.25f, 1f, progress)
        "ease-in" -> cubicBezierProgress(0.42f, 0f, 1f, 1f, progress)
        "ease-out" -> cubicBezierProgress(0f, 0f, 0.58f, 1f, progress)
        "ease-in-out" -> cubicBezierProgress(0.42f, 0f, 0.58f, 1f, progress)
        "cubicBezier" -> motion.easingPoints?.takeIf { it.size == 4 }?.let { cubicBezierProgress(it[0], it[1], it[2], it[3], progress) } ?: progress
        else -> progress
    }.coerceIn(0f, 1f)
    return interpolateStyle(motion.from, motion.to, eased, resolver, fontSize)
}

private fun interpolateStyle(from: StyleValue, to: StyleValue, progress: Float, resolver: StyleResolver, fontSize: Float): StyleValue? {
    if (from is StyleValue.NumberVal && to is StyleValue.NumberVal) return StyleValue.NumberVal(from.value + (to.value - from.value) * progress)
    if (from is StyleValue.ColorVal && to is StyleValue.ColorVal) {
        val a = duiColor(from.value)
        val b = duiColor(to.value)
        if (a != null && b != null) {
            fun channel(x: Float, y: Float) = ((x + (y - x) * progress) * 255f).roundToInt().coerceIn(0, 255)
            return StyleValue.ColorVal("#%02x%02x%02x%02x".format(channel(a.red, b.red), channel(a.green, b.green), channel(a.blue, b.blue), channel(a.alpha, b.alpha)))
        }
    }
    val width = resolver.environment.viewportWidth
    val height = resolver.environment.viewportHeight
    val a = resolver.scalar(from, LengthAxis.Horizontal, fontSize, width, height)
    val b = resolver.scalar(to, LengthAxis.Horizontal, fontSize, width, height)
    if (a != null && b != null) return StyleValue.LengthVal(LengthValue(a + (b - a) * progress, "px"))
    return if (progress < 0.5f) from else to
}
