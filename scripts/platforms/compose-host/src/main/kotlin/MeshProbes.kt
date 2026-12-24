// Draws mesh gradients with Compose's `MeshGradientPainter`, for the mesh gradient of the model
// (docs/en/source-model.md): straight and bent grids, with handles of their own or made up by
// Compose, both ways to run colors, see-through colors and patches that lie over each other.
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.remember
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.paint
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.MeshGradientPainter
import androidx.compose.ui.unit.Density
import org.jetbrains.skia.Bitmap
import org.jetbrains.skia.Image
import java.io.File

private const val SIDE = 160
/** Every tenth pixel along and across is recorded, from the fifth. */
private const val STEP = 10

private class Vertex(
    val x: Double, val y: Double, val color: Long,
    val left: Pair<Double, Double>? = null, val top: Pair<Double, Double>? = null,
    val right: Pair<Double, Double>? = null, val bottom: Pair<Double, Double>? = null,
)

private class Mesh(val rows: Int, val columns: Int, val vertices: List<Vertex>)

private fun offset(pair: Pair<Double, Double>?) =
    pair?.let { Offset(it.first.toFloat(), it.second.toFloat()) } ?: Offset.Unspecified

@OptIn(ExperimentalComposeUiApi::class)
private fun draw(mesh: Mesh, smooth: Boolean): Image {
    val scene = ImageComposeScene(SIDE, SIDE, Density(1f)) {
        val painter = remember {
            MeshGradientPainter(mesh.rows, mesh.columns, smooth) {
                mesh.vertices.forEachIndexed { at, one ->
                    setVertex(
                        at / (mesh.columns + 1), at % (mesh.columns + 1), offset(one.x to one.y), Color(one.color),
                        offset(one.left), offset(one.top), offset(one.right), offset(one.bottom),
                    )
                }
            }
        }
        Box(Modifier.fillMaxSize().paint(painter))
    }
    return scene.render().also { scene.close() }
}

private fun given(mesh: Mesh, smooth: Boolean): Map<String, Any> {
    fun place(pair: Pair<Double, Double>) = mapOf("x" to pair.first, "y" to pair.second)
    val vertices = mesh.vertices.mapIndexed { at, one ->
        val color = listOf(16, 8, 0, 24).map { (one.color shr it and 0xff).toInt() }
        val handles = listOf("left" to one.left, "top" to one.top, "right" to one.right, "bottom" to one.bottom)
        mapOf(
            "row" to at / (mesh.columns + 1), "column" to at % (mesh.columns + 1),
            "position" to place(one.x to one.y), "color" to color,
        ) + handles.mapNotNull { (side, pair) -> pair?.let { "${side}ControlPoint" to place(it) } }
    }
    return mapOf("rows" to mesh.rows, "columns" to mesh.columns, "hasBicubicColor" to smooth, "vertices" to vertices)
}

private val colors = listOf(
    0xffff5a3c, 0xffffc83c, 0xfffa50a0, 0xff5a3cff, 0xff3cdcc8, 0xff1e78ff, 0xff14145a, 0xffa03ce6, 0xfff0f0ff,
)

private fun grid(places: List<Pair<Double, Double>>, ink: (Int) -> Long = { colors[it] }) =
    Mesh(2, 2, places.mapIndexed { at, (x, y) -> Vertex(x, y, ink(at)) })

private val even = List(9) { (it % 3) / 2.0 to (it / 3) / 2.0 }
private fun moved(x: Double, y: Double) = even.mapIndexed { at, place -> if (at == 4) x to y else place }

private val meshes = mapOf(
    "one patch" to Mesh(1, 1, listOf(Vertex(0.0, 0.0, colors[0]), Vertex(1.0, 0.0, colors[1]), Vertex(0.0, 1.0, colors[3]), Vertex(1.0, 1.0, colors[4]))),
    "straight" to grid(even),
    "uneven" to grid(even.map { (x, y) -> (if (x == 0.5) 0.25 else x) to (if (y == 0.5) 0.7 else y) }),
    "bent" to grid(moved(0.7, 0.35)),
    "clear" to grid(even) { if (it % 2 == 0) colors[it] else colors[it] and 0x40ffffff },
    // The middle point lies beyond the right column, so patches cover each other.
    "folded" to grid(moved(1.2, 0.3)),
    "handles" to Mesh(
        1, 1,
        listOf(
            Vertex(0.1, 0.3, colors[0], right = 0.3 to -0.4, bottom = -0.1 to 0.2),
            Vertex(0.9, 0.2, colors[1], left = -0.2 to 0.3, bottom = 0.1 to 0.3),
            Vertex(0.2, 0.9, colors[3], top = 0.2 to -0.2, right = 0.2 to 0.1),
            Vertex(0.8, 0.8, colors[4], left = -0.3 to -0.2, top = -0.2 to -0.1),
        ),
    ),
)

/** The recorded meshes, and their pictures in `folder` when there is one. */
fun meshes(folder: File?): Map<String, Any> = meshes.flatMap { (name, mesh) ->
    listOf("linear" to false, "smooth" to true).map { (curve, smooth) ->
        val image = draw(mesh, smooth)
        folder?.resolve("mesh-$name-$curve.png")?.writeBytes(checkNotNull(image.encodeToData()).bytes)
        val bitmap = Bitmap.makeFromImage(image)
        val rows = (STEP / 2 until SIDE step STEP).map { y ->
            (STEP / 2 until SIDE step STEP).joinToString(" ") { x -> "%08x".format(bitmap.getColor(x, y)) }
        }
        "$name $curve" to mapOf("given" to given(mesh, smooth), "argb" to rows)
    }
}.toMap()
