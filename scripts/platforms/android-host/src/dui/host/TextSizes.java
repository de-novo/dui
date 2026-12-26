package dui.host;

import static com.android.ide.common.rendering.api.ResourceNamespace.RES_AUTO;

import android.view.View;
import android.widget.TextView;
import com.android.layoutlib.bridge.android.BridgeContext;
import com.android.layoutlib.bridge.android.BridgeXmlBlockParser;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.Locale;
import org.kxml2.io.KXmlParser;
import org.xmlpull.v1.XmlPullParser;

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

  // BridgeInflater catches constructor exceptions and draws a placeholder.
  // Supply the XML attributes to the same SDK constructor directly instead.
  static void invalid(View page, Path file, Path output) {
    try (var reader = Files.newBufferedReader(file)) {
      KXmlParser input = new KXmlParser();
      input.setFeature(XmlPullParser.FEATURE_PROCESS_NAMESPACES, true);
      input.setInput(reader);
      var attributes = new BridgeXmlBlockParser(input, (BridgeContext) page.getContext(), RES_AUTO);
      while (attributes.next() != XmlPullParser.START_TAG) {
        if (attributes.getEventType() == XmlPullParser.END_DOCUMENT) throw new IOException("Missing root");
      }
      if (!"TextView".equals(attributes.getName())) throw new IOException("Expected TextView");
      try {
        new TextView(page.getContext(), attributes);
      } catch (IllegalArgumentException error) {
        if (!error.toString().toLowerCase(Locale.US).contains("auto-size")) throw error;
        write(output, error.toString());
        return;
      }
    } catch (Exception failure) {
      throw new IllegalStateException(file.toString(), failure);
    }
    throw new IllegalStateException(file + " unexpectedly inflated");
  }

  static void record(View child, Path output) {
    if (!(child instanceof TextView view)) return;
    var layout = view.getLayout();
    if (layout == null || view.getLineCount() < 1) throw new IllegalStateException("No attached line");
    var brush = view.getPaint();
    var paint = brush.getFontMetricsInt();
    var x = new StringBuilder();
    for (int offset = 0; offset <= layout.getLineEnd(0); offset++) {
      if (offset > 0) x.append(",");
      x.append(layout.getPrimaryHorizontal(offset));
    }
    write(output.resolveSibling(output.getFileName() + ".positions"), String.format(Locale.US,
        "%b %b %d %b %d %d %d %s", view.getIncludeFontPadding(), brush.isSubpixelText(),
        brush.getHinting(), brush.isAntiAlias(), layout.getLineTop(0), layout.getLineBaseline(0),
        layout.getLineBottom(0), x));
    String sizes = Arrays.toString(view.getAutoSizeTextAvailableSizes()).replace(" ", "");
    write(output, String.format(Locale.US, "%d %d %d %d %f %f %d %d %d %d %d %d %d %d %d %s",
        view.getAutoSizeTextType(), view.getAutoSizeStepGranularity(), view.getAutoSizeMinTextSize(),
        view.getAutoSizeMaxTextSize(), view.getTextSize(), layout.getLineWidth(0), view.getBaseline(),
        layout.getLineEnd(0), layout.getEllipsisCount(0), layout.getLineCount(), view.getLineHeight(),
        paint.top, paint.ascent, paint.descent, paint.bottom, sizes));
  }
}
