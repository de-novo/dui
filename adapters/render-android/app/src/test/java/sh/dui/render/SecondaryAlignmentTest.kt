package sh.dui.render

import kotlin.math.abs

object SecondaryAlignmentVerification {
    private fun styleWith(vararg pairs: Pair<String, StyleValue>): ResolvedStyle {
        val resolved = ResolvedStyle()
        for ((property, value) in pairs) {
            resolved.values[property] = value
            resolved.declared.add(property)
        }
        return resolved
    }

    private fun approx(actual: Float, expected: Float, message: String) {
        check(abs(actual - expected) < 0.01f) { "$message: expected $expected, got $actual" }
    }

    fun verifyJustifyItemsAndJustifySelfResolution() {
        for (value in listOf("start", "center", "end", "stretch")) {
            val container = styleWith("justifyItems" to StyleValue.KeywordVal(value))
            val childWithoutSelf = styleWith()
            val childAuto = styleWith("justifySelf" to StyleValue.KeywordVal("auto"))
            check(effectiveJustifySelf(childWithoutSelf, container) == value)
            check(effectiveJustifySelf(childAuto, container) == value)
        }
        val containerEnd = styleWith("justifyItems" to StyleValue.KeywordVal("end"))
        check(effectiveJustifySelf(styleWith("justifySelf" to StyleValue.KeywordVal("start")), containerEnd) == "start")
        val containerStart = styleWith("justifyItems" to StyleValue.KeywordVal("start"))
        for (override in listOf("center", "end", "stretch")) {
            check(effectiveJustifySelf(styleWith("justifySelf" to StyleValue.KeywordVal(override)), containerStart) == override)
        }
    }

    fun verifyAlignSelfResolution() {
        for (value in listOf("start", "center", "end", "stretch")) {
            val container = styleWith("alignItems" to StyleValue.KeywordVal(value))
            val childWithoutSelf = styleWith()
            val childAuto = styleWith("alignSelf" to StyleValue.KeywordVal("auto"))
            check(effectiveAlignSelf(childWithoutSelf, container) == value)
            check(effectiveAlignSelf(childAuto, container) == value)
        }
        val containerEnd = styleWith("alignItems" to StyleValue.KeywordVal("end"))
        check(effectiveAlignSelf(styleWith("alignSelf" to StyleValue.KeywordVal("start")), containerEnd) == "start")
        val containerStart = styleWith("alignItems" to StyleValue.KeywordVal("start"))
        for (override in listOf("center", "end", "stretch")) {
            check(effectiveAlignSelf(styleWith("alignSelf" to StyleValue.KeywordVal(override)), containerStart) == override)
        }
    }

    fun verifyAlignContentDistribution() {
        val cases = listOf(
            Triple("start", listOf(0f, 24f), listOf(24f, 24f)),
            Triple("center", listOf(36f, 60f), listOf(24f, 24f)),
            Triple("end", listOf(72f, 96f), listOf(24f, 24f)),
            Triple("stretch", listOf(0f, 60f), listOf(60f, 60f)),
            Triple("spaceBetween", listOf(0f, 96f), listOf(24f, 24f)),
            Triple("spaceAround", listOf(18f, 78f), listOf(24f, 24f)),
            Triple("spaceEvenly", listOf(24f, 72f), listOf(24f, 24f)),
        )
        for ((mode, expectedOffsets, expectedSizes) in cases) {
            val dist = distributeFlexLines(
                lineCrossSizes = listOf(24f, 24f),
                availableCross = 120f,
                crossGap = 0f,
                alignContent = mode,
            )
            check(dist.lineOffsets.size == expectedOffsets.size)
            for (i in expectedOffsets.indices) {
                approx(dist.lineOffsets[i], expectedOffsets[i], "alignContent:$mode offset[$i]")
                approx(dist.lineCrossSizes[i], expectedSizes[i], "alignContent:$mode size[$i]")
            }
        }
        approx(alignedOffset(80f, 24f, "start"), 0f, "alignedOffset start")
        approx(alignedOffset(80f, 24f, "center"), 28f, "alignedOffset center")
        approx(alignedOffset(80f, 24f, "end"), 56f, "alignedOffset end")
    }

    fun verifySupportedValuesEmitNoIssues() {
        for (value in SUPPORTED_JUSTIFY_ITEMS) {
            val shared = annotateSecondaryAlignmentUnsupported(styleWith("justifyItems" to StyleValue.KeywordVal(value)), sharedLayout = true)
            check(shared.issues.isEmpty()) { "shared justifyItems:$value unexpectedly flagged ${shared.issues}" }
            val nativeGrid = annotateSecondaryAlignmentUnsupported(styleWith("justifyItems" to StyleValue.KeywordVal(value)), sharedLayout = false, containerDirection = "grid")
            check(nativeGrid.issues.isEmpty()) { "native grid justifyItems:$value unexpectedly flagged ${nativeGrid.issues}" }
        }
        for (value in SUPPORTED_JUSTIFY_SELF) {
            for (shared in listOf(true, false)) {
                val style = annotateSecondaryAlignmentUnsupported(styleWith("justifySelf" to StyleValue.KeywordVal(value)), sharedLayout = shared)
                check(style.issues.isEmpty()) { "shared=$shared justifySelf:$value unexpectedly flagged ${style.issues}" }
            }
        }
        for (value in SUPPORTED_ALIGN_SELF) {
            for (shared in listOf(true, false)) {
                val style = annotateSecondaryAlignmentUnsupported(styleWith("alignSelf" to StyleValue.KeywordVal(value)), sharedLayout = shared)
                check(style.issues.isEmpty()) { "shared=$shared alignSelf:$value unexpectedly flagged ${style.issues}" }
            }
        }
        for (value in SUPPORTED_ALIGN_CONTENT) {
            val shared = annotateSecondaryAlignmentUnsupported(styleWith("alignContent" to StyleValue.KeywordVal(value)), sharedLayout = true)
            check(shared.issues.isEmpty()) { "shared alignContent:$value unexpectedly flagged ${shared.issues}" }
            val nativeRow = annotateSecondaryAlignmentUnsupported(styleWith("alignContent" to StyleValue.KeywordVal(value)), sharedLayout = false, containerDirection = "row")
            check(nativeRow.issues.isEmpty()) { "native row alignContent:$value unexpectedly flagged ${nativeRow.issues}" }
        }
    }

    fun verifyUnsupportedBaselineUnknownAndFallbackMarkers() {
        for (shared in listOf(true, false)) {
            for (property in SECONDARY_ALIGNMENT_PROPERTIES) {
                val baseline = annotateSecondaryAlignmentUnsupported(
                    styleWith(property to StyleValue.KeywordVal("baseline")),
                    sharedLayout = shared,
                    containerDirection = if (property == "alignContent") "row" else "grid",
                )
                val issue = baseline.issues.firstOrNull { it.property == property && it.unrenderable }
                check(issue != null && "baseline" in issue.reason) {
                    "shared=$shared must report $property:baseline as unrenderable"
                }

                val unknown = annotateSecondaryAlignmentUnsupported(
                    styleWith(property to StyleValue.KeywordVal("self-end")),
                    sharedLayout = shared,
                )
                check(unknown.issues.any { it.property == property && it.unrenderable }) {
                    "shared=$shared must report unknown $property keyword as unrenderable"
                }

                val nonKeyword = annotateSecondaryAlignmentUnsupported(
                    styleWith(property to StyleValue.NumberVal(1f)),
                    sharedLayout = shared,
                )
                check(nonKeyword.issues.any { it.property == property && it.unrenderable }) {
                    "shared=$shared must report non-keyword $property value as unrenderable"
                }
            }
        }

        val nativeGridAlignContent = annotateSecondaryAlignmentUnsupported(
            styleWith("alignContent" to StyleValue.KeywordVal("spaceBetween")),
            sharedLayout = false,
            containerDirection = "grid",
        )
        check(nativeGridAlignContent.issues.any { it.property == "alignContent" && it.unrenderable }) {
            "native grid alignContent must report explicit fallback marker"
        }

        val nativeOverlayJustifyItems = annotateSecondaryAlignmentUnsupported(
            styleWith("justifyItems" to StyleValue.KeywordVal("center")),
            sharedLayout = false,
            containerDirection = "overlay",
        )
        check(nativeOverlayJustifyItems.issues.any { it.property == "justifyItems" && it.unrenderable }) {
            "native overlay justifyItems must report explicit fallback marker"
        }
    }

    fun verifyUnresolvedDeclarationsStayUnresolved() {
        val resolver = StyleResolver(emptyMap(), RenderEnvironment(390f, 844f))
        for (property in SECONDARY_ALIGNMENT_PROPERTIES) {
            val resolved = resolver.resolvedStyle(
                declarations = listOf(
                    StyleDeclaration(
                        property = property,
                        value = StyleValue.UnresolvedVal("safe center", "overflow alignment keyword", refinement = null),
                        whenCondition = null,
                    ),
                ),
                parent = ResolvedStyle(),
            )
            annotateSecondaryAlignmentUnsupported(resolved, sharedLayout = true)
            check(!resolved.has(property))
            check(resolved.issues.any { it.property == property && !it.unrenderable && it.text == "safe center" }) {
                "unresolved $property must remain unresolved"
            }
        }
    }

    fun runAll() {
        verifyJustifyItemsAndJustifySelfResolution()
        verifyAlignSelfResolution()
        verifyAlignContentDistribution()
        verifySupportedValuesEmitNoIssues()
        verifyUnsupportedBaselineUnknownAndFallbackMarkers()
        verifyUnresolvedDeclarationsStayUnresolved()
    }
}
