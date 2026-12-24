package dui.host;

import android.graphics.Paint;
import android.graphics.Rect;
import android.graphics.RectF;
import android.graphics.drawable.Drawable;
import android.text.Layout;
import android.text.TextPaint;
import android.view.View;
import android.view.ViewGroup;
import android.widget.CompoundButton;
import android.widget.ImageView;
import android.widget.ProgressBar;
import android.widget.SeekBar;
import android.widget.Switch;
import android.widget.TextView;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/** What the public API answers about a laid out view, in dp from its top left corner. */
final class Facts {
  private static final double PRECISION = 1000;
  private final View root;
  private final double density;
  private final int[] origin = new int[2];
  final List<Map<String, Object>> nodes = new ArrayList<>();
  final List<Map<String, Object>> labels = new ArrayList<>();
  /** The color of each text, in the order of the labels: the only fact that a scheme changes. */
  final List<String> colors = new ArrayList<>();

  Facts(View root) {
    this.root = root;
    density = root.getResources().getDisplayMetrics().density;
    root.getLocationInWindow(origin);
    visit(root);
  }

  Map<String, Object> frame() {
    return Map.of("width", dp(root.getWidth()), "height", dp(root.getHeight()));
  }

  private double dp(double pixels) {
    return Math.round(pixels / density * PRECISION) / PRECISION;
  }

  private Map<String, Object> rect(double x, double y, double width, double height) {
    Map<String, Object> rect = new LinkedHashMap<>();
    rect.put("x", dp(x));
    rect.put("y", dp(y));
    rect.put("width", dp(width));
    rect.put("height", dp(height));
    return rect;
  }

  private void visit(View view) {
    if (view.getVisibility() != View.VISIBLE || view.getWidth() == 0) return;
    int[] at = new int[2];
    view.getLocationInWindow(at);
    int x = at[0] - origin[0];
    int y = at[1] - origin[1];
    Map<String, Object> node = new LinkedHashMap<>();
    node.put("name", view.getClass().getSimpleName());
    // An identifier that the view made itself has no package and no name.
    if (view.getId() > 0xffffff) node.put("id", idOf(view));
    node.put("frame", rect(x, y, view.getWidth(), view.getHeight()));
    // The height with what a pressed view rises.
    if (view.getZ() != 0) node.put("elevation", dp(view.getZ()));
    Map<String, Object> drawables = drawables(view, x, y);
    if (!drawables.isEmpty()) node.put("drawables", drawables);
    nodes.add(node);
    if (view instanceof TextView text && text.getLayout() != null) label(text, x, y);
    if (OwnText.of(view) instanceof OwnText own) label(own, x, y);
    if (view instanceof ViewGroup group) for (int child = 0; child < group.getChildCount(); child++) visit(group.getChildAt(child));
  }

  private static String idOf(View view) {
    return view.getResources().getResourceEntryName(view.getId());
  }

  /** Where the pictures of a view stand. */
  private Map<String, Object> drawables(View view, int x, int y) {
    Map<String, Object> found = new LinkedHashMap<>();
    place(found, "background", view.getBackground(), x, y);
    if (view instanceof Switch one) {
      place(found, "track", one.getTrackDrawable(), x, y);
      place(found, "thumb", one.getThumbDrawable(), x, y);
    } else if (view instanceof CompoundButton one) place(found, "button", one.getButtonDrawable(), x, y);
    if (view instanceof ImageView one && one.getDrawable() != null) {
      RectF at = new RectF(one.getDrawable().getBounds());
      one.getImageMatrix().mapRect(at);
      if (!at.isEmpty()) found.put("image", rect(x + one.getPaddingLeft() + at.left, y + one.getPaddingTop() + at.top, at.width(), at.height()));
    }
    if (view instanceof ProgressBar one) {
      int left = x + one.getPaddingLeft();
      int top = y + one.getPaddingTop();
      place(found, "progress", one.isIndeterminate() ? one.getIndeterminateDrawable() : one.getProgressDrawable(), left, top);
      // A thumb hangs over the ends of the track by its offset.
      if (view instanceof SeekBar seek) place(found, "thumb", seek.getThumb(), left - seek.getThumbOffset(), top);
    }
    return found;
  }

  private void place(Map<String, Object> found, String name, Drawable drawable, int x, int y) {
    if (drawable == null) return;
    Rect at = drawable.getBounds();
    if (!at.isEmpty()) found.put(name, rect(x + at.left, y + at.top, at.width(), at.height()));
  }

  /** The box around the lines of a text, with its font. */
  private void label(TextView view, int x, int y) {
    CharSequence shown = view.length() > 0 ? view.getText() : view.getHint();
    if (shown == null || shown.length() == 0 || (view.length() == 0 && !OwnText.drawsHint(view))) return;
    Layout layout = view.getLayout();
    double left = Double.MAX_VALUE;
    double right = 0;
    for (int line = 0; line < layout.getLineCount(); line++) {
      left = Math.min(left, layout.getLineLeft(line));
      right = Math.max(right, layout.getLineRight(line));
    }
    // The layout of an empty view is that of its text; the hint has the width of its own glyphs.
    if (view.length() == 0) right = left + view.getPaint().measureText(shown.toString());
    double top = y + view.getBaseline() - layout.getLineBaseline(0);
    label(shown.toString(), rect(x + view.getTotalPaddingLeft() + left - view.getScrollX(), top, right - left, layout.getHeight()), y + view.getBaseline(), view.getPaint());
    colors.add(hex(view.length() > 0 ? view.getCurrentTextColor() : view.getCurrentHintTextColor()));
  }

  private void label(OwnText own, int x, int y) {
    Paint.FontMetricsInt line = own.line();
    double top = y + own.top();
    label(own.text(), rect(x + own.x(), top, own.width(), line.descent - line.ascent), top - line.ascent, own.paint());
    colors.add(hex(own.paint().getColor()));
  }

  private void label(String text, Map<String, Object> frame, double baseline, TextPaint paint) {
    Map<String, Object> font = new LinkedHashMap<>();
    font.put("size", dp(paint.getTextSize()));
    font.put("weight", paint.getTypeface() == null ? 400 : paint.getTypeface().getWeight());
    if (paint.getLetterSpacing() != 0) font.put("letterSpacing", Math.round(paint.getLetterSpacing() * PRECISION) / PRECISION);
    // A line that is a little too long for its view is drawn narrower.
    if (paint.getTextScaleX() != 1) font.put("scaleX", Math.round(paint.getTextScaleX() * PRECISION) / PRECISION);
    Map<String, Object> label = new LinkedHashMap<>();
    label.put("text", text);
    label.put("frame", frame);
    label.put("baseline", dp(baseline));
    label.put("font", font);
    labels.add(label);
  }

  /** A color as #rrggbb, or #rrggbbaa when it is not opaque. */
  static String hex(int color) {
    String rgb = String.format("#%06x", color & 0xffffff);
    int alpha = color >>> 24;
    return alpha == 0xff ? rgb : rgb + String.format("%02x", alpha);
  }
}
