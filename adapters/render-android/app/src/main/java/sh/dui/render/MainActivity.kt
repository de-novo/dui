package sh.dui.render

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.padding
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.foundation.layout.requiredWidth
import androidx.compose.foundation.layout.requiredHeight
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Text
import androidx.compose.ui.Alignment
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import java.io.File
import org.json.JSONObject

class MainActivity : ComponentActivity() {
    private var requestedComponentId by mutableStateOf<String?>(null)
    private var requestedEnvironment by mutableStateOf<RenderEnvironment?>(null)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        WindowCompat.setDecorFitsSystemWindows(window, false)
        WindowInsetsControllerCompat(window, window.decorView).apply {
            hide(WindowInsetsCompat.Type.systemBars())
            systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        }
        val modelPath = intent.getStringExtra("model") ?: "/data/local/tmp/dui-render-cells.json"
        requestedComponentId = intent.getStringExtra("component")
        val modelText = File(modelPath).readText()
        val model = DuiModel.parse(JSONObject(modelText))
        requestedEnvironment = environmentFrom(intent)
        setContent {
            requestedEnvironment?.let { environment ->
                DuiScene(model, requestedComponentId, environment)
            }
        }
    }

    private fun environmentFrom(intent: Intent): RenderEnvironment = RenderEnvironment(
        density = resources.displayMetrics.density,
        fontScale = resources.configuration.fontScale,
        interaction = intent.getStringExtra("interaction"),
        colorScheme = intent.getStringExtra("colorScheme") ?: "light",
        triggerActive = intent.getBooleanExtra("triggerActive", true),
        motionTimeMs = intent.getFloatExtra("motionTimeMs", 0f),
        motionProgress = intent.getFloatExtra("motionProgress", 1f),
        scrollOffset = intent.getFloatExtra("scrollOffset", 0f),
    )

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        requestedComponentId = intent.getStringExtra("component")
        requestedEnvironment = environmentFrom(intent)
    }
}

@Composable
fun DuiScene(model: DuiModel, componentId: String?, environment: RenderEnvironment) {
    val context = LocalContext.current
    SideEffect {
        File(context.filesDir, "render-ready").writeText(componentId.orEmpty())
    }
    val component = model.components.firstOrNull { it.id == componentId } ?: model.components.first()
    // CSS root-background propagation: the root element background paints the canvas.
    val rootStyle = DuiLayoutEngine(model, environment, 0f, 0f).computedStyle(component.root, ComputedStyle(emptyMap(), emptyList()))
    val canvas = colorOf(rootStyle, "background") ?: Color.White
    val containerSize = LocalWindowInfo.current.containerSize
    Box(modifier = Modifier.fillMaxSize().background(canvas)) {
        NativeDuiNode(component.root, model, environment, null, containerSize.width.toFloat(), containerSize.height.toFloat())
    }
}

private fun keywordOf(style: ComputedStyle, property: String): String? =
    (style.values[property] as? StyleValue.KeywordVal)?.value

private fun colorOf(style: ComputedStyle, property: String): Color? {
    val value = (style.values[property] as? StyleValue.ColorVal)?.value ?: return null
    return runCatching { Color(android.graphics.Color.parseColor(value)) }.getOrNull()
}

private fun numberOf(style: ComputedStyle, property: String): Float? =
    (style.values[property] as? StyleValue.NumberVal)?.value

private fun lengthPx(value: StyleValue?, horizontalBase: Float, verticalBase: Float, width: Float, height: Float, environment: RenderEnvironment, property: String): Float? {
    if (value is StyleValue.ClampVal) {
        fun part(length: LengthValue) = lengthPx(StyleValue.LengthVal(length), horizontalBase, verticalBase, width, height, environment, property) ?: 0f
        val preferred = part(value.value.preferred)
        return preferred.coerceIn(part(value.value.min), part(value.value.max))
    }
    val length = (value as? StyleValue.LengthVal)?.value ?: return null
    return when (length.unit) {
        "px", "dp" -> length.value * environment.density
        "sp" -> length.value * environment.density * environment.fontScale
        "pt" -> length.value * 96f / 72f
        "rem", "em" -> length.value * 16f
        "percent" -> (if (property == "height") verticalBase else horizontalBase) * length.value / 100f
        "vw", "svw", "lvw", "dvw" -> width * length.value / 100f
        "vh", "svh", "lvh", "dvh" -> height * length.value / 100f
        "vmin" -> minOf(width, height) * length.value / 100f
        "vmax" -> maxOf(width, height) * length.value / 100f
        else -> null
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun NativeDuiNode(node: DuiNode, model: DuiModel, environment: RenderEnvironment, parentStyle: ComputedStyle?, horizontalBase: Float, verticalBase: Float) {
    val windowInfo = LocalWindowInfo.current
    val viewportWidth = windowInfo.containerSize.width.toFloat()
    val viewportHeight = windowInfo.containerSize.height.toFloat()
    val style = DuiLayoutEngine(model, environment, viewportWidth, viewportHeight).computedStyle(node, parentStyle ?: ComputedStyle(emptyMap(), emptyList()))
    if (keywordOf(style, "display") == "none") return
    fun dimension(property: String): Float? {
        val value = style.values[property]
        return lengthPx(value, horizontalBase, verticalBase, viewportWidth, viewportHeight, environment, property)
    }
    var modifier: Modifier = Modifier
    val marginLeft = dimension("marginStart") ?: 0f
    val marginRight = dimension("marginEnd") ?: 0f
    val marginTop = dimension("marginTop") ?: 0f
    val marginBottom = dimension("marginBottom") ?: 0f
    if (marginLeft + marginRight + marginTop + marginBottom > 0f) {
        modifier = modifier.padding(start = marginLeft.dp, end = marginRight.dp, top = marginTop.dp, bottom = marginBottom.dp)
    }
    val width = dimension("width") ?: when (keywordOf(style, "width")) {
        "fill", "auto" -> horizontalBase
        "fit" -> 0f
        else -> if (node.kind == "element" || node.kind == "layer") horizontalBase else null
    }
    val height = dimension("height") ?: when (keywordOf(style, "height")) {
        "fill" -> verticalBase
        "fit" -> 0f
        else -> null
    }
    fun borderWidth(edge: String): Float = dimension(edge) ?: dimension("borderWidth") ?: 0f
    val borderLeft = borderWidth("borderLeftWidth")
    val borderRight = borderWidth("borderRightWidth")
    val borderTop = borderWidth("borderTopWidth")
    val borderBottom = borderWidth("borderBottomWidth")
    val paddingLeft = dimension("paddingStart") ?: 0f
    val paddingRight = dimension("paddingEnd") ?: 0f
    val paddingTop = dimension("paddingTop") ?: 0f
    val paddingBottom = dimension("paddingBottom") ?: 0f
    val opacity = (numberOf(style, "opacity") ?: 1f).coerceIn(0f, 1f)
    if (width != null) modifier = modifier.requiredWidth((width + borderLeft + borderRight + paddingLeft + paddingRight).dp)
    if (height != null) modifier = modifier.requiredHeight((height + borderTop + borderBottom + paddingTop + paddingBottom).dp)
    val totalWidth = width?.plus(borderLeft + borderRight + paddingLeft + paddingRight + marginLeft + marginRight)
    val totalHeight = height?.plus(borderTop + borderBottom + paddingTop + paddingBottom + marginTop + marginBottom)
    val overflowX = if (totalWidth != null && totalWidth > horizontalBase) kotlin.math.floor((totalWidth - horizontalBase) / 2f) else 0f
    val overflowY = if (totalHeight != null && totalHeight > verticalBase) kotlin.math.floor((totalHeight - verticalBase) / 2f) else 0f
    if (overflowX != 0f || overflowY != 0f) modifier = modifier.offset(x = overflowX.dp, y = overflowY.dp)
    colorOf(style, "background")?.let { modifier = modifier.background(it.copy(alpha = it.alpha * opacity)) }
    if (borderLeft + borderRight + borderTop + borderBottom > 0f) {
        fun edgeColor(edge: String, fallback: String) = colorOf(style, edge) ?: colorOf(style, fallback) ?: Color.Black
        modifier = modifier.drawBehind {
            if (borderTop > 0f) drawRect(edgeColor("borderTopColor", "borderColor"), Offset.Zero, Size(size.width, borderTop))
            if (borderBottom > 0f) drawRect(edgeColor("borderBottomColor", "borderColor"), Offset(0f, size.height - borderBottom), Size(size.width, borderBottom))
            if (borderLeft > 0f) drawRect(edgeColor("borderLeftColor", "borderColor"), Offset(0f, borderTop), Size(borderLeft, (size.height - borderTop - borderBottom).coerceAtLeast(0f)))
            if (borderRight > 0f) drawRect(edgeColor("borderRightColor", "borderColor"), Offset(size.width - borderRight, borderTop), Size(borderRight, (size.height - borderTop - borderBottom).coerceAtLeast(0f)))
        }
        modifier = modifier.padding(start = borderLeft.dp, end = borderRight.dp, top = borderTop.dp, bottom = borderBottom.dp)
    }
    if (paddingLeft + paddingRight + paddingTop + paddingBottom > 0f) {
        modifier = modifier.padding(start = paddingLeft.dp, end = paddingRight.dp, top = paddingTop.dp, bottom = paddingBottom.dp)
    }

    if (node.kind == "text") {
        Text(node.text.orEmpty(), modifier = modifier, color = colorOf(style, "color") ?: Color.Black, fontSize = 16.sp)
        return
    }
    if (node.kind == "placeholder" || node.kind == "unsupported") {
        val label = node.placeholderReason ?: node.kind
        Box(
            modifier = modifier
                .defaultMinSize(minHeight = 44.dp)
                .background(Color(0xFFFFF7ED))
                .border(1.dp, Color(0xFFD97706))
                .padding(6.dp),
        ) {
            Text(label, color = Color(0xFF9A3412), fontSize = 10.sp)
        }
        return
    }

    val direction = keywordOf(style, "direction") ?: "column"
    val justify = keywordOf(style, "justifyContent") ?: "start"
    val align = keywordOf(style, "alignItems") ?: "start"
    fun gapDimension(property: String, base: Float): Float? {
        val raw = style.values[property] ?: style.values["gap"] ?: return null
        if (raw is StyleValue.LengthVal && raw.value.unit == "percent") return base * raw.value.value / 100f
        return lengthPx(raw, horizontalBase, verticalBase, viewportWidth, viewportHeight, environment, property)
    }
    val columnGap = gapDimension("columnGap", width ?: horizontalBase) ?: 0f
    val rowGap = gapDimension("rowGap", height ?: verticalBase) ?: 0f
    val horizontalArrangement = when (justify) {
        "center" -> Arrangement.Center
        "end" -> Arrangement.End
        "spaceBetween" -> Arrangement.SpaceBetween
        "spaceAround" -> Arrangement.SpaceAround
        "spaceEvenly" -> Arrangement.SpaceEvenly
        else -> if (columnGap > 0f) Arrangement.spacedBy(columnGap.dp) else Arrangement.Start
    }
    val verticalArrangement = when (justify) {
        "center" -> Arrangement.Center
        "end" -> Arrangement.Bottom
        "spaceBetween" -> Arrangement.SpaceBetween
        "spaceAround" -> Arrangement.SpaceAround
        "spaceEvenly" -> Arrangement.SpaceEvenly
        else -> if (rowGap > 0f) Arrangement.spacedBy(rowGap.dp) else Arrangement.Top
    }
    val horizontalAlignment = when (align) {
        "center" -> Alignment.CenterHorizontally
        "end" -> Alignment.End
        else -> Alignment.Start
    }
    val verticalAlignment = when (align) {
        "center" -> Alignment.CenterVertically
        "end" -> Alignment.Bottom
        else -> Alignment.Top
    }
    val content: @Composable () -> Unit = {
        for (child in node.children) {
            NativeDuiNode(child, model, environment, style, width ?: horizontalBase, height ?: verticalBase)
        }
    }
    when {
        direction == "overlay" -> Box(modifier = modifier) { content() }
        direction == "row" && keywordOf(style, "wrap") == "wrap" -> FlowRow(modifier = modifier, horizontalArrangement = horizontalArrangement, verticalArrangement = Arrangement.spacedBy(rowGap.dp)) { content() }
        direction == "row" && columnGap > 0f -> Box(modifier = modifier) {
            Row(modifier = Modifier.fillMaxHeight().wrapContentWidth(Alignment.Start, unbounded = true), horizontalArrangement = horizontalArrangement, verticalAlignment = verticalAlignment) { content() }
        }
        direction == "row" -> Row(modifier = modifier, horizontalArrangement = horizontalArrangement, verticalAlignment = verticalAlignment) { content() }
        else -> Column(modifier = modifier, verticalArrangement = verticalArrangement, horizontalAlignment = horizontalAlignment) { content() }
    }
}
