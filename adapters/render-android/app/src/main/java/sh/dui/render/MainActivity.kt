package sh.dui.render

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.Canvas
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import java.io.File
import org.json.JSONObject

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val modelPath = intent.getStringExtra("model") ?: "/data/local/tmp/dui-render-cells.json"
        val componentId = intent.getStringExtra("component")
        val modelText = File(modelPath).readText()
        val model = DuiModel.parse(JSONObject(modelText))
        val environment = RenderEnvironment(
            density = resources.displayMetrics.density,
            fontScale = resources.configuration.fontScale,
            interaction = intent.getStringExtra("interaction"),
            colorScheme = intent.getStringExtra("colorScheme") ?: "light",
            triggerActive = intent.getBooleanExtra("triggerActive", true),
            motionTimeMs = intent.getFloatExtra("motionTimeMs", 0f),
            motionProgress = intent.getFloatExtra("motionProgress", 1f),
            scrollOffset = intent.getFloatExtra("scrollOffset", 0f),
        )
        setContent {
            DuiScene(model, componentId, environment)
        }
    }
}

@Composable
fun DuiScene(model: DuiModel, componentId: String?, environment: RenderEnvironment) {
    Canvas(modifier = Modifier.fillMaxSize()) {
        val component = model.components.firstOrNull { it.id == componentId } ?: model.components.first()
        val engine = DuiLayoutEngine(model, environment, size.width, size.height)
        val frame = engine.layout(component.root)
        drawDuiFrame(frame, environment)
    }
}
