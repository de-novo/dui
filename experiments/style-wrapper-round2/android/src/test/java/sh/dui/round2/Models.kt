package sh.dui.round2

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.ImageBitmap

internal data class BoxSpec(
    val x: Double,
    val y: Double,
    val width: Double,
    val height: Double,
    val color: String,
)

internal data class LayerSpec(val role: String, val childClip: String, val rect: BoxSpec)

internal data class ClipModel(
    val id: String,
    val pixels: Boolean,
    val layers: List<LayerSpec>,
    val child: BoxSpec,
)

internal class Holder {
    var tick by mutableIntStateOf(0)
    var scene by mutableStateOf("blank")
    var clip by mutableStateOf<ClipModel?>(null)
    var row by mutableStateOf("flow.block")
    var negative by mutableStateOf(false)
    var logicalW by mutableIntStateOf(390)
    var logicalH by mutableIntStateOf(844)
    var edit by mutableStateOf("Ada")
    var scroll by mutableIntStateOf(24)
    var groupZ by mutableStateOf(2f)
    var span by mutableIntStateOf(2)
    var mark by mutableStateOf<ImageBitmap?>(null)
    val placed = linkedMapOf<String, IntArray>()
    var clicks: Int = 0
}

internal class Plate(val label: String, val width: Int, val columns: List<Pair<String, android.graphics.Bitmap>>)
