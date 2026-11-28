package sh.dui.round2

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.key
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex

private val LocalInk = compositionLocalOf { Color(0xFF111111) }
private val Burgundy = Color(0xFF921C36)
private val Green = Color(0xFF16745C)
private val Sand = Color(0xFFE7E1D6)
private val Ink = Color(0xFF1A1A1A)
private val Blue = Color(0xFF1D4E89)

@Composable
internal fun Stage(holder: Holder) {
    val placed = holder.placed
    Box(Modifier.requiredSize(holder.logicalW.dp, holder.logicalH.dp).background(Color.White)) {
        when (holder.scene) {
            "clip" -> holder.clip?.let { ClipTree(it.layers, 0, it.child, placed) }
            "flow.block" -> BlockScene(holder.negative, placed)
            "flow.inline" -> InlineScene(holder.negative, placed)
            "layout.axis" -> AxisScene(holder.negative, placed)
            "layout.grid" -> GridScene(holder.span, placed)
            "layout.overlay" -> OverlayScene(holder.negative, placed)
            "text.run" -> TextScene(holder.negative, placed)
            "image.fit" -> holder.mark?.let { FitScene(it, holder.negative, placed) }
            "control.edit" -> EditScene(holder.edit, placed)
            "control.action" -> ActionScene(holder, placed)
            "list.items" -> ListScene(holder.negative, placed)
            "scroll.axis" -> ScrollScene(holder.scroll, placed)
            "style.winner" -> WinnerScene(holder.negative, placed)
            "style.default" -> DefaultScene(holder.negative, placed)
            "length.resolve" -> LengthScene(holder.negative, placed)
            "paint.order" -> PaintScene(holder.groupZ, placed)
        }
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

@Composable
private fun BlockScene(negative: Boolean, placed: MutableMap<String, IntArray>) {
    Column(Modifier.offset(8.dp, 8.dp), verticalArrangement = Arrangement.spacedBy(if (negative) 0.dp else 12.dp)) {
        Box(Modifier.size(80.dp, 20.dp).background(Burgundy).onGloballyPositioned { placed["a"] = placedRect(it.boundsInRoot()) })
        Box(Modifier.size(60.dp, 20.dp).background(Green).onGloballyPositioned { placed["b"] = placedRect(it.boundsInRoot()) })
    }
}

@Composable
private fun InlineScene(negative: Boolean, placed: MutableMap<String, IntArray>) {
    Row(Modifier.offset(8.dp, 8.dp).width(180.dp)) {
        TextRun("가 A ", placed, "t1")
        if (!negative) {
            Box(Modifier.size(12.dp).background(Burgundy).onGloballyPositioned { placed["icon"] = placedRect(it.boundsInRoot()) })
        }
        TextRun(" z", placed, "t2")
    }
}

@Composable
private fun TextRun(value: String, placed: MutableMap<String, IntArray>, name: String) {
    androidx.compose.foundation.text.BasicText(
        value,
        Modifier.onGloballyPositioned { placed[name] = placedRect(it.boundsInRoot()) },
        style = TextStyle(color = Ink, fontSize = 16.sp),
    )
}

@Composable
private fun AxisScene(negative: Boolean, placed: MutableMap<String, IntArray>) {
    if (negative) {
        Column(Modifier.offset(8.dp, 8.dp).width(160.dp)) {
            AxisLabel(placed)
            Box(Modifier.size(24.dp).background(Burgundy).onGloballyPositioned { placed["icon"] = placedRect(it.boundsInRoot()) })
        }
    } else {
        Row(Modifier.offset(8.dp, 8.dp).width(160.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            AxisLabel(placed, Modifier.weight(1f))
            Box(Modifier.size(24.dp).background(Burgundy).onGloballyPositioned { placed["icon"] = placedRect(it.boundsInRoot()) })
        }
    }
}

@Composable
private fun AxisLabel(placed: MutableMap<String, IntArray>, modifier: Modifier = Modifier) {
    androidx.compose.foundation.text.BasicText(
        "Flexible label under pressure wraps",
        modifier.onGloballyPositioned { placed["label"] = placedRect(it.boundsInRoot()) },
        style = TextStyle(color = Ink, fontSize = 14.sp),
    )
}

@Composable
private fun GridScene(span: Int, placed: MutableMap<String, IntArray>) {
    androidx.compose.foundation.lazy.grid.LazyVerticalGrid(
        columns = GridCells.Fixed(2),
        modifier = Modifier.offset(8.dp, 8.dp).size(108.dp, 64.dp),
        userScrollEnabled = false,
    ) {
        item(span = { GridItemSpan(span) }) {
            Box(Modifier.fillMaxWidth().height(18.dp).background(Burgundy).onGloballyPositioned {
                placed["span"] = placedRect(it.boundsInRoot())
            })
        }
        item {
            Box(Modifier.fillMaxWidth().height(18.dp).background(Green).onGloballyPositioned {
                placed["cell"] = placedRect(it.boundsInRoot())
            })
        }
        item { Box(Modifier.fillMaxWidth().height(18.dp).background(Green)) }
    }
}

@Composable
private fun OverlayScene(negative: Boolean, placed: MutableMap<String, IntArray>) {
    val childX = if (negative) 0 else 24
    Box(Modifier.offset(28.dp, 18.dp).size(160.dp, 90.dp).background(Sand).onGloballyPositioned {
        placed["parent"] = placedRect(it.boundsInRoot())
    }) {
        Box(Modifier.offset(childX.dp, if (negative) 0.dp else 16.dp).size(36.dp, 20.dp).background(Burgundy).onGloballyPositioned {
            placed["child"] = placedRect(it.boundsInRoot())
        })
    }
}

@Composable
private fun TextScene(negative: Boolean, placed: MutableMap<String, IntArray>) {
    val width = if (negative) 420 else 90
    androidx.compose.foundation.text.BasicText(
        "Wrap boundary for glyph ink.",
        Modifier.offset(8.dp, 8.dp).width(width.dp).onGloballyPositioned { placed["run"] = placedRect(it.boundsInRoot()) },
        style = TextStyle(color = Ink, fontSize = 16.sp, lineHeight = 24.sp),
    )
}

@Composable
private fun FitScene(mark: androidx.compose.ui.graphics.ImageBitmap, negative: Boolean, placed: MutableMap<String, IntArray>) {
    Image(
        bitmap = mark,
        contentDescription = null,
        contentScale = if (negative) ContentScale.Fit else ContentScale.Crop,
        modifier = Modifier.offset(8.dp, 8.dp).size(48.dp, 32.dp).onGloballyPositioned { placed["image"] = placedRect(it.boundsInRoot()) },
    )
}

@Composable
private fun EditScene(value: String, placed: MutableMap<String, IntArray>) {
    BasicTextField(
        value = value,
        onValueChange = {},
        textStyle = TextStyle(color = Ink, fontSize = 16.sp),
        modifier = Modifier.offset(8.dp, 8.dp).size(120.dp, 28.dp).onGloballyPositioned { placed["field"] = placedRect(it.boundsInRoot()) },
    )
}

@Composable
private fun ActionScene(holder: Holder, placed: MutableMap<String, IntArray>) {
    val enabled = holder.negative
    Box(Modifier.offset(8.dp, 8.dp).size(72.dp, 32.dp).background(Burgundy).clickable(enabled = enabled) {
        holder.clicks += 1
    }.onGloballyPositioned { placed["button"] = placedRect(it.boundsInRoot()) }) {
        androidx.compose.foundation.text.BasicText(
            "Save",
            Modifier.padding(4.dp),
            style = TextStyle(color = Color.White, fontSize = 14.sp),
        )
    }
}

@Composable
private fun ListScene(negative: Boolean, placed: MutableMap<String, IntArray>) {
    val keys = if (negative) emptyList() else listOf("a", "b", "c", "d")
    LazyColumn(Modifier.offset(8.dp, 8.dp).size(100.dp, 30.dp), userScrollEnabled = false) {
        items(keys, key = { it }) { key ->
            Box(Modifier.fillMaxWidth().height(28.dp).background(if (key == "a") Burgundy else Sand).onGloballyPositioned {
                placed[key] = placedRect(it.boundsInRoot())
            })
        }
    }
}

@Composable
private fun ScrollScene(offset: Int, placed: MutableMap<String, IntArray>) {
    Box(Modifier.offset(8.dp, 8.dp).size(70.dp, 30.dp).clipToBounds().onGloballyPositioned {
        placed["outer"] = placedRect(it.boundsInRoot())
    }) {
        key(offset) {
            val state = rememberScrollState(offset)
            Box(Modifier.offset(8.dp, 0.dp).size(80.dp, 36.dp).verticalScroll(state).onGloballyPositioned {
                placed["port"] = placedRect(it.boundsInRoot())
            }) {
                Column {
                    Box(Modifier.size(80.dp, 30.dp).background(Burgundy))
                    Box(Modifier.size(80.dp, 60.dp).background(Green).onGloballyPositioned { placed["tail"] = placedRect(it.boundsInRoot()) })
                }
            }
        }
    }
}

@Composable
private fun WinnerScene(negative: Boolean, placed: MutableMap<String, IntArray>) {
    val chain = if (negative) {
        Modifier.offset(8.dp, 8.dp).size(60.dp, 44.dp).padding(18.dp).background(Burgundy)
    } else {
        Modifier.offset(8.dp, 8.dp).size(60.dp, 44.dp).background(Burgundy).padding(18.dp)
    }
    Box(chain.onGloballyPositioned { placed["card"] = placedRect(it.boundsInRoot()) })
}

@Composable
private fun DefaultScene(negative: Boolean, placed: MutableMap<String, IntArray>) {
    CompositionLocalProvider(LocalInk provides Burgundy) {
        Box(Modifier.offset(8.dp, 8.dp).size(20.dp, 16.dp).background(LocalInk.current).onGloballyPositioned {
            placed["provided"] = placedRect(it.boundsInRoot())
        })
        if (negative) {
            Box(Modifier.offset(8.dp, 28.dp).size(20.dp, 16.dp).background(LocalInk.current).onGloballyPositioned {
                placed["sibling"] = placedRect(it.boundsInRoot())
            })
        }
    }
    if (!negative) {
        Box(Modifier.offset(8.dp, 28.dp).size(20.dp, 16.dp).background(LocalInk.current).onGloballyPositioned {
            placed["sibling"] = placedRect(it.boundsInRoot())
        })
    }
}

@Composable
private fun LengthScene(negative: Boolean, placed: MutableMap<String, IntArray>) {
    Box(Modifier.offset(8.dp, 8.dp).width(200.dp).height(16.dp).onGloballyPositioned {
        placed["parent"] = placedRect(it.boundsInRoot())
    }) {
        val child = if (negative) Modifier.width(10.dp) else Modifier.fillMaxWidth(0.5f)
        Box(child.height(16.dp).background(Burgundy).onGloballyPositioned { placed["child"] = placedRect(it.boundsInRoot()) })
    }
    Box(Modifier.offset(8.dp, 32.dp).width(48.dp).height(16.dp).background(Green).onGloballyPositioned {
        placed["dp"] = placedRect(it.boundsInRoot())
    })
}

@Composable
private fun PaintScene(groupZ: Float, placed: MutableMap<String, IntArray>) {
    Box(Modifier.offset(8.dp, 8.dp).size(140.dp, 90.dp)) {
        Box(Modifier.offset(8.dp, 8.dp).size(70.dp, 60.dp).zIndex(groupZ).onGloballyPositioned {
            placed["group"] = placedRect(it.boundsInRoot())
        }) {
            Box(Modifier.size(50.dp, 40.dp).zIndex(1f).background(Green).onGloballyPositioned {
                placed["inner"] = placedRect(it.boundsInRoot())
            })
        }
        Box(Modifier.offset(36.dp, 28.dp).size(50.dp, 40.dp).zIndex(1f).background(Burgundy).onGloballyPositioned {
            placed["outer"] = placedRect(it.boundsInRoot())
        })
    }
}

private fun composeColor(hex: String) = Color(androidColor(hex))
