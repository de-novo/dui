package dui.host;

import static dui.host.Hidden.answer;
import static dui.host.Hidden.read;

import android.animation.ArgbEvaluator;
import android.animation.ObjectAnimator;
import android.graphics.Matrix;
import android.graphics.Path;
import android.graphics.PathMeasure;
import android.graphics.RectF;
import android.content.res.Resources;
import android.graphics.drawable.AnimatedStateListDrawable;
import android.graphics.drawable.AnimatedVectorDrawable;
import android.util.PathParser;
import android.view.animation.LinearInterpolator;
import android.widget.ImageView;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/**
 * What the framework's own animated vectors change over time, read from the nodes of their
 * vector at each frame: the values of groups and paths, and the length and the bounds of the points
 * of a path (Path.computeBounds) for its outline. They run on the animator of the UI thread, as a
 * software canvas runs them.
 */
final class VectorTakes {
  private static final int EVERY = 16;
  private static final float SCALE = 100_000;
  private static final int BACK = 560;
  private static final int ON = 1;
  private static final int OFF = 2;

  private VectorTakes() {}

  /** One value of a node of the vector: `name.getter`, or `name.bounds` for the outline. */
  record Read(String node, String what) {}

  /** A color that an animator changes, as `valueType="colorType"` inflates it. */
  static final class Paint {
    int color;

    public void setColor(int value) {
      color = value;
    }
  }

  private static double[] values(Object vector, List<Read> reads) {
    List<Double> found = new ArrayList<>();
    for (Read read : reads) {
      Object node = answer(vector, "getTargetByName", read.node());
      if (!read.what().equals("bounds")) {
        found.add(((Number) answer(node, read.what())).doubleValue());
        continue;
      }
      Path path = new Path();
      PathParser.createPathFromPathData(path, (PathParser.PathData) answer(node, "getPathData"));
      RectF box = new RectF();
      path.computeBounds(box, true);
      found.add(length(path));
      found.add((double) box.left);
      found.add((double) box.top);
      found.add((double) box.right);
      found.add((double) box.bottom);
    }
    return found.stream().mapToDouble(Double::doubleValue).toArray();
  }

  /** The length of all contours of a path, measured on it at a hundred thousand times its size,
   * so that Skia flattens even the smallest curves finely enough for the thousandths of a unit
   * that a take keeps. */
  private static double length(Path path) {
    Path large = new Path(path);
    Matrix scale = new Matrix();
    scale.setScale(SCALE, SCALE);
    large.transform(scale);
    PathMeasure measure = new PathMeasure(large, false);
    double total = 0;
    do total += measure.getLength(); while (measure.nextContour());
    return total / SCALE;
  }

  private static String columns(List<Read> reads) {
    List<String> names = new ArrayList<>();
    for (Read read : reads) {
      if (!read.what().equals("bounds")) names.add(read.node() + "." + read.what());
      else for (String side : List.of("length", "left", "top", "right", "bottom")) names.add(read.node() + "." + side);
    }
    return String.join(" ", names);
  }

  /**
   * The animated vector `name`, started or reversed, `until` ms. It is not drawn: layoutlib runs
   * every animator at the frame time of Studio's preview each time it draws one
   * (AnimatedVectorDrawable_VectorDrawableAnimatorUI_Delegate), which would hold them still.
   */
  static Take vector(Stage stage, String name, boolean reversed, int until, List<Read> reads) {
    stage.show(48, 48, context -> new ImageView(context));
    AnimatedVectorDrawable drawable = stage.make(context -> (AnimatedVectorDrawable) context.getDrawable(context.getResources().getIdentifier(name, "drawable", "android")));
    stage.run(drawable::forceAnimationOnUI);
    Object vector = read(read(drawable, "mAnimatedVectorState"), "mVectorDrawable");
    List<double[]> frames = stage.record(reversed ? drawable::reverse : drawable::start, until, EVERY, () -> values(vector, reads));
    return Take.of("vector-" + name + (reversed ? "-reversed" : ""), Map.of("drawable", "@android:drawable/" + name, "reversed", reversed), columns(reads), frames);
  }

  /**
   * An animated-selector with one reversible transition, from unchecked to checked, by the radio
   * button's animated vector: checked at 0 ms, unchecked again at `BACK` ms. The way back runs
   * the same drawable backwards (AnimatedStateListDrawable.selectTransition).
   */
  private static Take selector(Stage stage, List<Read> reads) {
    stage.show(48, 48, context -> new ImageView(context));
    int[] checked = {android.R.attr.state_checked};
    AnimatedStateListDrawable selector = stage.make(context -> {
      Resources resources = context.getResources();
      AnimatedVectorDrawable way = (AnimatedVectorDrawable) context.getDrawable(resources.getIdentifier("btn_radio_off_to_on_mtrl_animation", "drawable", "android"));
      way.forceAnimationOnUI();
      AnimatedStateListDrawable made = new AnimatedStateListDrawable();
      made.addState(checked, context.getDrawable(resources.getIdentifier("btn_radio_on_mtrl", "drawable", "android")), ON);
      made.addState(new int[0], context.getDrawable(resources.getIdentifier("btn_radio_off_mtrl", "drawable", "android")), OFF);
      made.addTransition(OFF, ON, way, true);
      made.setState(new int[0]);
      made.jumpToCurrentState();
      return made;
    });
    AnimatedVectorDrawable way = (AnimatedVectorDrawable) Hidden.answer(read(selector, "mState"), "getChild", 2);
    Object vector = read(read(way, "mAnimatedVectorState"), "mVectorDrawable");
    List<double[]> frames = new ArrayList<>(stage.record(() -> selector.setState(checked), BACK - EVERY, EVERY, () -> values(vector, reads)));
    for (double[] row : stage.record(() -> selector.setState(new int[0]), BACK, EVERY, () -> values(vector, reads))) {
      row[0] += BACK;
      frames.add(row);
    }
    return Take.of("vector-selector-reversible", Map.of("transition", "unchecked to checked, reversible", "drawable", "@android:drawable/btn_radio_off_to_on_mtrl_animation", "back", BACK), columns(reads), frames);
  }

  /** Two colors that ArgbEvaluator blends over 320 ms, linearly: alpha, red, green, blue. */
  private static Take argb(Stage stage) {
    Paint paint = new Paint();
    ObjectAnimator animator = stage.make(context -> ObjectAnimator.ofArgb(paint, "color", 0xff2196f3, 0x40ff5722));
    animator.setDuration(320);
    animator.setInterpolator(new LinearInterpolator());
    List<double[]> frames = stage.record(animator::start, 352, EVERY, () -> new double[] {paint.color >>> 24, (paint.color >> 16) & 0xff, (paint.color >> 8) & 0xff, paint.color & 0xff});
    return Take.of("vector-argb", Map.of("from", "#2196f3ff", "to", "#ff572240", "duration", 320, "evaluator", ArgbEvaluator.class.getSimpleName()), "alpha red green blue", frames);
  }

  static List<Take> all(Stage stage) {
    List<Read> radio = List.of(new Read("ring_outer", "getScaleX"), new Read("ring_outer_path", "getStrokeWidth"), new Read("dot_group", "getScaleX"));
    List<Read> checkbox = List.of(new Read("icon_null", "getScaleX"), new Read("box_outer_merged", "bounds"), new Read("box_outer_merged", "getFillAlpha"), new Read("box_inner_merged", "bounds"), new Read("box_inner_merged", "getFillAlpha"));
    List<Read> progress = List.of(new Read("progressBar", "getTrimPathStart"), new Read("progressBar", "getTrimPathEnd"), new Read("progressBar", "getTrimPathOffset"), new Read("root", "getRotation"));
    return List.of(
        vector(stage, "btn_radio_off_to_on_mtrl_animation", false, 560, radio),
        vector(stage, "btn_radio_off_to_on_mtrl_animation", true, 560, radio),
        vector(stage, "btn_checkbox_unchecked_to_checked_mtrl_animation", false, 560, checkbox),
        vector(stage, "progress_indeterminate_anim_medium_material", false, 1600, progress),
        selector(stage, radio),
        argb(stage));
  }
}
