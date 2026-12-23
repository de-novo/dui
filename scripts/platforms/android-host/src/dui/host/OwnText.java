package dui.host;

import android.graphics.Paint;
import android.text.TextPaint;
import android.view.View;
import android.widget.TextView;
import java.lang.reflect.Field;

/**
 * A text that a view of a library draws without a text view: the label of a text field, which
 * moves between two places. Such a view has no public answer about where it draws.
 */
record OwnText(String text, TextPaint paint, float x, float top) {
  /** The text that `view` draws itself, or null. */
  static OwnText of(View view) {
    Object helper = read(view, "collapsingTextHelper");
    if (helper == null || !(read(helper, "text") instanceof CharSequence text) || text.length() == 0) return null;
    return new OwnText(text.toString(), (TextPaint) read(helper, "textPaint"), (Float) read(helper, "currentDrawX"), (Float) read(helper, "currentDrawY"));
  }

  /** Whether a text view without a text draws its hint: a view may name a hint that its parent draws. */
  static boolean drawsHint(TextView view) {
    return read(view, "mHint") instanceof CharSequence hint && hint.length() > 0;
  }

  float width() {
    return paint.measureText(text);
  }

  Paint.FontMetricsInt line() {
    return paint.getFontMetricsInt();
  }

  private static Object read(Object from, String name) {
    for (Class<?> type = from.getClass(); type != null; type = type.getSuperclass()) {
      try {
        Field field = type.getDeclaredField(name);
        field.setAccessible(true);
        return field.get(from);
      } catch (NoSuchFieldException absent) {
        continue;
      } catch (IllegalAccessException closed) {
        throw new IllegalStateException(closed);
      }
    }
    return null;
  }
}
