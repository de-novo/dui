package sh.dui.render

import kotlin.math.max

val SECONDARY_ALIGNMENT_PROPERTIES: Set<String> = setOf(
    "justifyItems",
    "justifySelf",
    "alignSelf",
    "alignContent",
)

val SUPPORTED_JUSTIFY_ITEMS: Set<String> = setOf("start", "center", "end", "stretch")
val SUPPORTED_JUSTIFY_SELF: Set<String> = setOf("auto", "start", "center", "end", "stretch")
val SUPPORTED_ALIGN_SELF: Set<String> = setOf("auto", "start", "center", "end", "stretch")
val SUPPORTED_ALIGN_CONTENT: Set<String> = setOf(
    "start",
    "center",
    "end",
    "stretch",
    "spaceBetween",
    "spaceAround",
    "spaceEvenly",
)

data class LineDistribution(
    val lineOffsets: List<Float>,
    val lineCrossSizes: List<Float>,
    val contentCross: Float,
)

fun effectiveJustifySelf(child: ResolvedStyle, container: ResolvedStyle): String {
    val selfValue = child.optionalKeyword("justifySelf")
    if (selfValue != null && selfValue != "auto" && selfValue in SUPPORTED_JUSTIFY_ITEMS) {
        return selfValue
    }
    val containerValue = container.optionalKeyword("justifyItems")
    if (containerValue != null && containerValue in SUPPORTED_JUSTIFY_ITEMS) {
        return containerValue
    }
    return "stretch"
}

fun effectiveAlignSelf(child: ResolvedStyle, container: ResolvedStyle): String {
    val selfValue = child.optionalKeyword("alignSelf")
    if (selfValue != null && selfValue != "auto" && selfValue in SUPPORTED_JUSTIFY_ITEMS) {
        return selfValue
    }
    val containerValue = container.optionalKeyword("alignItems")
    if (containerValue != null && containerValue in SUPPORTED_JUSTIFY_ITEMS) {
        return containerValue
    }
    return "stretch"
}

fun effectiveAlignContent(container: ResolvedStyle): String {
    val value = container.optionalKeyword("alignContent")
    return if (value != null && value in SUPPORTED_ALIGN_CONTENT) value else "start"
}

fun alignedOffset(containerSize: Float, itemSize: Float, alignment: String): Float = when (alignment) {
    "center" -> (containerSize - itemSize) / 2f
    "end" -> containerSize - itemSize
    else -> 0f
}

fun distributeFlexLines(
    lineCrossSizes: List<Float>,
    availableCross: Float,
    crossGap: Float,
    alignContent: String,
): LineDistribution {
    if (lineCrossSizes.isEmpty()) {
        return LineDistribution(emptyList(), emptyList(), 0f)
    }
    val totalLines = lineCrossSizes.sum()
    val totalGaps = crossGap * (lineCrossSizes.size - 1).coerceAtLeast(0)
    val freeCross = (availableCross - totalLines - totalGaps).coerceAtLeast(0f)

    val resolvedSizes = if (alignContent == "stretch" && freeCross > 0f) {
        val extraPerLine = freeCross / lineCrossSizes.size
        lineCrossSizes.map { it + extraPerLine }
    } else {
        lineCrossSizes.toList()
    }

    var cursor = 0f
    var lineGap = crossGap
    when (alignContent) {
        "center" -> cursor = freeCross / 2f
        "end" -> cursor = freeCross
        "spaceBetween" -> {
            if (resolvedSizes.size > 1) {
                lineGap += freeCross / (resolvedSizes.size - 1)
            }
        }
        "spaceAround" -> {
            val around = freeCross / resolvedSizes.size
            cursor = around / 2f
            lineGap += around
        }
        "spaceEvenly" -> {
            val even = freeCross / (resolvedSizes.size + 1)
            cursor = even
            lineGap += even
        }
        else -> Unit
    }

    val offsets = mutableListOf<Float>()
    var endEdge = 0f
    for ((index, size) in resolvedSizes.withIndex()) {
        offsets.add(cursor)
        endEdge = max(endEdge, cursor + size)
        cursor += size + if (index < resolvedSizes.lastIndex) lineGap else 0f
    }
    return LineDistribution(offsets, resolvedSizes, endEdge)
}

private fun styleValueLabel(value: StyleValue): String = when (value) {
    is StyleValue.KeywordVal -> value.value
    is StyleValue.UnresolvedVal -> value.text
    is StyleValue.NumberVal -> value.value.toString()
    is StyleValue.LengthVal -> "${value.value.value}${value.value.unit}"
    is StyleValue.ColorVal -> value.value
    is StyleValue.TokenVal -> value.token
    else -> value::class.simpleName ?: "value"
}

fun annotateSecondaryAlignmentUnsupported(
    input: ResolvedStyle,
    sharedLayout: Boolean,
    containerDirection: String? = null,
): ResolvedStyle {
    fun addIssue(property: String, text: String, reason: String) {
        if (input.issues.none { it.property == property && it.text == text && it.unrenderable }) {
            input.issues.add(RenderIssue(property, text, reason, unrenderable = true))
        }
    }

    input.values["justifyItems"]?.let { raw ->
        if (raw !is StyleValue.KeywordVal) {
            addIssue("justifyItems", styleValueLabel(raw), "unsupported non-keyword justifyItems value")
        } else {
            when (val keyword = raw.value) {
                "baseline" -> addIssue(
                    "justifyItems",
                    keyword,
                    "inline-axis baseline alignment is not supported by dui-layout or Compose",
                )
                !in SUPPORTED_JUSTIFY_ITEMS -> addIssue(
                    "justifyItems",
                    keyword,
                    "unknown inline-alignment keyword",
                )
                else -> if (!sharedLayout && containerDirection == "overlay") {
                    addIssue(
                        "justifyItems",
                        keyword,
                        "Compose overlay container has no inline-axis item alignment model; use shared layout",
                    )
                }
            }
        }
    }

    input.values["justifySelf"]?.let { raw ->
        if (raw !is StyleValue.KeywordVal) {
            addIssue("justifySelf", styleValueLabel(raw), "unsupported non-keyword justifySelf value")
        } else {
            when (val keyword = raw.value) {
                "baseline" -> addIssue(
                    "justifySelf",
                    keyword,
                    "inline-axis baseline alignment is not supported by dui-layout or Compose",
                )
                !in SUPPORTED_JUSTIFY_SELF -> addIssue(
                    "justifySelf",
                    keyword,
                    "unknown inline self-alignment keyword",
                )
                else -> Unit
            }
        }
    }

    input.values["alignSelf"]?.let { raw ->
        if (raw !is StyleValue.KeywordVal) {
            addIssue("alignSelf", styleValueLabel(raw), "unsupported non-keyword alignSelf value")
        } else {
            when (val keyword = raw.value) {
                "baseline" -> addIssue(
                    "alignSelf",
                    keyword,
                    "general cross-axis box baseline alignment is not supported by Compose",
                )
                !in SUPPORTED_ALIGN_SELF -> addIssue(
                    "alignSelf",
                    keyword,
                    "unknown cross-axis self-alignment keyword",
                )
                else -> Unit
            }
        }
    }

    input.values["alignContent"]?.let { raw ->
        if (raw !is StyleValue.KeywordVal) {
            addIssue("alignContent", styleValueLabel(raw), "unsupported non-keyword alignContent value")
        } else {
            when (val keyword = raw.value) {
                "baseline" -> addIssue(
                    "alignContent",
                    keyword,
                    "baseline line distribution for alignContent is not supported by dui-layout or Compose",
                )
                !in SUPPORTED_ALIGN_CONTENT -> addIssue(
                    "alignContent",
                    keyword,
                    "unknown alignContent keyword",
                )
                else -> if (!sharedLayout && containerDirection != null && containerDirection != "row" && containerDirection != "column") {
                    addIssue(
                        "alignContent",
                        keyword,
                        "Compose native layout supports alignContent only on flex containers; use shared layout for grid track distribution",
                    )
                }
            }
        }
    }

    return input
}
