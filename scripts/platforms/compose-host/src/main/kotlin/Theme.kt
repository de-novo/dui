// The Material 3 theme the host draws in: the baseline color schemes, and the type scale in
// Roboto loaded from files, since desktop Compose would otherwise set it in the system font.
import androidx.compose.material3.Typography
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.platform.Font
import java.io.File

class Theme(fonts: File) {
    private val roboto = FontFamily(
        Font(File(fonts, "Roboto-Regular.ttf"), FontWeight.Normal),
        Font(File(fonts, "Roboto-Medium.ttf"), FontWeight.Medium),
        Font(File(fonts, "Roboto-Bold.ttf"), FontWeight.Bold),
    )

    private fun TextStyle.inRoboto() = copy(fontFamily = roboto)

    val typography: Typography = Typography().run {
        Typography(
            displayLarge = displayLarge.inRoboto(),
            displayMedium = displayMedium.inRoboto(),
            displaySmall = displaySmall.inRoboto(),
            headlineLarge = headlineLarge.inRoboto(),
            headlineMedium = headlineMedium.inRoboto(),
            headlineSmall = headlineSmall.inRoboto(),
            titleLarge = titleLarge.inRoboto(),
            titleMedium = titleMedium.inRoboto(),
            titleSmall = titleSmall.inRoboto(),
            bodyLarge = bodyLarge.inRoboto(),
            bodyMedium = bodyMedium.inRoboto(),
            bodySmall = bodySmall.inRoboto(),
            labelLarge = labelLarge.inRoboto(),
            labelMedium = labelMedium.inRoboto(),
            labelSmall = labelSmall.inRoboto(),
        )
    }
}
