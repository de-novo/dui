package sh.dui.clipisolate

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.unit.dp

@Composable
internal fun Stage(holder: Holder) {
    holder.tick
    Box(Modifier.requiredSize(holder.logicalW.dp, holder.logicalH.dp).background(Color.White)) {
        holder.clip?.let { ClipTree(it.layers, 0, it.child, holder.placed) }
    }
}

@Composable
private fun ClipTree(layers: List<LayerSpec>, index: Int, child: BoxSpec, placed: MutableMap<String, IntArray>) {
    val layer = layers[index]
    var modifier = Modifier.offset(layer.rect.x.dp, layer.rect.y.dp).size(layer.rect.width.dp, layer.rect.height.dp)
    if (layer.childClip == "bounds") modifier = modifier.clipToBounds()
    modifier = modifier.background(composeColor(layer.rect.color)).onGloballyPositioned {
        placed[layer.role] = placedRect(it.boundsInRoot())
    }
    Box(modifier) {
        if (index + 1 < layers.size) ClipTree(layers, index + 1, child, placed)
        else {
            Box(
                Modifier.offset(child.x.dp, child.y.dp).size(child.width.dp, child.height.dp)
                    .background(composeColor(child.color))
                    .onGloballyPositioned { placed["child"] = placedRect(it.boundsInRoot()) },
            )
        }
    }
}

private fun composeColor(hex: String): Color {
    val rgb = hex.removePrefix("#").toLong(16)
    return Color(0xFF000000L or rgb)
}
