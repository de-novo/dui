package sh.dui.clipisolate

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue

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
    var clip by mutableStateOf<ClipModel?>(null)
    var logicalW by mutableIntStateOf(390)
    var logicalH by mutableIntStateOf(844)
    val placed = linkedMapOf<String, IntArray>()
}
