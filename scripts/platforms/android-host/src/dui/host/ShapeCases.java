package dui.host;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Outline;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.drawable.GradientDrawable;
import android.text.SpannableString;
import android.text.Spanned;
import android.text.style.BulletSpan;
import android.view.View;
import android.widget.FrameLayout;
import java.io.IOException;
import java.nio.file.Files;
import java.util.List;

/** Independent SDK calls. Only the source arguments are shared with the model fixtures. */
final class ShapeCases extends View {
  private static final int INK = 0xff204080;
  private final int scale;
  private final String kind;
  private final int amount;
  private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);

  static List<Spec> read(String file) throws IOException {
    return Files.readAllLines(java.nio.file.Path.of(file)).stream().map(row -> {
      String[] fields = row.split("\t");
      return new Spec("shape", fields[0], (context, states) -> {
        FrameLayout room = new FrameLayout(context);
        ShapeCases view = new ShapeCases(context, fields);
        int width = Integer.parseInt(fields[3]);
        int height = Integer.parseInt(fields[4]);
        FrameLayout parent = room;
        if (view.kind.equals("scope")) {
          parent = new FrameLayout(context);
          parent.setClipChildren(false);
          room.addView(parent, width * view.scale, height * view.scale);
        }
        parent.addView(view, width * view.scale, height * view.scale);
        return room;
      });
    }).toList();
  }

  private ShapeCases(Context context, String[] fields) {
    super(context);
    kind = fields[1];
    float density = getResources().getDisplayMetrics().density;
    scale = Math.round(density);
    if (scale != density || (scale != 1 && scale != 2)) throw new IllegalArgumentException("density");
    int value = Integer.parseInt(fields[scale == 2 && fields.length == 7 ? 6 : 2]);
    int stroke = fields.length == 7 ? Integer.parseInt(fields[5]) : 2;
    amount = value < 0 ? -1 : value * scale;
    paint.setColor(INK);
    if (kind.equals("gap") || kind.equals("dash")) {
      GradientDrawable shape = new GradientDrawable();
      boolean gap = kind.equals("gap");
      // The first call stays in force if the second is omitted.
      shape.setStroke(stroke * scale, INK, gap ? 7 * scale : 0, gap ? 0 : 3 * scale);
      if (amount >= 0) shape.setStroke(stroke * scale, INK, gap ? 7 * scale : amount, gap ? amount : 3 * scale);
      setBackground(shape);
    }
  }

  @Override
  protected void onDraw(Canvas canvas) {
    switch (kind) {
      case "clip", "field", "round", "scope", "outline" -> clipped(canvas);
      case "size", "space" -> marker(canvas);
      case "dash", "gap" -> { /* The drawable is the entire control. */ }
      default -> throw new IllegalArgumentException(kind);
    }
  }

  private void clipped(Canvas canvas) {
    int radius = amount < 0 && kind.equals("round") ? 16 * scale : amount;
    if (kind.equals("outline") && amount < 0) {
      GradientDrawable background = new GradientDrawable();
      background.setCornerRadius(16 * scale);
      background.setBounds(0, 0, getWidth(), getHeight());
      Outline outline = new Outline();
      background.getOutline(outline);
      if (outline.getRadius() != 16 * scale) throw new IllegalStateException("unexpected outline");
      radius = Math.round(outline.getRadius());
    }
    int save = canvas.save();
    if (radius >= 0) {
      Path path = new Path();
      path.addRoundRect(0, 0, getWidth(), getHeight(), radius, radius, Path.Direction.CW);
      canvas.clipPath(path);
    }
    if (kind.equals("field")) {
      canvas.drawColor(INK);
    } else {
      for (int inset : new int[]{0, 6, 15}) {
        int edge = inset * scale;
        int side = 3 * scale;
        for (int x : new int[]{edge, getWidth() - edge - side}) {
          for (int y : new int[]{edge, getHeight() - edge - side}) {
            canvas.drawRect(x, y, x + side, y + side, paint);
          }
        }
      }
    }
    canvas.restoreToCount(save);
  }

  private void marker(Canvas canvas) {
    BulletSpan base = new BulletSpan();
    int gap = kind.equals("size") ? 6 * scale : amount;
    BulletSpan span;
    if (kind.equals("size")) {
      span = amount < 0 ? new BulletSpan(gap, INK) : new BulletSpan(gap, INK, amount / 2);
    } else {
      span = amount < 0 ? base : new BulletSpan(gap);
    }
    SpannableString line = new SpannableString(" ");
    line.setSpan(span, 0, 1, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
    int leading = span.getLeadingMargin(true);
    System.out.printf("bullet %s %d %d %d %d %d%n", kind, scale, amount, span.getBulletRadius(), span.getGapWidth(), leading);
    span.drawLeadingMargin(canvas, paint, 32 * scale - leading, 1, 0, 24 * scale, getHeight(), line, 0, 1, true, null);
  }
}
