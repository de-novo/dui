package dui.host;

import android.view.View;
import android.widget.TextView;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.Locale;
import java.util.Set;

/** Public TextView measurements taken after layout and drawing, in device pixels. */
final class TextSizes {
  private TextSizes() {}

  private static void write(Path file, String line) {
    try {
      Files.writeString(file, line + "\n");
    } catch (IOException failure) {
      throw new UncheckedIOException(failure);
    }
  }

  static void invalid(View page, Spec file, Path output) {
    try {
      file.build.in(page.getContext(), Set.of());
    } catch (RuntimeException failure) {
      Throwable cause = failure;
      while (cause.getCause() != null) cause = cause.getCause();
      if (!(cause instanceof IllegalArgumentException)) throw failure;
      write(output, cause.toString());
      return;
    }
    throw new IllegalStateException(file.source + " unexpectedly inflated");
  }

  static void record(View child, Path output) {
    if (!(child instanceof TextView view)) return;
    var layout = view.getLayout();
    if (layout == null || view.getLineCount() < 1) throw new IllegalStateException("No attached line");
    var paint = view.getPaint().getFontMetricsInt();
    String sizes = Arrays.toString(view.getAutoSizeTextAvailableSizes()).replace(" ", "");
    write(output, String.format(Locale.US, "%d %d %d %d %f %f %d %d %d %d %d %d %d %d %d %s",
        view.getAutoSizeTextType(), view.getAutoSizeStepGranularity(), view.getAutoSizeMinTextSize(),
        view.getAutoSizeMaxTextSize(), view.getTextSize(), layout.getLineWidth(0), view.getBaseline(),
        layout.getLineEnd(0), layout.getEllipsisCount(0), layout.getLineCount(), view.getLineHeight(),
        paint.top, paint.ascent, paint.descent, paint.bottom, sizes));
  }
}
