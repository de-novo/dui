// The color scheme of the app around every case: the usual one of Material 3, or the one whose
// colors the file in DUI_COMPOSE_SCHEME names, a line such as `light primary #2e7d32` for each.
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.ui.graphics.Color
import java.io.File

private val given: Map<Pair<String, String>, Color> by lazy {
    val file = System.getenv("DUI_COMPOSE_SCHEME")?.let(::File)
    file?.readLines().orEmpty().filter { it.isNotBlank() }.associate { line ->
        val (scheme, role, color) = line.split(" ")
        (scheme to role) to Color(0xff000000 or color.removePrefix("#").toLong(16))
    }
}

fun appColors(dark: Boolean): ColorScheme {
    val usual = if (dark) darkColorScheme() else lightColorScheme()
    if (given.isEmpty()) return usual
    val scheme = if (dark) "dark" else "light"
    fun of(role: String) = given.getValue(scheme to role)
    return usual.copy(
        primary = of("primary"),
        onPrimary = of("onPrimary"),
        primaryContainer = of("primaryContainer"),
        onPrimaryContainer = of("onPrimaryContainer"),
        inversePrimary = of("inversePrimary"),
        secondary = of("secondary"),
        onSecondary = of("onSecondary"),
        secondaryContainer = of("secondaryContainer"),
        onSecondaryContainer = of("onSecondaryContainer"),
        tertiary = of("tertiary"),
        onTertiary = of("onTertiary"),
        tertiaryContainer = of("tertiaryContainer"),
        onTertiaryContainer = of("onTertiaryContainer"),
        background = of("background"),
        onBackground = of("onBackground"),
        surface = of("surface"),
        onSurface = of("onSurface"),
        surfaceVariant = of("surfaceVariant"),
        onSurfaceVariant = of("onSurfaceVariant"),
        surfaceTint = of("surfaceTint"),
        inverseSurface = of("inverseSurface"),
        inverseOnSurface = of("inverseOnSurface"),
        error = of("error"),
        onError = of("onError"),
        errorContainer = of("errorContainer"),
        onErrorContainer = of("onErrorContainer"),
        outline = of("outline"),
        outlineVariant = of("outlineVariant"),
        scrim = of("scrim"),
        surfaceBright = of("surfaceBright"),
        surfaceDim = of("surfaceDim"),
        surfaceContainer = of("surfaceContainer"),
        surfaceContainerHigh = of("surfaceContainerHigh"),
        surfaceContainerHighest = of("surfaceContainerHighest"),
        surfaceContainerLow = of("surfaceContainerLow"),
        surfaceContainerLowest = of("surfaceContainerLowest"),
        primaryFixed = of("primaryFixed"),
        primaryFixedDim = of("primaryFixedDim"),
        onPrimaryFixed = of("onPrimaryFixed"),
        onPrimaryFixedVariant = of("onPrimaryFixedVariant"),
        secondaryFixed = of("secondaryFixed"),
        secondaryFixedDim = of("secondaryFixedDim"),
        onSecondaryFixed = of("onSecondaryFixed"),
        onSecondaryFixedVariant = of("onSecondaryFixedVariant"),
        tertiaryFixed = of("tertiaryFixed"),
        tertiaryFixedDim = of("tertiaryFixedDim"),
        onTertiaryFixed = of("onTertiaryFixed"),
        onTertiaryFixedVariant = of("onTertiaryFixedVariant"),
    )
}
