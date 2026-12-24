package dui.host;

import android.content.res.TypedArray;
import android.graphics.Insets;
import android.graphics.Matrix;
import android.view.View;
import android.view.animation.Animation;
import android.view.animation.AnimationUtils;
import android.view.animation.PathInterpolator;
import android.view.animation.Transformation;
import android.widget.FrameLayout;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * The movements of a window that a navigation starts: the theme names a window animation style,
 * the style names a resource for each attribute, and the framework runs that resource on the
 * window, whose parent is the screen. Each take reads the whole way from the theme.
 */
final class WindowTakes {
  private static final int EVERY = 20;
  /** The window, as large as the screen. */
  private static final int WIDTH = 360;
  private static final int HEIGHT = 640;
  /** The attributes of a window animation style, with their ids in the framework. */
  private static final Map<String, Integer> ATTRIBUTES = new LinkedHashMap<>();

  static {
    ATTRIBUTES.put("activityOpenEnterAnimation", android.R.attr.activityOpenEnterAnimation);
    ATTRIBUTES.put("activityOpenExitAnimation", android.R.attr.activityOpenExitAnimation);
    ATTRIBUTES.put("activityCloseEnterAnimation", android.R.attr.activityCloseEnterAnimation);
    ATTRIBUTES.put("activityCloseExitAnimation", android.R.attr.activityCloseExitAnimation);
    ATTRIBUTES.put("taskOpenEnterAnimation", android.R.attr.taskOpenEnterAnimation);
    ATTRIBUTES.put("taskOpenExitAnimation", android.R.attr.taskOpenExitAnimation);
    ATTRIBUTES.put("taskCloseEnterAnimation", android.R.attr.taskCloseEnterAnimation);
    ATTRIBUTES.put("taskCloseExitAnimation", android.R.attr.taskCloseExitAnimation);
    ATTRIBUTES.put("taskToFrontEnterAnimation", android.R.attr.taskToFrontEnterAnimation);
    ATTRIBUTES.put("taskToFrontExitAnimation", android.R.attr.taskToFrontExitAnimation);
    ATTRIBUTES.put("taskToBackEnterAnimation", android.R.attr.taskToBackEnterAnimation);
    ATTRIBUTES.put("taskToBackExitAnimation", android.R.attr.taskToBackExitAnimation);
    ATTRIBUTES.put("launchTaskBehindTargetAnimation", android.R.attr.launchTaskBehindTargetAnimation);
    ATTRIBUTES.put("launchTaskBehindSourceAnimation", android.R.attr.launchTaskBehindSourceAnimation);
    ATTRIBUTES.put("wallpaperOpenEnterAnimation", android.R.attr.wallpaperOpenEnterAnimation);
    ATTRIBUTES.put("wallpaperOpenExitAnimation", android.R.attr.wallpaperOpenExitAnimation);
    ATTRIBUTES.put("wallpaperCloseEnterAnimation", android.R.attr.wallpaperCloseEnterAnimation);
    ATTRIBUTES.put("wallpaperCloseExitAnimation", android.R.attr.wallpaperCloseExitAnimation);
    ATTRIBUTES.put("wallpaperIntraOpenEnterAnimation", android.R.attr.wallpaperIntraOpenEnterAnimation);
    ATTRIBUTES.put("wallpaperIntraOpenExitAnimation", android.R.attr.wallpaperIntraOpenExitAnimation);
    ATTRIBUTES.put("wallpaperIntraCloseEnterAnimation", android.R.attr.wallpaperIntraCloseEnterAnimation);
    ATTRIBUTES.put("wallpaperIntraCloseExitAnimation", android.R.attr.wallpaperIntraCloseExitAnimation);
    ATTRIBUTES.put("windowEnterAnimation", android.R.attr.windowEnterAnimation);
    ATTRIBUTES.put("windowExitAnimation", android.R.attr.windowExitAnimation);
  }

  /** The window animation styles that the themes of the framework name. */
  private static final List<String> STYLES = List.of("Animation.Activity", "Animation.Dialog", "Animation.Toast", "Animation.InputMethod", "Animation.Translucent");

  private WindowTakes() {}

  /** The resource that a style names for an attribute, or 0. */
  private static int resourceOf(Stage stage, int style, int attribute) {
    return stage.make(context -> {
      TypedArray values = context.obtainStyledAttributes(style, new int[] {attribute});
      int found = values.getResourceId(0, 0);
      values.recycle();
      return found;
    });
  }

  private static Take take(Stage stage, String style, String attribute, int resource) {
    FrameLayout screen = stage.show(WIDTH, HEIGHT, context -> {
      FrameLayout made = new FrameLayout(context);
      made.addView(new View(context), new FrameLayout.LayoutParams(stage.pixels(WIDTH), stage.pixels(HEIGHT)));
      return made;
    });
    View window = screen.getChildAt(0);
    Animation animation = stage.make(context -> AnimationUtils.loadAnimation(context, resource));
    int length = (int) animation.computeDurationHint();
    List<double[]> frames = stage.record(() -> window.startAnimation(animation), length + EVERY * 2, EVERY, () -> {
      Transformation found = new Transformation();
      float[] values = new float[9];
      if (window.getAnimation() == null) return new double[] {1, 1, 0, 0, 1, 0, 0, 0, 0, 0};
      animation.getTransformation(AnimationUtils.currentAnimationTimeMillis(), found);
      found.getMatrix().getValues(values);
      Insets insets = found.getInsets();
      return new double[] {values[Matrix.MSCALE_X], values[Matrix.MSCALE_Y], stage.dp(values[Matrix.MTRANS_X]), stage.dp(values[Matrix.MTRANS_Y]), found.getAlpha(), stage.dp(insets.left), stage.dp(insets.top), stage.dp(insets.right), stage.dp(insets.bottom), 1};
    });
    String name = stage.make(context -> context.getResources().getResourceEntryName(resource));
    Map<String, Object> given = Map.of("windowAnimationStyle", style, "attribute", attribute, "resource", "@android:anim/" + name, "window", List.of(WIDTH, HEIGHT), "duration", length);
    return Take.of("window-" + style + "-" + attribute, given, "scaleX scaleY x y alpha left top right bottom running", frames);
  }

  /** What a path interpolator gives at shares of the time, in thousandths to keep six places: it
   * reads a table of the curve. */
  private static Take curve(Stage stage, float x, float y) {
    PathInterpolator curve = stage.make(context -> new PathInterpolator(x, y));
    List<double[]> frames = new ArrayList<>();
    for (int step = 0; step <= 200; step++) frames.add(new double[] {step / 200.0, curve.getInterpolation(step / 200f) * 1000});
    return Take.of("curve-pathInterpolator-" + x + "-" + y, Map.of("controlX1", x, "controlY1", y), "thousandths", frames);
  }

  static List<Take> all(Stage stage) {
    List<Take> takes = new ArrayList<>();
    takes.add(curve(stage, 0.5f, 1f));
    for (String style : STYLES) {
      int id = stage.make(context -> context.getResources().getIdentifier(style.replace('.', '_'), "style", "android"));
      if (id == 0) throw new IllegalStateException("no style " + style);
      for (Map.Entry<String, Integer> attribute : ATTRIBUTES.entrySet()) {
        int resource = resourceOf(stage, id, attribute.getValue());
        if (resource != 0) takes.add(take(stage, style, attribute.getKey(), resource));
      }
    }
    return takes;
  }
}
