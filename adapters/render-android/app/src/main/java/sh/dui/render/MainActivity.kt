package sh.dui.render

import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.util.Log
import android.view.WindowInsets
import android.view.WindowInsetsController
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import org.json.JSONObject
import java.io.File

class MainActivity : ComponentActivity() {
    private var reloadTrigger by mutableIntStateOf(0)
    private var modelState by mutableStateOf<DuiModel?>(null)
    private var renderEnvironment by mutableStateOf(RenderEnvironment(390f, 844f))
    private var componentId by mutableStateOf<String?>(null)
    private var unresolvedLabels by mutableStateOf(true)
    private var exportFrames by mutableStateOf(false)
    private var layoutTreeState by mutableStateOf<SharedLayoutTree?>(null)
    private var glyphCoverageProbe by mutableStateOf(false)
    private val frameStore = FrameStore()
    private val sharedDiagnostics = SharedDiagnostics()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        actionBar?.hide()
        hideSystemBars()
        loadFromIntent(intent)
        setContent {
            val ignored = reloadTrigger
            val model = modelState
            val environment = renderEnvironment
            if (model != null) {
                val selected = model.components.firstOrNull { it.id == componentId || it.name == componentId } ?: model.components.firstOrNull()
                val selectedModel = if (selected != null && selected !== model.components.firstOrNull()) {
                    DuiModel(listOf(selected), model.tokens, model.motion, model.documentStyle)
                } else model
                val sharedTree = layoutTreeState
                if (sharedTree != null) {
                    DuiSharedLayoutScene(
                        selectedModel,
                        sharedTree,
                        environment,
                        unresolvedLabels,
                        if (exportFrames) frameStore else null,
                        sharedDiagnostics,
                        glyphCoverageProbe,
                    )
                } else {
                    DuiExpandedScene(selectedModel, environment, unresolvedLabels, if (exportFrames) frameStore else null)
                }
            }
            LaunchedEffect(modelState, reloadTrigger) {
                repeat(2) { withFrameNanos { } }
                writeRenderArtifacts()
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        frameStore.clear()
        loadFromIntent(intent)
        reloadTrigger += 1
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) hideSystemBars()
    }

    private fun hideSystemBars() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            window.setDecorFitsSystemWindows(false)
            window.insetsController?.let {
                it.hide(WindowInsets.Type.systemBars())
                it.systemBarsBehavior = WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            }
        }
    }

    private fun floatExtra(intent: Intent, name: String, fallback: Float): Float = when (val value = intent.extras?.get(name)) {
        is Float -> value
        is Double -> value.toFloat()
        is Int -> value.toFloat()
        is String -> value.toFloatOrNull() ?: fallback
        else -> fallback
    }

    private fun loadFromIntent(intent: Intent?) {
        if (intent == null) return
        val path = intent.getStringExtra("modelPath") ?: intent.getStringExtra("model") ?: "/data/local/tmp/dui-render-cells.json"
        val text = runCatching { File(path).readText() }.getOrElse { error ->
            Log.e("DuiRender", "failed to read model $path", error)
            File(filesDir, "render-debug").writeText("read-error: ${error.message}")
            null
        }
        modelState = text?.let { source ->
            runCatching { DuiModel.parse(JSONObject(source)) }.getOrElse { error ->
                Log.e("DuiRender", "failed to parse model $path", error)
                File(filesDir, "render-debug").writeText("parse-error: ${error.javaClass.simpleName}: ${error.message}")
                null
            }
        }
        if (modelState != null) File(filesDir, "render-debug").writeText("parsed")
        componentId = intent.getStringExtra("component")?.ifEmpty { null }
        val metrics = resources.displayMetrics
        val explicitScheme = intent.getStringExtra("colorScheme")?.takeIf { it == "light" || it == "dark" }
        val width = floatExtra(intent, "viewportWidth", resources.configuration.screenWidthDp.toFloat())
        val height = floatExtra(intent, "viewportHeight", resources.configuration.screenHeightDp.toFloat())
        val fontScale = floatExtra(intent, "fontScale", resources.configuration.fontScale)
        val motionTimeMs = floatExtra(intent, "motionTimeMs", 0f)
        val gestureProgress = floatExtra(intent, "gestureProgress", 0f)
        val scrollProgress = floatExtra(intent, "scrollProgress", 0f)
        val interaction = intent.getStringExtra("interaction")?.ifEmpty { null }
        val proven = modelState?.let { resolvedDocumentColorScheme(it, explicitScheme, width, height) } ?: ("light" to true)
        renderEnvironment = RenderEnvironment(
            viewportWidth = width,
            viewportHeight = height,
            fontScale = fontScale,
            colorScheme = proven.first,
            colorSchemeUnproven = proven.second && explicitScheme == null,
            interaction = interaction,
            motionTimeMs = motionTimeMs,
            gestureProgress = gestureProgress,
            scrollProgress = scrollProgress,
        )
        unresolvedLabels = intent.getStringExtra("unresolvedLabels")?.let { it == "true" || it == "1" } ?: true
        exportFrames = intent.getStringExtra("frameExport")?.let { it == "true" || it == "1" } ?: false
        glyphCoverageProbe = intent.getStringExtra("glyphCoverageProbe")?.let { it == "true" || it == "1" } ?: false
        sharedDiagnostics.reset()
        layoutTreeState = intent.getStringExtra("layoutTree")?.takeIf { it.isNotEmpty() }?.let { treePath ->
            runCatching { SharedLayoutTree.parse(JSONObject(File(treePath).readText())) }.getOrElse { error ->
                Log.e("DuiRender", "failed to parse layout tree $treePath", error)
                File(filesDir, "render-debug").writeText("layout-tree-parse-error: ${error.javaClass.simpleName}: ${error.message}")
                null
            }
        }
    }

    private fun writeRenderArtifacts() {
        val payload = JSONObject()
        payload.put("component", componentId)
        payload.put("viewportWidth", renderEnvironment.viewportWidth.toDouble())
        payload.put("viewportHeight", renderEnvironment.viewportHeight.toDouble())
        payload.put("colorScheme", renderEnvironment.colorScheme)
        payload.put("sharedLayout", layoutTreeState != null)
        payload.put("measuredMissingGlyphs", sharedDiagnostics.measuredMissingGlyphs)
        payload.put("paintedMissingGlyphs", sharedDiagnostics.paintedMissingGlyphs)
        payload.put("measuredProbeWidth", sharedDiagnostics.measuredProbeWidth)
        payload.put("measuredProbeHeight", sharedDiagnostics.measuredProbeHeight)
        payload.put("measuredProbeAscent", sharedDiagnostics.measuredProbeAscent)
        File(filesDir, "render-ready").writeText(componentId.orEmpty())
        File(filesDir, "render-ready.json").writeText(payload.toString())
        if (exportFrames) {
            val frames = org.json.JSONArray()
            frameStore.snapshot().forEach { frame ->
                frames.put(JSONObject().apply {
                    put("id", frame.id)
                    put("x", frame.x.toDouble())
                    put("y", frame.y.toDouble())
                    put("width", frame.width.toDouble())
                    put("height", frame.height.toDouble())
                    put("issueCount", frame.issueCount)
                })
            }
            File(filesDir, "frames.json").writeText(frames.toString())
        }
    }
}
