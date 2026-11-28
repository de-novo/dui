package sh.dui.fieldreplay

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.InlineTextContent
import androidx.compose.foundation.text.appendInlineContent
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextField
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.text.Placeholder
import androidx.compose.ui.text.PlaceholderVerticalAlign
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.intl.LocaleList
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import org.json.JSONArray
import org.json.JSONObject

internal class ReplayHolder {
    var tick by mutableIntStateOf(0)
    var operation by mutableStateOf("")
    var fieldsJson by mutableStateOf("{}")
    var visualsJson by mutableStateOf("{}")
    var logicalW by mutableIntStateOf(390)
    var logicalH by mutableIntStateOf(844)
    var mark by mutableStateOf<ImageBitmap?>(null)
    val placed = linkedMapOf<String, IntArray>()
    var clicks by mutableIntStateOf(0)
    var hold by mutableStateOf<String?>(null)
    var composeUsed: List<String> = emptyList()
}

private val LocalInk = compositionLocalOf { Color.Unspecified }

@Composable
internal fun ComposeReference(holder: ReplayHolder) {
    val fields = PlanFields(JSONObject(holder.fieldsJson))
    val visuals = JSONObject(holder.visualsJson)
    holder.hold = null
    Box(Modifier.requiredSize(holder.logicalW.dp, holder.logicalH.dp).background(Color.White)) {
        when (holder.operation) {
            "Column" -> Block(fields, visuals, holder.placed)
            "AnnotatedString" -> Inline(fields, visuals, holder.placed)
            "Row" -> Axis(fields, visuals, holder.placed)
            "Grid" -> holder.hold = "held: pinned BOM 2024.10.01 foundation has no non-lazy Grid. The lazy grid composable is a different operation and is not drawn."
            "Text" -> Run(fields, visuals, holder.placed)
            "Image" -> holder.mark?.let { Fit(fields, visuals, it, holder.placed) }
            "TextField" -> MaterialTheme { Edit(fields, visuals, holder.placed) }
            "Button" -> MaterialTheme { Action(fields, visuals, holder) }
            "verticalScroll" -> Scroll(fields, visuals, holder.placed)
            "Modifier.chain" -> Chain(fields, visuals, holder.placed)
            "CompositionLocal" -> ThemeInk(fields, visuals, holder.placed)
            "Dp" -> Length(fields, visuals, holder.placed)
            "Modifier.zIndex" -> Depth(fields, visuals, holder.placed)
            else -> if (holder.operation.isNotEmpty()) holder.hold = "no compose reference for ${holder.operation}"
        }
    }
    holder.composeUsed = fields.used.toList()
}

@Composable
private fun Block(fields: PlanFields, visuals: JSONObject, placed: MutableMap<String, IntArray>) {
    val origin = visuals.getJSONObject("origin")
    Column(
        Modifier.offset(origin.getDouble("x").dp, origin.getDouble("y").dp),
        verticalArrangement = Arrangement.spacedBy(fields.int("spacing").dp),
    ) {
        Nodes(fields.array("children"), visuals, placed)
    }
}

@Composable
private fun Nodes(children: JSONArray, visuals: JSONObject, placed: MutableMap<String, IntArray>) {
    val nodes = visuals.getJSONObject("nodes")
    for (index in 0 until children.length()) {
        val name = children.getString(index)
        NodeView(name, nodes.getJSONObject(name), placed)
    }
}

@Composable
private fun NodeView(name: String, spec: JSONObject, placed: MutableMap<String, IntArray>) {
    val color = Color(androidColor(spec.getString("color")))
    when (spec.getString("kind")) {
        "text" -> BasicText(
            spec.getString("text"),
            Modifier.width(spec.getDouble("width").dp).onGloballyPositioned { placed[name] = placedRect(it.boundsInRoot()) },
            style = TextStyle(color = color, fontSize = spec.getDouble("sizeSp").sp),
        )
        else -> Box(
            Modifier.size(spec.getDouble("width").dp, spec.getDouble("height").dp).background(color)
                .onGloballyPositioned { placed[name] = placedRect(it.boundsInRoot()) },
        )
    }
}

@Composable
private fun Inline(fields: PlanFields, visuals: JSONObject, placed: MutableMap<String, IntArray>) {
    val runs = fields.array("runs")
    val direction = if (fields.string("direction") == "rtl") LayoutDirection.Rtl else LayoutDirection.Ltr
    val token = visuals.getString("inlineToken")
    val inline = visuals.getJSONObject("inline")
    val text = buildAnnotatedString {
        for (index in 0 until runs.length()) {
            val part = runs.getString(index)
            if (part == token) appendInlineContent(token) else append(part)
        }
    }
    val origin = visuals.getJSONObject("origin")
    CompositionLocalProvider(LocalLayoutDirection provides direction) {
        BasicText(
            text,
            Modifier.offset(origin.getDouble("x").dp, origin.getDouble("y").dp).width(visuals.getDouble("width").dp)
                .onGloballyPositioned { placed["runs"] = placedRect(it.boundsInRoot()) },
            style = TextStyle(color = Color(androidColor(visuals.getString("color"))), fontSize = visuals.getDouble("textSizeSp").sp),
            inlineContent = mapOf(
                token to InlineTextContent(
                    Placeholder(inline.getDouble("width").sp, inline.getDouble("height").sp, PlaceholderVerticalAlign.Center),
                ) {
                    Box(Modifier.size(inline.getDouble("width").dp, inline.getDouble("height").dp).background(Color(androidColor(inline.getString("color")))))
                },
            ),
        )
    }
}

@Composable
private fun Axis(fields: PlanFields, visuals: JSONObject, placed: MutableMap<String, IntArray>) {
    val origin = visuals.getJSONObject("origin")
    val spacing = fields.int("spacing")
    val children = fields.array("children")
    val modifier = Modifier.offset(origin.getDouble("x").dp, origin.getDouble("y").dp).width(visuals.getJSONObject("row").getDouble("width").dp)
    if (fields.string("axis") == "horizontal") {
        Row(modifier, horizontalArrangement = Arrangement.spacedBy(spacing.dp)) { Nodes(children, visuals, placed) }
    } else {
        Column(modifier, verticalArrangement = Arrangement.spacedBy(spacing.dp)) { Nodes(children, visuals, placed) }
    }
}

@Composable
private fun Run(fields: PlanFields, visuals: JSONObject, placed: MutableMap<String, IntArray>) {
    val font = fields.obj("font")
    val direction = if (fields.string("direction") == "rtl") LayoutDirection.Rtl else LayoutDirection.Ltr
    val origin = visuals.getJSONObject("origin")
    CompositionLocalProvider(LocalLayoutDirection provides direction) {
        BasicText(
            fields.string("text"),
            Modifier.offset(origin.getDouble("x").dp, origin.getDouble("y").dp).width(visuals.getDouble("measureWidth").dp)
                .onGloballyPositioned { placed["run"] = placedRect(it.boundsInRoot()) },
            style = TextStyle(
                color = Color(androidColor(visuals.getString("color"))),
                fontSize = font.getDouble("sizeSp").sp,
                localeList = LocaleList(fields.string("language")),
            ),
        )
    }
}

@Composable
private fun Fit(fields: PlanFields, visuals: JSONObject, mark: ImageBitmap, placed: MutableMap<String, IntArray>) {
    val frame = visuals.getJSONObject("frame")
    val origin = visuals.getJSONObject("origin")
    fields.string("asset")
    fields.obj("intrinsicSize")
    Image(
        bitmap = mark,
        contentDescription = null,
        contentScale = when (fields.string("fit")) {
            "crop" -> ContentScale.Crop
            "fit" -> ContentScale.Fit
            "fill" -> ContentScale.FillBounds
            else -> ContentScale.None
        },
        modifier = Modifier.offset(origin.getDouble("x").dp, origin.getDouble("y").dp)
            .size(frame.getDouble("width").dp, frame.getDouble("height").dp)
            .onGloballyPositioned { placed["image"] = placedRect(it.boundsInRoot()) },
    )
}

@Composable
private fun Edit(fields: PlanFields, visuals: JSONObject, placed: MutableMap<String, IntArray>) {
    val frame = visuals.getJSONObject("frame")
    val origin = visuals.getJSONObject("origin")
    TextField(
        value = fields.string("value"),
        onValueChange = {},
        enabled = fields.bool("enabled"),
        placeholder = { Text(fields.string("hint")) },
        textStyle = TextStyle(fontSize = visuals.getDouble("sizeSp").sp),
        modifier = Modifier.offset(origin.getDouble("x").dp, origin.getDouble("y").dp)
            .size(frame.getDouble("width").dp, frame.getDouble("height").dp)
            .onGloballyPositioned { placed["field"] = placedRect(it.boundsInRoot()) },
    )
}

@Composable
private fun Action(fields: PlanFields, visuals: JSONObject, holder: ReplayHolder) {
    val frame = visuals.getJSONObject("frame")
    val origin = visuals.getJSONObject("origin")
    val label = fields.string("label")
    fields.string("action")
    Button(
        onClick = { holder.clicks += 1 },
        enabled = fields.bool("enabled"),
        modifier = Modifier.offset(origin.getDouble("x").dp, origin.getDouble("y").dp)
            .size(frame.getDouble("width").dp, frame.getDouble("height").dp)
            .onGloballyPositioned { holder.placed["button"] = placedRect(it.boundsInRoot()) },
    ) {
        Text(label)
    }
}

@Composable
private fun Scroll(fields: PlanFields, visuals: JSONObject, placed: MutableMap<String, IntArray>) {
    val offset = fields.int("offset")
    val axis = fields.string("axis")
    fields.obj("content")
    val outerOrigin = visuals.getJSONObject("outerOrigin")
    val outer = visuals.getJSONObject("outer")
    val port = visuals.getJSONObject("port")
    Box(
        Modifier.offset(outerOrigin.getDouble("x").dp, outerOrigin.getDouble("y").dp)
            .size(outer.getDouble("width").dp, outer.getDouble("height").dp)
            .clipToBounds()
            .onGloballyPositioned { placed["outer"] = placedRect(it.boundsInRoot()) },
    ) {
        key(axis, offset) {
            val state = rememberScrollState(offset)
            val modifier = Modifier.offset(port.getDouble("x").dp, port.getDouble("y").dp)
                .size(port.getDouble("width").dp, port.getDouble("height").dp)
                .onGloballyPositioned { placed["port"] = placedRect(it.boundsInRoot()) }
            val stripes = @Composable {
                Stripe(visuals.getJSONObject("head"))
                Stripe(visuals.getJSONObject("tail"))
            }
            if (axis == "horizontal") Row(modifier.horizontalScroll(state)) { stripes() } else Column(modifier.verticalScroll(state)) { stripes() }
        }
    }
}

@Composable
private fun Stripe(spec: JSONObject) {
    Box(Modifier.size(spec.getDouble("width").dp, spec.getDouble("height").dp).background(Color(androidColor(spec.getString("color")))))
}

@Composable
private fun Chain(fields: PlanFields, visuals: JSONObject, placed: MutableMap<String, IntArray>) {
    val declarations = fields.array("declarations")
    fields.string("scope")
    val origin = visuals.getJSONObject("origin")
    val frame = visuals.getJSONObject("frame")
    var modifier: Modifier = Modifier.offset(origin.getDouble("x").dp, origin.getDouble("y").dp)
        .size(frame.getDouble("width").dp, frame.getDouble("height").dp)
    val pad = visuals.getDouble("padding").dp
    val color = Color(androidColor(visuals.getString("background")))
    for (index in 0 until declarations.length()) {
        modifier = when (declarations.getString(index)) {
            "background" -> modifier.background(color)
            "padding" -> modifier.padding(pad)
            else -> modifier
        }
    }
    Box(modifier.onGloballyPositioned { placed["card"] = placedRect(it.boundsInRoot()) })
}

@Composable
private fun ThemeInk(fields: PlanFields, visuals: JSONObject, placed: MutableMap<String, IntArray>) {
    fields.string("property")
    val policy = fields.string("policy")
    val inherited = Color(androidColor(fields.string("inheritedValue")))
    val fallback = Color(androidColor(visuals.getString("composeDefault")))
    val origin = visuals.getJSONObject("origin")
    val swatch = visuals.getJSONObject("swatch")
    when (policy) {
        "provided" -> CompositionLocalProvider(LocalInk provides inherited) {
            InkSwatch("provided", origin.getDouble("x"), origin.getDouble("y"), swatch, fallback, placed)
            InkSwatch("sibling", origin.getDouble("x"), visuals.getDouble("siblingY"), swatch, fallback, placed)
        }
        "provided-or-default" -> {
            CompositionLocalProvider(LocalInk provides inherited) {
                InkSwatch("provided", origin.getDouble("x"), origin.getDouble("y"), swatch, fallback, placed)
            }
            InkSwatch("sibling", origin.getDouble("x"), visuals.getDouble("siblingY"), swatch, fallback, placed)
        }
        else -> {
            InkSwatch("provided", origin.getDouble("x"), origin.getDouble("y"), swatch, fallback, placed)
            InkSwatch("sibling", origin.getDouble("x"), visuals.getDouble("siblingY"), swatch, fallback, placed)
        }
    }
}

@Composable
private fun InkSwatch(name: String, x: Double, y: Double, swatch: JSONObject, fallback: Color, placed: MutableMap<String, IntArray>) {
    val ink = LocalInk.current
    Box(
        Modifier.offset(x.dp, y.dp).size(swatch.getDouble("width").dp, swatch.getDouble("height").dp)
            .background(if (ink == Color.Unspecified) fallback else ink)
            .onGloballyPositioned { placed[name] = placedRect(it.boundsInRoot()) },
    )
}

@Composable
private fun Length(fields: PlanFields, visuals: JSONObject, placed: MutableMap<String, IntArray>) {
    val value = fields.int("value")
    val unit = fields.string("unit")
    val reference = fields.string("reference")
    val measure = visuals.getJSONObject("measures").getJSONObject(reference)
    val childWidth = if (unit == "percent") measure.getInt("width") * value / 100.0 else 0.0
    val origin = visuals.getJSONObject("origin")
    val child = visuals.getJSONObject("child")
    Box(
        Modifier.offset(origin.getDouble("x").dp, origin.getDouble("y").dp)
            .size(measure.getDouble("width").dp, measure.getDouble("height").dp)
            .onGloballyPositioned { placed["parent"] = placedRect(it.boundsInRoot()) },
    ) {
        Box(
            Modifier.size(childWidth.dp, child.getDouble("height").dp).background(Color(androidColor(child.getString("color"))))
                .onGloballyPositioned { placed["child"] = placedRect(it.boundsInRoot()) },
        )
    }
    val witness = visuals.getJSONObject("witness")
    key(value, unit, reference) {
        Box(
            Modifier.offset(witness.getDouble("x").dp, witness.getDouble("y").dp)
                .size(witness.getDouble("width").dp, witness.getDouble("height").dp)
                .background(Color(androidColor(witness.getString("color"))))
                .onGloballyPositioned { placed["witness"] = placedRect(it.boundsInRoot()) },
        )
    }
}

@Composable
private fun Depth(fields: PlanFields, visuals: JSONObject, placed: MutableMap<String, IntArray>) {
    val children = fields.array("children")
    val depth = fields.obj("depth")
    val stage = visuals.getJSONObject("stage")
    Box(Modifier.offset(stage.getDouble("x").dp, stage.getDouble("y").dp).size(stage.getDouble("width").dp, stage.getDouble("height").dp)) {
        for (index in 0 until children.length()) {
            when (children.getString(index)) {
                "group" -> {
                    val group = visuals.getJSONObject("group")
                    val inner = visuals.getJSONObject("inner")
                    Box(
                        Modifier.offset(group.getDouble("x").dp, group.getDouble("y").dp)
                            .size(group.getDouble("width").dp, group.getDouble("height").dp)
                            .zIndex(depth.getDouble("group").toFloat())
                            .onGloballyPositioned { placed["group"] = placedRect(it.boundsInRoot()) },
                    ) {
                        Box(
                            Modifier.size(inner.getDouble("width").dp, inner.getDouble("height").dp)
                                .zIndex(depth.getDouble("inner").toFloat())
                                .background(Color(androidColor(inner.getString("color"))))
                                .onGloballyPositioned { placed["inner"] = placedRect(it.boundsInRoot()) },
                        )
                    }
                }
                "outer" -> {
                    val outer = visuals.getJSONObject("outer")
                    Box(
                        Modifier.offset(outer.getDouble("x").dp, outer.getDouble("y").dp)
                            .size(outer.getDouble("width").dp, outer.getDouble("height").dp)
                            .zIndex(depth.getDouble("outer").toFloat())
                            .background(Color(androidColor(outer.getString("color"))))
                            .onGloballyPositioned { placed["outer"] = placedRect(it.boundsInRoot()) },
                    )
                }
            }
        }
    }
}
