// The font the host draws in. Android sets a text that names no family, and one that names
// the sans-serif, in Roboto; desktop Compose would take the system font of the machine. The
// resolver keeps its hook for that to itself, so the host reaches past its visibility.
@file:Suppress("INVISIBLE_MEMBER", "INVISIBLE_REFERENCE")

import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontFamilyResolverImpl
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.font.PlatformResolveInterceptor
import androidx.compose.ui.text.platform.Font
import java.io.File

class Fonts(directory: File) {
    private val roboto = FontFamily(
        Font(File(directory, "Roboto-Regular.ttf"), FontWeight.Normal),
        Font(File(directory, "Roboto-Medium.ttf"), FontWeight.Medium),
        Font(File(directory, "Roboto-Bold.ttf"), FontWeight.Bold),
    )

    private val asOnAndroid = object : PlatformResolveInterceptor {
        override fun interceptFontFamily(fontFamily: FontFamily?): FontFamily? = when (fontFamily) {
            null, FontFamily.Default, FontFamily.SansSerif -> roboto
            else -> fontFamily
        }
    }

    /** The resolver of the machine, with Android's default font. */
    fun over(machine: FontFamily.Resolver): FontFamily.Resolver =
        FontFamilyResolverImpl((machine as FontFamilyResolverImpl).platformFontLoader, asOnAndroid)
}
