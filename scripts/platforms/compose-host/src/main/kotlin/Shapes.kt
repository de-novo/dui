// The outlines of Material 3's named shapes, and of a few polygons of the foundation library, as the
// library's own path has them. `java -cp … ShapesKt <file>` writes them; the Rust example
// android-looks starts it with the shapes command.
@file:OptIn(ExperimentalMaterial3ExpressiveApi::class)

import androidx.compose.foundation.shape.AbsoluteCutCornerShape
import androidx.compose.foundation.shape.AbsoluteRoundedCornerShape
import androidx.compose.foundation.shape.CornerRounding
import androidx.compose.foundation.shape.CutCornerShape
import androidx.compose.foundation.shape.PolygonShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.shape.toPolygonShape
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.LoadingIndicatorDefaults
import androidx.compose.material3.MaterialShapes
import androidx.compose.material3.toShape
import androidx.compose.ui.Alignment
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathSegment
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.graphics.shapes.RoundedPolygon
import java.io.File
import kotlin.math.round

private fun short(value: Float, places: Double = 1e5) = (round(value * places) / places).let { if (it == 0.0) 0.0 else it }

/** The start of the outline and the six numbers of each curve after it. */
private fun curves(shape: RoundedPolygon): List<List<Double>> =
    listOf(listOf(shape.cubics[0].anchor0X, shape.cubics[0].anchor0Y).map { short(it) }) +
        shape.cubics.map { one ->
            listOf(one.control0X, one.control0Y, one.control1X, one.control1Y, one.anchor1X, one.anchor1Y).map { short(it) }
        }

private fun path(shape: Shape, width: Float, height: Float): List<Any> {
    val outline = shape.createOutline(Size(width, height), LayoutDirection.Ltr, Density(1f))
    val path = when (outline) {
        is Outline.Generic -> outline.path
        is Outline.Rounded -> Path().apply { addRoundRect(outline.roundRect) }
        is Outline.Rectangle -> Path().apply { addRect(outline.rect) }
    }
    return path.iterator().asSequence().filter { it.type != PathSegment.Type.Done }.map { segment ->
        listOf(segment.type.name) + segment.points.map { short(it, 1e3) }
    }.toList()
}

private val rounded = CornerRounding.fraction(0.2f)
private val polygons: Map<String, PolygonShape> = mapOf(
    "circle" to PolygonShape.circle(),
    "regularPolygon 5" to PolygonShape.regularPolygon(5),
    "regularPolygon 6 fraction 0.2" to PolygonShape.regularPolygon(6, rounded),
    "regularPolygon 3 dp 8" to PolygonShape.regularPolygon(3, CornerRounding.dp(8.dp)),
    "regularPolygon 4 dp 200" to PolygonShape.regularPolygon(4, CornerRounding.dp(200.dp)),
    "regularPolygon 4 fraction 0.2 smooth 0.5" to PolygonShape.regularPolygon(4, CornerRounding.fraction(0.2f, 0.5f)),
    "star 5" to PolygonShape.star(5),
    "star 5 0.6 fraction 0.2" to PolygonShape.star(5, 0.6f, rounded),
    "star 8 0.8 fraction 0.2 dp 4" to PolygonShape.star(8, 0.8f, rounded, CornerRounding.dp(4.dp)),
    "pill" to PolygonShape.pill(),
    "pillStar 6" to PolygonShape.pillStar(6),
    "pillStar 8 0.7 0.5 0 fraction 0.1" to PolygonShape.pillStar(8, 0.7f, 0.5f, 0f, CornerRounding.fraction(0.1f)),
    "pillStar 5 0.5 0.2 0.05" to PolygonShape.pillStar(5, 0.5f, 0.2f, 0.05f),
    "rectangle fraction 0.2" to PolygonShape.rectangle(rounded),
    "regularPolygon 5 translate then scale" to PolygonShape.regularPolygon(5).apply { transform { translate(10f, 0f); scale(0.5f, 0.5f) } },
    "regularPolygon 5 rotate 30" to PolygonShape.regularPolygon(5).apply { transform { rotate(30f) } },
    "polygon fraction 0.1" to triangle(CornerRounding.fraction(0.1f)),
    "RoundedCornerShape 12 toPolygonShape" to RoundedCornerShape(12.dp, 4.dp).toPolygonShape(),
    "AbsoluteRoundedCornerShape 12 toPolygonShape" to AbsoluteRoundedCornerShape(12.dp, 4.dp).toPolygonShape(),
    "CutCornerShape 12 toPolygonShape" to CutCornerShape(12.dp, 4.dp).toPolygonShape(),
    "AbsoluteCutCornerShape 12 toPolygonShape" to AbsoluteCutCornerShape(12.dp, 4.dp).toPolygonShape(),
    "regularPolygon 5 scale 0.5 2" to PolygonShape.regularPolygon(5).apply { transform { scale(0.5f, 2f) } },
    "regularPolygon 5 scale 0.5 0.5 pivot 10 20" to PolygonShape.regularPolygon(5).apply { transform { scale(0.5f, 0.5f, Offset(10f, 20f)) } },
    "regularPolygon 5 scaleToFit" to PolygonShape.regularPolygon(5).apply { transform { scaleToFit() } },
    "regularPolygon 5 scaleToFit Crop TopStart" to PolygonShape.regularPolygon(5).apply { transform { scaleToFit(ContentScale.Crop, Alignment.TopStart) } },
    "regularPolygon 5 scaleToFit FillBounds" to PolygonShape.regularPolygon(5).apply { transform { scaleToFit(ContentScale.FillBounds) } },
    "star 5 0.6 fraction 0.2 scaleToFit" to PolygonShape.star(5, 0.6f, rounded).apply { transform { scaleToFit() } },
)

private fun triangle(rounding: CornerRounding) =
    PolygonShape { polygon(listOf(Offset(0f, 0f), Offset(size.width, 0f), Offset(size.width / 2, size.height)), rounding = rounding) }

/** What `MaterialShapes.….toShape(startAngle)` makes of a shape. */
private fun turned(polygon: RoundedPolygon, startAngle: Int): Shape {
    lateinit var found: Shape
    val scene = ImageComposeScene(1, 1) { found = polygon.toShape(startAngle) }
    scene.render()
    scene.close()
    return found
}

fun main(arguments: Array<String>) {
    // A scene brings the drawing library that a path needs.
    ImageComposeScene(1, 1).close()
    val named = MaterialShapes.Companion::class.java.methods
        .filter { it.name.startsWith("get") && it.returnType == RoundedPolygon::class.java }
        .associate { it.name.removePrefix("get") to it.invoke(MaterialShapes) as RoundedPolygon }
        .toSortedMap()
    fun names(list: List<RoundedPolygon>) = list.map { one -> named.entries.find { it.value === one || it.value == one }?.key ?: curves(one) }
    val sizes = listOf(100f to 100f, 160f to 80f, 80f to 160f)
    val facts = mapOf(
        "shapes" to named.mapValues { curves(it.value) },
        "centers" to named.mapValues { listOf(short(it.value.centerX), short(it.value.centerY)) },
        "lists" to mapOf(
            "DeterminateIndicatorPolygons" to names(LoadingIndicatorDefaults.DeterminateIndicatorPolygons),
            "IndeterminateIndicatorPolygons" to names(LoadingIndicatorDefaults.IndeterminateIndicatorPolygons),
        ),
        "polygons" to (polygons + mapOf(
            "Arrow toShape" to turned(MaterialShapes.Arrow, 0),
            "Arrow toShape 90" to turned(MaterialShapes.Arrow, 90),
            "Heart toShape 200" to turned(MaterialShapes.Heart, 200),
            "Arrow toShape 30" to turned(MaterialShapes.Arrow, 30),
        )).mapValues { (_, shape) -> sizes.associate { (w, h) -> "${w.toInt()}x${h.toInt()}" to path(shape, w, h) } },
    )
    File(arguments[0]).writeText(json(facts))
}
