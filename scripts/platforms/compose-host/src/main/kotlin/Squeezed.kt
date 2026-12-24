// What a row or a column gives its children when they do not fit.
@file:OptIn(ExperimentalComposeUiApi::class)

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.unit.dp

/** A size along the line in dp, a `weight`, or all of the line. */
private class Along(val size: Int? = null, val weight: Float? = null) {
    fun json() = size ?: weight?.let { mapOf("weight" to it) } ?: "fill"
}

private fun placed(content: @Composable ((Int, Int, Int) -> Unit) -> Unit): List<List<Int>> {
    val seen = sortedMapOf<Int, List<Int>>()
    val scene = ImageComposeScene(width = 300, height = 300) { content { index, start, size -> seen[index] = listOf(start, size) } }
    try {
        scene.render(0)
        return seen.values.toList()
    } finally {
        scene.close()
    }
}

/** Where each child begins in a line of 100, and how long it is. */
private fun inColumn(children: List<Along>, between: Int, down: Alignment.Vertical, scrolls: Boolean = false) = placed { tell ->
    val line = Modifier.size(50.dp, 100.dp)
    Column(if (scrolls) line.verticalScroll(rememberScrollState()) else line, verticalArrangement = Arrangement.spacedBy(between.dp, down)) {
        children.forEachIndexed { index, along ->
            val told = Modifier.onPlaced { tell(index, it.positionInParentRounded(false), it.size.height) }
            Box(along.weight?.let { told.weight(it) } ?: along.size?.let { told.height(it.dp) } ?: told.fillMaxHeight())
        }
    }
}

private fun inRow(children: List<Along>, between: Int) = placed { tell ->
    Row(Modifier.size(100.dp, 50.dp), horizontalArrangement = Arrangement.spacedBy(between.dp)) {
        children.forEachIndexed { index, along -> Box(Modifier.onPlaced { tell(index, it.positionInParentRounded(true), it.size.width) }.width((along.size ?: 0).dp)) }
    }
}

private fun androidx.compose.ui.layout.LayoutCoordinates.positionInParentRounded(across: Boolean): Int {
    val at = parentLayoutCoordinates!!.localPositionOf(this, androidx.compose.ui.geometry.Offset.Zero)
    return Math.round(if (across) at.x else at.y)
}

fun squeezed(): List<Map<String, Any?>> {
    val fixed = { sizes: List<Int> -> sizes.map { Along(it) } }
    val columns = listOf(
        Triple(fixed(listOf(60, 60, 20)), 0, Alignment.Top),
        Triple(fixed(listOf(60, 30, 20)), 8, Alignment.Top),
        Triple(fixed(listOf(50, 44, 20)), 4, Alignment.Top),
        Triple(fixed(listOf(50, 44, 20)), 4, Alignment.CenterVertically),
        Triple(fixed(listOf(50, 44, 20)), 4, Alignment.Bottom),
        Triple(fixed(listOf(20, 30, 40)), 5, Alignment.Bottom),
        Triple(listOf(Along(30), Along(), Along(20)), 6, Alignment.Top),
        Triple(listOf(Along(60), Along(weight = 1f), Along(60)), 0, Alignment.Top),
        Triple(listOf(Along(30), Along(weight = 1f), Along(20)), 6, Alignment.Top),
    )
    return columns.map { (children, between, down) ->
        val name = if (down == Alignment.Top) "start" else if (down == Alignment.Bottom) "end" else "center"
        mapOf("line" to "column", "between" to between, "place" to name, "children" to children.map { it.json() }, "placed" to inColumn(children, between, down))
    } + fixed(listOf(60, 30, 20)).let { mapOf("line" to "row", "between" to 8, "place" to "start", "children" to it.map { child -> child.json() }, "placed" to inRow(it, 8)) } + fixed(listOf(60, 30, 20)).let { mapOf("line" to "column", "scrolls" to true, "between" to 8, "place" to "start", "children" to it.map { child -> child.json() }, "placed" to inColumn(it, 8, Alignment.Top, scrolls = true)) }
}
