package dui.host;

import static dui.host.Hidden.read;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.view.View;
import android.widget.EdgeEffect;
import android.widget.FrameLayout;
import android.widget.ScrollView;
import java.awt.image.BufferedImage;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/** What the pictures of a scroller show at its top edge: the glow, and the stretch. */
final class PictureTakes {
  private static final int WIDTH = 100;
  private static final int HEIGHT = 200;
  private static final int BAND = 10;
  private static final int GLOW = 0;
  private static final int STRETCH = 1;
  private static final int HALF = 128;

  private PictureTakes() {}

  /** Black and white bands, or black alone. */
  private static final class Bands extends View {
    private final int band;

    Bands(Context context, int band) {
      super(context);
      this.band = band;
      setMinimumHeight(HEIGHT * 5);
    }

    @Override
    protected void onDraw(Canvas canvas) {
      canvas.drawColor(Color.BLACK);
      Paint white = new Paint();
      white.setColor(Color.WHITE);
      if (band > 0) for (int top = band; top < getHeight(); top += 2 * band) canvas.drawRect(0, top, getWidth(), top + band, white);
    }
  }

  private static ScrollView scroller(Stage stage, int band) {
    return stage.show(WIDTH, HEIGHT, context -> {
      ScrollView made = new ScrollView(context);
      made.setVerticalScrollBarEnabled(false);
      made.addView(new Bands(context, stage.pixels(band)));
      return made;
    });
  }

  private static EdgeEffect pulled(Stage stage, ScrollView view, int type, float distance) {
    EdgeEffect edge = (EdgeEffect) read(view, "mEdgeGlowTop");
    stage.run(() -> {
      MarkTakes.set(edge, "mEdgeEffectType", type);
      edge.setSize(view.getWidth(), view.getHeight());
      edge.setColor(Color.WHITE);
      edge.onPullDistance(distance, 0.5f);
      view.invalidate();
    });
    stage.step(0);
    return edge;
  }

  private static int light(BufferedImage image, int x, int y) {
    return image.getRGB(x, y) & 0xff;
  }

  /** Where the edge of each band shows; the light of the pixel on it says how far through it is. */
  private static Take stretch(Stage stage, double distance) throws Exception {
    ScrollView view = scroller(stage, BAND);
    pulled(stage, view, STRETCH, (float) distance);
    BufferedImage image = stage.picture(view);
    List<double[]> rows = new ArrayList<>();
    int from = light(image, WIDTH, 0);
    int edge = 1;
    for (int y = 1; y < image.getHeight() - 1; y++) {
      int next = light(image, WIDTH, y + 1);
      if (Math.abs(next - from) < HALF) continue;
      double share = Math.abs(light(image, WIDTH, y) - next) / (double) Math.abs(from - next);
      rows.add(new double[] {edge++ * BAND, stage.dp(y + share)});
      from = next;
      y++;
    }
    return new Take("stretch-picture-" + distance, Map.of("pulled", distance, "container", List.of(WIDTH, HEIGHT)), List.of("content", "shown"), rows);
  }

  /** How deep the glow is in some columns: the light of a column by the light of the glow. */
  private static Take glow(Stage stage, double distance) throws Exception {
    ScrollView view = scroller(stage, 0);
    EdgeEffect edge = pulled(stage, view, GLOW, (float) distance);
    BufferedImage image = stage.picture(view);
    double full = light(image, image.getWidth() / 2, 0);
    List<double[]> rows = new ArrayList<>();
    for (int column = 0; column <= WIDTH / 2; column += BAND / 2) {
      double sum = 0;
      for (int y = 0; y < image.getHeight(); y++) sum += light(image, Math.min(stage.pixels(column), image.getWidth() - 1), y);
      rows.add(new double[] {column, stage.dp(sum / full)});
    }
    return new Take("glow-picture-" + distance, Map.of("pulled", distance, "container", List.of(WIDTH, HEIGHT), "scale", read(edge, "mGlowScaleY"), "alpha", read(edge, "mGlowAlpha"), "light", full / 255), List.of("across", "depth"), rows);
  }

  /**
   * A raised view that fades as one picture with another view inside it. The rows are the light
   * of red, green and blue in the middle row of the view, which stands on a white page.
   */
  private static Take faded(Stage stage, float alpha) throws Exception {
    FrameLayout view = stage.show(WIDTH, WIDTH, context -> {
      FrameLayout made = new FrameLayout(context);
      made.setBackgroundColor(Color.RED);
      made.setElevation(stage.pixels(BAND));
      made.setAlpha(alpha);
      View inside = new View(context);
      inside.setBackgroundColor(Color.BLUE);
      made.addView(inside, new FrameLayout.LayoutParams(stage.pixels(WIDTH / 2), stage.pixels(WIDTH)));
      return made;
    });
    stage.run(() -> stage.page.setBackgroundColor(Color.WHITE));
    stage.step(0);
    BufferedImage image = stage.picture(view);
    List<double[]> rows = new ArrayList<>();
    for (int x = 0; x < WIDTH; x += BAND / 2) {
      Color shown = Color.valueOf(image.getRGB(stage.pixels(x), image.getHeight() / 2));
      rows.add(new double[] {x, shown.red() * 255, shown.green() * 255, shown.blue() * 255});
    }
    return new Take("faded-picture-" + alpha, Map.of("alpha", alpha, "elevation", BAND, "container", List.of(WIDTH, WIDTH), "page", List.of(stage.dp(stage.page.getWidth()), stage.dp(stage.page.getHeight()))), List.of("across", "red", "green", "blue"), rows);
  }

  static List<Take> all(Stage stage) {
    try {
      return List.of(faded(stage, 0.5f), faded(stage, 0.75f), stretch(stage, 0.1), stretch(stage, 0.5), stretch(stage, 1), glow(stage, 0.1), glow(stage, 0.5));
    } catch (Exception error) {
      throw new IllegalStateException(error);
    }
  }
}
