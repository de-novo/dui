// Which layers cut off what their content paints outside of their box.
@file:OptIn(ExperimentalComposeUiApi::class)

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.Crossfade
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.scaleIn
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.snapshots.Snapshot
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.scale
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.BlurEffect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.TileMode
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import org.jetbrains.skia.Bitmap

internal fun Bitmap.painted(xs: Iterable<Int>, at: (Int) -> Pair<Int, Int>): List<Int>? {
    val painted = xs.filter { at(it).let { (x, y) -> getColor(x, y) and 0xffffff } != 0xffffff }
    return if (painted.isEmpty()) null else listOf(painted.first(), painted.last())
}

/** A box of 40 by 40 at 40, 40 on white, whose red child of 80 by 20 begins 20 to its left and
 * 10 below its top. The answer is the painted part of the row and the column in the middle. */
private fun cut(layer: Modifier, child: Modifier = Modifier): Map<String, Any?> {
    val scene = ImageComposeScene(width = 120, height = 120) {
        Box(Modifier.fillMaxSize().background(Color.White)) {
            Box(Modifier.offset(40.dp, 40.dp).size(40.dp).then(layer)) {
                Box(Modifier.offset(0.dp, 10.dp).requiredSize(80.dp, 20.dp).then(child).background(Color.Red))
            }
        }
    }
    try {
        val picture = Bitmap.makeFromImage(scene.render(0))
        return mapOf("row" to picture.painted(0 until 120) { it to 60 }, "column" to picture.painted(0 until 120) { 60 to it })
    } finally {
        scene.close()
    }
}

fun layerCuts(): Map<String, Any?> = mapOf(
    "none" to cut(Modifier),
    "alpha 1" to cut(Modifier.alpha(1f)),
    "alpha 0.999" to cut(Modifier.alpha(0.999f)),
    "alpha 0.5" to cut(Modifier.alpha(0.5f)),
    "layer alpha 1" to cut(Modifier.graphicsLayer(alpha = 1f)),
    "layer alpha 0.5" to cut(Modifier.graphicsLayer(alpha = 0.5f)),
    "layer Auto alpha 0.5" to cut(Modifier.graphicsLayer(alpha = 0.5f, compositingStrategy = CompositingStrategy.Auto)),
    "Offscreen" to cut(Modifier.graphicsLayer(compositingStrategy = CompositingStrategy.Offscreen)),
    "Offscreen alpha 0.5" to cut(Modifier.graphicsLayer(alpha = 0.5f, compositingStrategy = CompositingStrategy.Offscreen)),
    "ModulateAlpha" to cut(Modifier.graphicsLayer(compositingStrategy = CompositingStrategy.ModulateAlpha)),
    "ModulateAlpha alpha 0.5" to cut(Modifier.graphicsLayer(alpha = 0.5f, compositingStrategy = CompositingStrategy.ModulateAlpha)),
    "blendMode" to cut(Modifier.graphicsLayer { blendMode = BlendMode.Multiply }),
    "colorFilter" to cut(Modifier.graphicsLayer { colorFilter = ColorFilter.tint(Color.Blue) }),
    "renderEffect" to cut(Modifier.graphicsLayer { renderEffect = BlurEffect(0.1f, 0.1f, TileMode.Decal) }),
    "shape" to cut(Modifier.graphicsLayer(alpha = 0.5f, shape = CircleShape)),
    "shape clip" to cut(Modifier.graphicsLayer(alpha = 0.5f, shape = CircleShape, clip = true)),
    "scale alpha 0.5" to cut(Modifier.graphicsLayer(alpha = 0.5f, scaleX = 1.5f, scaleY = 1.5f)),
    "alpha outside scale" to cut(Modifier.alpha(0.5f).scale(1.5f)),
    "alpha outside move" to cut(Modifier.alpha(0.5f).graphicsLayer(translationX = 30f)),
    "alpha outside scale and move right" to cut(Modifier.alpha(0.5f).graphicsLayer(scaleX = 2f, translationX = 50f, transformOrigin = TransformOrigin(0f, 0f))),
    "alpha outside scale and move left" to cut(Modifier.alpha(0.5f).graphicsLayer(scaleX = 2f, translationX = -90f, transformOrigin = TransformOrigin(0f, 0f))),
    "clip outside small scale" to cut(Modifier.clip(RoundedCornerShape(4.dp)).scale(0.75f)),
    "scale outside alpha" to cut(Modifier.scale(1.5f).alpha(0.5f)),
    "layer shadow" to cut(Modifier.graphicsLayer(shadowElevation = 12f)),
    "layer shadow alpha 0.5" to cut(Modifier.graphicsLayer(alpha = 0.5f, shadowElevation = 12f)),
    "shadow in alpha 0.5" to cut(Modifier.alpha(0.5f).shadow(12.dp, clip = false)),
    "alpha 0.5 in shadow" to cut(Modifier.shadow(12.dp, clip = false).alpha(0.5f)),
)

private const val FADE = 1000
private val fading = tween<Float>(FADE, easing = LinearEasing)

/** What a scene of one change paints half way and after it: the painted part of the row through
 * a red child that is wider than the box of 40 by 40 which fades. */
private fun fade(content: @Composable (Boolean) -> Unit): Map<String, Any?> {
    val shown = mutableStateOf(false)
    val scene = ImageComposeScene(width = 120, height = 120, coroutineContext = Dispatchers.Unconfined) {
        Box(Modifier.fillMaxSize().background(Color.White)) {
            Box(Modifier.offset(40.dp, 40.dp)) { content(shown.value) }
        }
    }
    try {
        scene.render(0)
        shown.value = true
        Snapshot.sendApplyNotifications()
        repeat(2) { scene.render(0) }
        return mapOf("half" to FADE / 2, "after" to FADE + 100).mapValues { (_, ms) ->
            val picture = Bitmap.makeFromImage(scene.render(ms * 1_000_000L))
            picture.painted(0 until 120) { it to 60 }
        }
    } finally {
        scene.close()
    }
}

@Composable
private fun Wide(more: Modifier = Modifier) {
    Box(more.size(40.dp)) { Box(Modifier.offset(0.dp, 10.dp).requiredSize(80.dp, 20.dp).background(Color.Red)) }
}

fun fadeCuts(): Map<String, Any?> = mapOf(
    "fadeIn" to fade { AnimatedVisibility(it, enter = fadeIn(fading), exit = ExitTransition.None) { Wide() } },
    "scaleIn" to fade { AnimatedVisibility(it, enter = scaleIn(fading, 0.5f), exit = ExitTransition.None) { Wide() } },
    "Crossfade" to fade { Crossfade(it, animationSpec = fading) { on -> if (on) Wide() } },
    "alpha" to fade { Wide(Modifier.alpha(animateFloatAsState(if (it) 1f else 0.5f, fading).value)) },
)
