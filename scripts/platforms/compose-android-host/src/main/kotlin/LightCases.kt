// Lights that fall on a box: their kinds, what the surface reflects, its relief and the blend.
package dui.host

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.lighting.DirectionalLight
import androidx.compose.ui.lighting.Light
import androidx.compose.ui.lighting.LightPosition
import androidx.compose.ui.lighting.PointLight
import androidx.compose.ui.lighting.SpotLight
import androidx.compose.ui.lighting.SurfaceGeometrySpec
import androidx.compose.ui.lighting.SurfaceMaterial
import androidx.compose.ui.lighting.illuminate
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.dp

private val warm = Color(0xffffe0b0)
private val gray = Color(0xff607080)

/** A light and the value of its fact. */
private class Lit(val light: Light, val fact: Piece)
private class Material(val material: SurfaceMaterial, val fact: Piece)
private class Relief(val kind: String, val thickness: Int, val bevel: Int)

private val distant = Lit(
    DirectionalLight(warm, 1f, -1f, 1f, 0.8f),
    mapOf("type" to "distant", "color" to bytes(warm), "intensity" to 0.8, "directionX" to 1, "directionY" to -1, "directionZ" to 1),
)
private val point = Lit(
    PointLight(warm, LightPosition.Local(DpOffset(20.dp, 10.dp)), 16.dp, 70.dp, 0.9f),
    mapOf(
        "type" to "point", "color" to bytes(warm), "intensity" to 0.9, "elevation" to dp(16), "falloffRadius" to dp(70),
        "position" to mapOf("space" to "local", "offset" to mapOf("x" to dp(20), "y" to dp(10))),
    ),
)
private val spot = Lit(
    SpotLight(warm, LightPosition.Local(DpOffset(10.dp, 10.dp)), DpOffset(50.dp, 30.dp), 30.dp, 120.dp, 50f, 1f),
    mapOf(
        "type" to "spot", "color" to bytes(warm), "intensity" to 1, "elevation" to dp(30), "falloffRadius" to dp(120), "coneAngleDegrees" to 50, "penumbra" to 0,
        "position" to mapOf("space" to "local", "offset" to mapOf("x" to dp(10), "y" to dp(10))),
        "targetOffset" to mapOf("x" to dp(50), "y" to dp(30)),
    ),
)
private val diffuse = Material(SurfaceMaterial.diffuse(Color.White), mapOf("diffuse" to mapOf("color" to bytes(Color.White))))
private val shiny = Material(SurfaceMaterial.specular(Color.White, 20f), mapOf("specular" to mapOf("color" to bytes(Color.White), "shininess" to 20)))
private val fresnel = Material(SurfaceMaterial.fresnel(0.2f, 0.8f), mapOf("fresnel" to mapOf("reflectivity" to 0.2, "intensity" to 0.8)))

private fun geometry(relief: Relief) = when (relief.kind) {
    "flat" -> SurfaceGeometrySpec.flat(RectangleShape, relief.thickness.dp)
    "convex" -> SurfaceGeometrySpec.convex(RectangleShape, relief.thickness.dp, relief.bevel.dp)
    else -> SurfaceGeometrySpec.concave(RectangleShape, relief.thickness.dp, relief.bevel.dp)
}

private fun lit(name: String, lit: Lit, material: Material, relief: Relief = Relief("flat", 0, 0), blend: String = "Plus", mode: BlendMode = BlendMode.Plus) = StyleCase(
    "light_$name",
    "Modifier.illuminate(listOf(${lit.light::class.simpleName}), SurfaceMaterial, SurfaceGeometrySpec.${relief.kind}, BlendMode.$blend)",
    block(
        gray, 90, 50,
        listOf(
            fact(
                "ui.lighting.IlluminationModifierKt.illuminate",
                mapOf(
                    "lights" to given(listOf(lit.fact)), "surfaceMaterial" to given(material.fact),
                    "surfaceGeometrySpec.shape" to given("RectangleShape"), "surfaceGeometrySpec.relief" to given(relief.kind),
                    "surfaceGeometrySpec.thickness" to dp(relief.thickness), "surfaceGeometrySpec.bevelWidth" to dp(relief.bevel),
                    "blendMode" to given(blend),
                ),
            ),
        ),
    ),
) {
    Box(Modifier.size(90.dp, 50.dp).illuminate(listOf(lit.light), material.material, geometry(relief), mode).background(gray))
}

val lightCases = listOf(
    lit("distant", distant, diffuse),
    lit("point", point, diffuse),
    lit("spot", spot, diffuse),
    lit("specular", point, shiny),
    lit("fresnel", point, fresnel, Relief("convex", 8, 12)),
    lit("convex", distant, diffuse, Relief("convex", 8, 12)),
    lit("concave", distant, diffuse, Relief("concave", 8, 12)),
    lit("multiply", point, diffuse, blend = "Multiply", mode = BlendMode.Multiply),
    lit("screen", point, diffuse, blend = "Screen", mode = BlendMode.Screen),
    lit("overlay", point, diffuse, blend = "Overlay", mode = BlendMode.Overlay),
    lit("normal", point, diffuse, blend = "SrcOver", mode = BlendMode.SrcOver),
    lit("darken", point, diffuse, blend = "Darken", mode = BlendMode.Darken),
    lit("lighten", point, diffuse, blend = "Lighten", mode = BlendMode.Lighten),
    lit("color_dodge", point, diffuse, blend = "ColorDodge", mode = BlendMode.ColorDodge),
    lit("color_burn", point, diffuse, blend = "ColorBurn", mode = BlendMode.ColorBurn),
    lit("hard_light", point, diffuse, blend = "Hardlight", mode = BlendMode.Hardlight),
    lit("soft_light", point, diffuse, blend = "Softlight", mode = BlendMode.Softlight),
)
