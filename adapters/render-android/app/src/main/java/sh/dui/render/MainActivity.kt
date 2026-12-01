package sh.dui.render

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Text
import androidx.compose.ui.Alignment
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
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
    Box(modifier = Modifier.fillMaxSize().background(Color.White)) {
        NativeDuiNode(component.root, model, environment, null, 320f, 180f)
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

@Composable
private fun NativeDuiNode(node: DuiNode, model: DuiModel, environment: RenderEnvironment, parentStyle: ComputedStyle?, horizontalBase: Float, verticalBase: Float) {
    val configuration = LocalConfiguration.current
    val viewportWidth = configuration.screenWidthDp.toFloat()
    val viewportHeight = configuration.screenHeightDp.toFloat()
    val style = DuiLayoutEngine(model, environment, viewportWidth, viewportHeight).computedStyle(node, parentStyle ?: ComputedStyle(emptyMap(), emptyList()))
    if (keywordOf(style, "display") == "none") return
    fun dimension(property: String): Float? {
        val value = style.values[property]
        return lengthPx(value, horizontalBase, verticalBase, viewportWidth, viewportHeight, environment, property)
    }
    var modifier: Modifier = Modifier
    val width = dimension("width") ?: when (keywordOf(style, "width")) {
        "fill" -> horizontalBase
        "fit" -> 0f
        else -> null
    }
    val height = dimension("height") ?: when (keywordOf(style, "height")) {
        "fill" -> verticalBase
        "fit" -> 0f
        else -> null
    }
    if (width != null) modifier = modifier.width(width.dp)
    if (height != null) modifier = modifier.height(height.dp)
    colorOf(style, "background")?.let { modifier = modifier.background(it) }
    numberOf(style, "opacity")?.let { modifier = modifier.alpha(it.coerceIn(0f, 1f)) }

    if (node.kind == "text") {
        Text(node.text.orEmpty(), modifier = modifier, color = colorOf(style, "color") ?: Color.Black, fontSize = 16.sp)
        return
    }

    val direction = keywordOf(style, "direction") ?: "column"
    val justify = keywordOf(style, "justifyContent") ?: "start"
    val align = keywordOf(style, "alignItems") ?: "start"
    val columnGap = dimension("columnGap") ?: dimension("gap") ?: 0f
    val rowGap = dimension("rowGap") ?: dimension("gap") ?: 0f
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
        direction == "row" -> Row(modifier = modifier, horizontalArrangement = horizontalArrangement, verticalAlignment = verticalAlignment) { content() }
        else -> Column(modifier = modifier, verticalArrangement = verticalArrangement, horizontalAlignment = horizontalAlignment) { content() }
    }
}
