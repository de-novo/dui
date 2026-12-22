package sh.dui.render

import org.json.JSONArray
import org.json.JSONObject

sealed interface JsonValue {
    data object Null : JsonValue
    data class Bool(val value: Boolean) : JsonValue
    data class NumberVal(val value: Double) : JsonValue
    data class StringVal(val value: String) : JsonValue
    data class ArrayVal(val values: List<JsonValue>) : JsonValue
    data class ObjectVal(val values: Map<String, JsonValue>) : JsonValue

    val truthy: Boolean
        get() = when (this) {
            Null -> false
            is Bool -> value
            is NumberVal -> value != 0.0 && !value.isNaN()
            is StringVal -> value.isNotEmpty()
            is ArrayVal, is ObjectVal -> true
        }

    companion object {
        fun parse(value: Any?): JsonValue = when (value) {
            null, JSONObject.NULL -> Null
            is Boolean -> Bool(value)
            is Number -> NumberVal(value.toDouble())
            is String -> StringVal(value)
            is JSONArray -> ArrayVal((0 until value.length()).map { parse(value.get(it)) })
            is JSONObject -> ObjectVal(value.keys().asSequence().associateWith { key -> parse(value.get(key)) })
            else -> StringVal(value.toString())
        }
    }
}

data class LengthValue(val value: Float, val unit: String)
data class ClampValue(val min: LengthValue, val preferred: LengthValue, val max: LengthValue)

sealed interface StyleValue {
    data class LengthVal(val value: LengthValue) : StyleValue
    data class ClampVal(val value: ClampValue) : StyleValue
    data class ColorVal(val value: String) : StyleValue
    data class NumberVal(val value: Float) : StyleValue
    data class KeywordVal(val value: String) : StyleValue
    data class UnresolvedVal(val text: String, val reason: String, val refinement: StyleValue?) : StyleValue
    data class TracksVal(val tracks: List<GridTrack>) : StyleValue
    data class TransformsVal(val operations: List<TransformOperation>) : StyleValue
    data class FillLayersVal(val value: FillLayersValue) : StyleValue
    data class TokenVal(val token: String, val resolved: StyleValue?) : StyleValue
}

data class GridTrack(
    val kind: String,
    val length: LengthValue? = null,
    val fr: Float? = null,
    val min: GridTrack? = null,
    val max: GridTrack? = null,
)

data class TransformOperation(
    val kind: String,
    val xLength: LengthValue? = null,
    val yLength: LengthValue? = null,
    val xNumber: Float? = null,
    val yNumber: Float? = null,
    val degrees: Float? = null,
)

data class FillStop(val color: String, val start: LengthValue? = null, val end: LengthValue? = null)
data class FillAxisPosition(val alignment: Float, val offset: LengthValue? = null)
data class FillPosition(val x: FillAxisPosition, val y: FillAxisPosition)

sealed interface FillPaint {
    data class Solid(val color: String) : FillPaint
    data class LinearGradient(val angle: Float, val stops: List<FillStop>, val repeating: Boolean) : FillPaint
    data class RadialGradient(
        val shape: String,
        val extent: String,
        val center: FillPosition,
        val stops: List<FillStop>,
        val repeating: Boolean,
    ) : FillPaint
    data class ConicGradient(val fromAngle: Float, val center: FillPosition, val stops: List<FillStop>, val repeating: Boolean) : FillPaint
    data class Image(val referenceKind: String, val referenceText: String) : FillPaint
    data class Unsupported(val kind: String) : FillPaint
}

data class FillSize(val kind: String, val width: LengthValue? = null, val height: LengthValue? = null)
data class FillRepeat(val x: String, val y: String)
data class FillLayer(
    val paint: FillPaint,
    val size: FillSize? = null,
    val position: FillPosition? = null,
    val repeat: FillRepeat? = null,
    val clip: String? = null,
    val origin: String? = null,
)
data class FillLayersValue(val layers: List<FillLayer>)

sealed interface Expr {
    data class Literal(val value: JsonValue) : Expr
    data class ViewportMatches(val minWidth: LengthValue?, val maxWidth: LengthValue?) : Expr
    data class Unary(val operatorName: String, val value: Expr) : Expr
    data class Binary(val operatorName: String, val left: Expr, val right: Expr) : Expr
    data class Conditional(val condition: Expr, val consequent: Expr, val alternate: Expr) : Expr
    data object Undefined : Expr
    data class Opaque(val text: String) : Expr
}

data class StyleCondition(
    val minWidth: LengthValue? = null,
    val maxWidth: LengthValue? = null,
    val interaction: String? = null,
    val colorScheme: String? = null,
    val expr: Expr? = null,
    val equals: JsonValue? = null,
    val raw: JSONObject? = null,
)

data class StyleDeclaration(
    val property: String,
    val value: StyleValue,
    val whenCondition: StyleCondition?,
    val fromSyntax: String? = null,
)

data class UnresolvedStyleEntry(val syntax: String, val text: String, val reason: String)

data class DuiNode(
    val kind: String,
    val id: String,
    val tag: String? = null,
    val module: String? = null,
    val role: String? = null,
    val props: Map<String, Expr> = emptyMap(),
    val style: List<StyleDeclaration> = emptyList(),
    val unresolvedStyle: List<UnresolvedStyleEntry> = emptyList(),
    val children: List<DuiNode> = emptyList(),
    val parts: List<Expr> = emptyList(),
    val reason: String? = null,
    val subject: String? = null,
)

data class DuiComponent(val id: String, val name: String, val root: DuiNode)

data class ClassDisplay(val className: String, val declaration: StyleDeclaration)
data class DocumentElementStyle(val style: List<StyleDeclaration>)
data class DocumentStyle(
    val displayClasses: Map<String, List<ClassDisplay>> = emptyMap(),
    val root: DocumentElementStyle? = null,
    val body: DocumentElementStyle? = null,
    val rootFontSize: LengthValue? = null,
    val colorScheme: String? = null,
)

data class DesignToken(val id: String, val value: StyleValue, val modes: Map<String, StyleValue>)
data class ReducedMotion(val kind: String, val value: StyleValue?)
data class DuiMotion(
    val id: String,
    val target: String,
    val property: String,
    val triggerKind: String,
    val triggerPhase: String?,
    val triggerCondition: StyleCondition?,
    val from: StyleValue,
    val to: StyleValue,
    val durationMs: Float,
    val delayMs: Float,
    val easingKind: String,
    val easingPoints: List<Float>?,
    val reducedMotion: ReducedMotion?,
)

data class DuiModel(
    val components: List<DuiComponent>,
    val tokens: Map<String, DesignToken>,
    val motion: List<DuiMotion>,
    val documentStyle: DocumentStyle?,
) {
    companion object {
        fun parse(json: JSONObject): DuiModel {
            val components = json.optJSONArray("components")?.let { array ->
                (0 until array.length()).map { index ->
                    val component = array.getJSONObject(index)
                    DuiComponent(
                        id = component.getString("id"),
                        name = component.optString("name"),
                        root = parseNode(component.getJSONObject("root")),
                    )
                }
            }.orEmpty()
            val tokens = mutableMapOf<String, DesignToken>()
            json.optJSONArray("tokens")?.let { array ->
                for (index in 0 until array.length()) {
                    val token = array.getJSONObject(index)
                    val modes = mutableMapOf<String, StyleValue>()
                    token.optJSONObject("modes")?.let { objectValue ->
                        for (key in objectValue.keys()) modes[key] = parseStyleValue(objectValue.getJSONObject(key))
                    }
                    tokens[token.getString("id")] = DesignToken(
                        id = token.getString("id"),
                        value = parseStyleValue(token.getJSONObject("value")),
                        modes = modes,
                    )
                }
            }
            val motion = json.optJSONArray("motion")?.let { array ->
                (0 until array.length()).map { index ->
                    val item = array.getJSONObject(index)
                    val trigger = item.optJSONObject("trigger") ?: JSONObject()
                    val easing = item.optJSONObject("easing") ?: JSONObject()
                    DuiMotion(
                        id = item.optString("id"),
                        target = item.getString("target"),
                        property = item.getString("property"),
                        triggerKind = trigger.optString("kind"),
                        triggerPhase = trigger.optString("phase").ifEmpty { null },
                        triggerCondition = parseCondition(trigger.optJSONObject("condition")),
                        from = parseStyleValue(item.getJSONObject("from")),
                        to = parseStyleValue(item.getJSONObject("to")),
                        durationMs = item.optDouble("durationMs", 0.0).toFloat(),
                        delayMs = item.optDouble("delayMs", 0.0).toFloat(),
                        easingKind = easing.optString("kind", "linear"),
                        easingPoints = easing.optJSONArray("points")?.let { points -> (0 until points.length()).map { points.getDouble(it).toFloat() } },
                        reducedMotion = item.optJSONObject("reducedMotion")?.let { reduced ->
                            ReducedMotion(reduced.optString("kind"), reduced.optJSONObject("value")?.let { parseStyleValue(it) })
                        },
                    )
                }
            }.orEmpty()
            return DuiModel(components, tokens, motion, parseDocumentStyle(json.optJSONObject("documentStyle")))
        }

        private fun parseDocumentStyle(json: JSONObject?): DocumentStyle? {
            if (json == null) return null
            val classes = mutableMapOf<String, List<ClassDisplay>>()
            json.optJSONObject("displayClasses")?.let { objectValue ->
                for (component in objectValue.keys()) {
                    val rows = objectValue.optJSONArray(component) ?: continue
                    classes[component] = (0 until rows.length()).map { index ->
                        val row = rows.getJSONObject(index)
                        ClassDisplay(row.getString("className"), parseDeclaration(row.getJSONObject("declaration")))
                    }
                }
            }
            return DocumentStyle(
                displayClasses = classes,
                root = json.optJSONObject("root")?.let { DocumentElementStyle(parseDeclarations(it.optJSONArray("style"))) },
                body = json.optJSONObject("body")?.let { DocumentElementStyle(parseDeclarations(it.optJSONArray("style"))) },
                rootFontSize = json.optJSONObject("rootFontSize")?.let { parseLength(it) },
                colorScheme = json.optString("colorScheme").ifEmpty { null },
            )
        }

        private fun parseDeclarations(array: JSONArray?): List<StyleDeclaration> =
            array?.let { values -> (0 until values.length()).map { parseDeclaration(values.getJSONObject(it)) } }.orEmpty()

        private fun parseDeclaration(json: JSONObject) = StyleDeclaration(
            property = json.getString("property"),
            value = parseStyleValue(json.getJSONObject("value")),
            whenCondition = parseCondition(json.optJSONObject("when")),
            fromSyntax = json.optJSONObject("from")?.optString("syntax")?.ifEmpty { null },
        )

        private fun parseCondition(json: JSONObject?): StyleCondition? {
            if (json == null) return null
            return StyleCondition(
                minWidth = json.optJSONObject("minWidth")?.let { parseLength(it) },
                maxWidth = json.optJSONObject("maxWidth")?.let { parseLength(it) },
                interaction = json.optString("interaction").ifEmpty { null },
                colorScheme = json.optString("colorScheme").ifEmpty { null },
                expr = json.optJSONObject("expr")?.let { parseExpr(it) },
                equals = if (json.has("equals")) JsonValue.parse(json.opt("equals")) else null,
                raw = json,
            )
        }

        private fun parseNode(json: JSONObject): DuiNode {
            val props = mutableMapOf<String, Expr>()
            json.optJSONObject("props")?.let { objectValue ->
                for (key in objectValue.keys()) props[key] = parseExpr(objectValue.getJSONObject(key))
            }
            return DuiNode(
                kind = json.getString("kind"),
                id = json.getString("id"),
                tag = json.optString("tag").ifEmpty { null },
                module = json.optString("module").ifEmpty { null },
                role = json.optString("role").ifEmpty { null },
                props = props,
                style = parseDeclarations(json.optJSONArray("style")),
                unresolvedStyle = json.optJSONArray("unresolvedStyle")?.let { array ->
                    (0 until array.length()).map { index ->
                        val entry = array.getJSONObject(index)
                        UnresolvedStyleEntry(entry.optString("syntax"), entry.optString("text"), entry.optString("reason"))
                    }
                }.orEmpty(),
                // Generated boxes are drawn as the first and last child of their element.
                children = listOfNotNull(json.optJSONObject("generatedBoxes")?.optJSONObject("before")?.let(::parseNode)) +
                    json.optJSONArray("children")?.let { array ->
                        (0 until array.length()).map { index -> parseNode(array.getJSONObject(index)) }
                    }.orEmpty() +
                    listOfNotNull(json.optJSONObject("generatedBoxes")?.optJSONObject("after")?.let(::parseNode)),
                parts = json.optJSONArray("parts")?.let { array ->
                    (0 until array.length()).map { index -> parseExpr(array.getJSONObject(index)) }
                }.orEmpty(),
                reason = json.optString("reason").ifEmpty { null },
                subject = json.optString("subject").ifEmpty { null },
            )
        }

        private fun parseExpr(json: JSONObject): Expr = when (val kind = json.getString("kind")) {
            "literal" -> Expr.Literal(JsonValue.parse(json.opt("value")))
            "viewportMatches" -> Expr.ViewportMatches(
                json.optJSONObject("minWidth")?.let { parseLength(it) },
                json.optJSONObject("maxWidth")?.let { parseLength(it) },
            )
            "unary" -> Expr.Unary(json.getString("operator"), parseExpr(json.getJSONObject("value")))
            "binary" -> Expr.Binary(json.getString("operator"), parseExpr(json.getJSONObject("left")), parseExpr(json.getJSONObject("right")))
            "conditional" -> Expr.Conditional(parseExpr(json.getJSONObject("condition")), parseExpr(json.getJSONObject("consequent")), parseExpr(json.getJSONObject("alternate")))
            "undefined" -> Expr.Undefined
            else -> Expr.Opaque(json.optString("text").ifEmpty { kind })
        }

        private fun parseLength(json: JSONObject) = LengthValue(json.getDouble("value").toFloat(), json.getString("unit"))

        private fun parseOptionalLength(json: JSONObject?, key: String): LengthValue? = json?.optJSONObject(key)?.let { parseLength(it) }

        private fun parseFillAxis(json: JSONObject?): FillAxisPosition = FillAxisPosition(
            alignment = json?.optDouble("alignment", 0.0)?.toFloat() ?: 0f,
            offset = json?.optJSONObject("offset")?.let { parseLength(it) },
        )

        private fun parseFillPosition(json: JSONObject?): FillPosition? = json?.let {
            FillPosition(parseFillAxis(it.optJSONObject("x")), parseFillAxis(it.optJSONObject("y")))
        }

        private fun parseFillStops(array: JSONArray?): List<FillStop> = array?.let { stops ->
            (0 until stops.length()).map { index ->
                val stop = stops.getJSONObject(index)
                FillStop(stop.getString("color"), parseOptionalLength(stop, "start"), parseOptionalLength(stop, "end"))
            }
        }.orEmpty()

        private fun parseFillPaint(json: JSONObject?): FillPaint {
            if (json == null) return FillPaint.Unsupported("missing")
            // The Compose shaders interpolate in sRGB along a fixed angle or extent.
            for (feature in listOf("interpolation", "corner", "radius")) {
                if (json.has(feature)) return FillPaint.Unsupported("${json.optString("kind")} with $feature")
            }
            return when (val kind = json.optString("kind")) {
                "solid" -> FillPaint.Solid(json.optString("color"))
                "linearGradient" -> FillPaint.LinearGradient(
                    angle = json.optDouble("angle", 0.0).toFloat(),
                    stops = parseFillStops(json.optJSONArray("stops")),
                    repeating = json.optBoolean("repeating", false),
                )
                "radialGradient" -> FillPaint.RadialGradient(
                    shape = json.optString("shape"),
                    extent = json.optString("extent"),
                    center = parseFillPosition(json.optJSONObject("center")) ?: FillPosition(FillAxisPosition(0.5f), FillAxisPosition(0.5f)),
                    stops = parseFillStops(json.optJSONArray("stops")),
                    repeating = json.optBoolean("repeating", false),
                )
                "conicGradient" -> FillPaint.ConicGradient(
                    fromAngle = json.optDouble("fromAngle", 0.0).toFloat(),
                    center = parseFillPosition(json.optJSONObject("center")) ?: FillPosition(FillAxisPosition(0.5f), FillAxisPosition(0.5f)),
                    stops = parseFillStops(json.optJSONArray("stops")),
                    repeating = json.optBoolean("repeating", false),
                )
                "image" -> {
                    val reference = json.optJSONObject("reference")
                    val referenceKind = reference?.optString("kind").orEmpty().ifEmpty { "unknown" }
                    val referenceText = reference?.optString("path")?.ifEmpty { null }
                        ?: reference?.optString("asset")?.ifEmpty { null }
                        ?: reference?.optString("url")?.ifEmpty { null }
                        ?: referenceKind
                    FillPaint.Image(referenceKind, referenceText)
                }
                else -> FillPaint.Unsupported(kind.ifEmpty { "unknown" })
            }
        }

        private fun parseFillLayers(json: JSONObject): StyleValue {
            val array = json.optJSONArray("layers") ?: return StyleValue.UnresolvedVal(json.toString(), "fillLayers value has no layers array", null)
            val layers = (0 until array.length()).map { index ->
                val layer = array.getJSONObject(index)
                val sizeJson = layer.optJSONObject("size")
                FillLayer(
                    paint = parseFillPaint(layer.optJSONObject("paint")),
                    size = sizeJson?.let {
                        FillSize(
                            kind = it.optString("kind", "auto"),
                            width = parseOptionalLength(it, "width"),
                            height = parseOptionalLength(it, "height"),
                        )
                    },
                    position = parseFillPosition(layer.optJSONObject("position")),
                    repeat = layer.optJSONObject("repeat")?.let { FillRepeat(it.optString("x", "repeat"), it.optString("y", "repeat")) },
                    clip = layer.optString("clip").ifEmpty { null },
                    origin = layer.optString("origin").ifEmpty { null },
                )
            }
            return StyleValue.FillLayersVal(FillLayersValue(layers))
        }

        private fun parseTrack(value: Any): GridTrack = when (value) {
            is String -> GridTrack(value)
            is JSONObject -> when {
                value.has("fr") -> GridTrack("fr", fr = value.getDouble("fr").toFloat())
                value.has("min") && value.has("max") -> GridTrack("minmax", min = parseTrack(value.get("min")), max = parseTrack(value.get("max")))
                value.has("value") && value.has("unit") -> GridTrack("length", length = parseLength(value))
                else -> GridTrack("auto")
            }
            else -> GridTrack("auto")
        }

        private fun parseStyleValue(json: JSONObject): StyleValue = when (json.getString("kind")) {
            "length" -> StyleValue.LengthVal(parseLength(json))
            "clamp" -> StyleValue.ClampVal(ClampValue(parseLength(json.getJSONObject("min")), parseLength(json.getJSONObject("preferred")), parseLength(json.getJSONObject("max"))))
            "color" -> StyleValue.ColorVal(json.getString("value"))
            "number" -> StyleValue.NumberVal(json.getDouble("value").toFloat())
            "keyword" -> StyleValue.KeywordVal(json.getString("value"))
            "unresolved" -> StyleValue.UnresolvedVal(json.getString("text"), json.getString("reason"), json.optJSONObject("refinement")?.let { parseStyleValue(it) })
            "fillLayers" -> parseFillLayers(json)
            "tracks" -> StyleValue.TracksVal(json.getJSONArray("tracks").let { array -> (0 until array.length()).map { parseTrack(array.get(it)) } })
            "transforms" -> StyleValue.TransformsVal(json.getJSONArray("operations").let { array ->
                (0 until array.length()).map { index ->
                    val operation = array.getJSONObject(index)
                    when {
                        operation.has("translate") -> operation.getJSONObject("translate").let { translate -> TransformOperation("translate", xLength = parseLength(translate.getJSONObject("x")), yLength = parseLength(translate.getJSONObject("y"))) }
                        operation.has("scale") -> operation.getJSONObject("scale").let { scale -> TransformOperation("scale", xNumber = scale.getDouble("x").toFloat(), yNumber = scale.getDouble("y").toFloat()) }
                        else -> TransformOperation("rotate", degrees = operation.getJSONObject("rotate").getDouble("degrees").toFloat())
                    }
                }
            })
            "token" -> StyleValue.TokenVal(json.getString("token"), json.optJSONObject("resolved")?.let { parseStyleValue(it) })
            "fontFeatures" -> StyleValue.UnresolvedVal(json.toString(), "this renderer does not apply font shaping features", null)
            "fontVariationAxes" -> StyleValue.UnresolvedVal(json.toString(), "this renderer does not apply font variation axes", null)
            else -> StyleValue.UnresolvedVal(json.toString(), "unknown style value kind", null)
        }
    }
}
