package dui.host;

import static dui.host.Hidden.read;

import android.graphics.Canvas;
import android.graphics.ColorFilter;
import android.graphics.PixelFormat;
import android.graphics.RecordingCanvas;
import android.graphics.RenderNode;
import android.graphics.drawable.Drawable;
import android.widget.EdgeEffect;
import android.widget.ProgressBar;
import java.lang.reflect.Field;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/** What a control draws by itself: an endless progress mark, and the edge of a scroller. */
final class MarkTakes {
  private static final int WIDTH = 200;
  private static final int HEIGHT = 400;
  /** The two values of `EdgeEffect.mEdgeEffectType`: that of Android 11, and that since 12. */
  private static final Map<String, Integer> EDGES = Map.of("glow", 0, "stretch", 1);

  private MarkTakes() {}

  /** A picture that keeps the level it is given, as `rotate` and `clip` drawables read it. */
  static final class Level extends Drawable {
    @Override
    public void draw(Canvas canvas) {}

    @Override
    public void setAlpha(int alpha) {}

    @Override
    public void setColorFilter(ColorFilter filter) {}

    @Override
    public int getOpacity() {
      return PixelFormat.TRANSLUCENT;
    }

    @Override
    protected boolean onLevelChange(int level) {
      return true;
    }
  }

  private static Take endless(Stage stage, String behavior, int duration) {
    Level level = new Level();
    ProgressBar view = stage.show(40, 40, context -> {
      android.util.AttributeSet none = null;
      ProgressBar made = new ProgressBar(context, none, android.R.attr.progressBarStyle);
      set(made, "mBehavior", behavior.equals("repeat") ? 1 : 2);
      if (duration > 0) set(made, "mDuration", duration);
      made.setIndeterminateDrawable(level);
      return made;
    });
    int length = (Integer) read(view, "mDuration");
    // The first frame starts it.
    List<double[]> frames = stage.record(() -> {}, length * 5 / 2, length / 20, 5, () -> new double[] {level.getLevel() / 10000.0});
    return Take.of("indeterminate-" + behavior + (duration > 0 ? "-" + duration : ""), Map.of("indeterminateBehavior", behavior, "indeterminateDuration", length), "level", frames);
  }

  static void set(Object of, String name, Object value) throws ReflectiveOperationException {
    for (Class<?> type = of.getClass(); type != null; type = type.getSuperclass()) {
      for (Field field : type.getDeclaredFields()) {
        if (!field.getName().equals(name)) continue;
        field.setAccessible(true);
        field.set(of, value);
        return;
      }
    }
    throw new NoSuchFieldException(name);
  }

  /** Draws the effect as a window does, on a canvas that records. */
  private static void draw(EdgeEffect edge, RenderNode node) {
    RecordingCanvas canvas = node.beginRecording();
    edge.draw(canvas);
    node.endRecording();
  }

  private static Take edge(Stage stage, String type, String way, double amount) {
    EdgeEffect edge = stage.make(EdgeEffect::new);
    RenderNode node = stage.make(context -> new RenderNode("edge"));
    boolean flies = way.equals("absorb");
    List<double[]> frames = stage.record(() -> {
      set(edge, "mEdgeEffectType", EDGES.get(type));
      node.setPosition(0, 0, stage.pixels(WIDTH), stage.pixels(HEIGHT));
      edge.setSize(stage.pixels(WIDTH), stage.pixels(HEIGHT));
      if (flies) edge.onAbsorb(stage.pixels(amount));
      else {
        edge.onPullDistance((float) amount, 0.5f);
        draw(edge, node);
        edge.onRelease();
      }
    }, 1200, 10, () -> {
      draw(edge, node);
      return new double[] {(Float) read(edge, "mDistance"), (Float) read(edge, "mGlowAlpha"), (Float) read(edge, "mGlowScaleY"), edge.isFinished() ? 0 : 1};
    });
    return Take.of(type + "-" + way + "-" + amount, Map.of(flies ? "velocity" : "pulled", amount, "container", List.of(WIDTH, HEIGHT), "color", Facts.hex(edge.getColor())), "distance alpha scale running", frames);
  }

  static List<Take> all(Stage stage) {
    List<Take> takes = new ArrayList<>();
    takes.add(endless(stage, "repeat", 0));
    takes.add(endless(stage, "cycle", 1000));
    for (String type : List.of("glow", "stretch")) {
      for (double velocity : new double[] {500, 2000, 6000}) takes.add(edge(stage, type, "absorb", velocity));
      takes.add(edge(stage, type, "pull", 0.3));
    }
    return takes;
  }
}
