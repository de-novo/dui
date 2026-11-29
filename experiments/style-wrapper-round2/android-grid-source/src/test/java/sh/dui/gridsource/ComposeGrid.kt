package sh.dui.gridsource

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Grid
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.unit.dp
import org.json.JSONObject

internal class GridHolder {
    var tick by mutableIntStateOf(0)
    var fieldsJson by mutableStateOf("{}")
    var rowSpanJson by mutableStateOf("{}")
    var visualsJson by mutableStateOf("{}")
    var logicalW by mutableIntStateOf(390)
    var logicalH by mutableIntStateOf(844)
    val placed = linkedMapOf<String, IntArray>()
    var used: List<String> = emptyList()
}

@Composable
internal fun ComposeGrid(holder: GridHolder) {
    if (holder.fieldsJson == "{}") return
    val fields = PlanFields(JSONObject(holder.fieldsJson))
    val rowSpans = JSONObject(holder.rowSpanJson)
    val visuals = JSONObject(holder.visualsJson)
    val tracks = fields.int("tracks")
    val items = fields.array("items")
    val spans = fields.obj("spans")
    val cell = visuals.getJSONObject("cell")
    val itemWidths = visuals.getJSONObject("itemWidthCells")
    val itemHeights = visuals.getJSONObject("itemHeightCells")
    val colors = visuals.getJSONObject("colors")
    val origin = visuals.getJSONObject("origin")
    val cellW = cell.getDouble("width")
    val cellH = cell.getDouble("height")
    Box(Modifier.size(holder.logicalW.dp, holder.logicalH.dp).background(Color.White)) {
        Grid(
            config = {
                repeat(tracks) { column(cellW.dp) }
                gap(visuals.getDouble("gap").dp)
            },
            modifier = Modifier.offset(origin.getDouble("x").dp, origin.getDouble("y").dp),
        ) {
            for (index in 0 until items.length()) {
                val name = items.getString(index)
                val columnSpan = if (spans.has(name)) spans.getInt(name) else 1
                val rowSpan = if (rowSpans.has(name)) rowSpans.getInt(name) else 1
                val color = Color(androidColor(if (colors.has(name)) colors.getString(name) else "#000000"))
                Box(
                    Modifier
                        .gridItem(rowSpan = rowSpan, columnSpan = columnSpan)
                        .size((cellW * itemWidths.optInt(name, columnSpan)).dp, (cellH * itemHeights.optInt(name, 1)).dp)
                        .background(color)
                        .onGloballyPositioned { holder.placed[name] = placedRect(it.boundsInRoot()) },
                )
            }
        }
    }
    holder.used = fields.used.toList()
}
