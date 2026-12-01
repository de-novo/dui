package sh.dui.render

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.Canvas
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
    Canvas(modifier = Modifier.fillMaxSize()) {
        val component = model.components.firstOrNull { it.id == componentId } ?: model.components.first()
        val engine = DuiLayoutEngine(model, environment, size.width, size.height)
        val frame = engine.layout(component.root)
        drawDuiFrame(frame, environment)
    }
}
