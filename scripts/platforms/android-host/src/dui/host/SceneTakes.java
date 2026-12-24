package dui.host;

import android.graphics.Matrix;
import android.transition.AutoTransition;
import android.transition.ChangeBounds;
import android.transition.ChangeTransform;
import android.transition.Scene;
import android.transition.Slide;
import android.transition.Transition;
import android.transition.TransitionInflater;
import android.transition.TransitionManager;
import android.transition.TransitionSet;
import android.view.Gravity;
import android.view.View;
import android.widget.FrameLayout;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/**
 * A change of scene: the scene root shows the views of one scene, then those of another, and the
 * transition runs over both. The first scene has a title and a view that goes; the second has the
 * title, lower, and a view that comes. Each scene is a layout of its own, which comes in or goes as
 * a whole. Each take reads the title's box and the layouts of the scene that comes and the one
 * that goes.
 */
final class SceneTakes {
  private static final int EVERY = 20;
  private static final int UNTIL = 1000;
  static final int TITLE_ID = 0x7f0a0010;
  /** left, top, width, height of the title in each scene, of the view that goes and the one that comes. */
  static final int[][] BOXES = {{0, 0, 100, 40}, {0, 100, 100, 40}, {0, 50, 100, 40}, {0, 0, 100, 40}};

  private SceneTakes() {}

  static List<Take> all(Stage stage) {
    List<Take> takes = new ArrayList<>();
    takes.add(take(stage, "scene-auto", Map.of("transition", "AutoTransition"), stage.make(context -> new AutoTransition())));
    takes.add(take(stage, "scene-slide", Map.of("transition", "slide left"), stage.make(context -> new Slide(Gravity.LEFT))));
    takes.add(reparented(stage, "scene-reparent", Map.of("transition", "@android:transition/move"), stage.make(context -> TransitionInflater.from(context).inflateTransition(android.R.transition.move))));
    takes.add(reparented(stage, "scene-reparent-in-place", Map.of("transition", "changeBounds and changeTransform without the overlay"), stage.make(context -> {
      ChangeTransform transform = new ChangeTransform();
      transform.setReparentWithOverlay(false);
      return new TransitionSet().addTransition(new ChangeBounds()).addTransition(transform);
    })));
    return takes;
  }

  private static FrameLayout.LayoutParams placed(Stage stage, int[] box) {
    FrameLayout.LayoutParams params = new FrameLayout.LayoutParams(stage.pixels(box[2]), stage.pixels(box[3]));
    params.leftMargin = stage.pixels(box[0]);
    params.topMargin = stage.pixels(box[1]);
    return params;
  }

  /** The title in a holder of each scene: the holders lie apart, so the title changes its parent. */
  static final int[][] HOLDERS = {{0, 0, 200, 100}, {40, 300, 200, 100}};
  static final int[][] HELD = {{10, 10, 100, 40}, {20, 30, 100, 40}};

  /** A view whose parent changes: its place on the screen, as its holder, its place in it and the
   * matrix that the transition gives it put it, and whether it is drawn in the scene root's overlay. */
  private static Take reparented(Stage stage, String name, Map<String, Object> given, Transition transition) {
    FrameLayout root = stage.show(360, 640, FrameLayout::new);
    View[] titles = new View[2];
    FrameLayout[] layouts = new FrameLayout[2];
    FrameLayout[] holders = new FrameLayout[2];
    stage.run(() -> {
      for (int scene = 0; scene < 2; scene++) {
        FrameLayout layout = new FrameLayout(root.getContext());
        FrameLayout holder = new FrameLayout(root.getContext());
        layout.addView(holder, placed(stage, HOLDERS[scene]));
        View title = new View(root.getContext());
        title.setId(TITLE_ID);
        holder.addView(title, placed(stage, HELD[scene]));
        titles[scene] = title;
        holders[scene] = holder;
        layouts[scene] = layout;
      }
      new Scene(root, (View) layouts[0]).enter();
    });
    stage.step(EVERY);
    Scene next = new Scene(root, (View) layouts[1]);
    List<double[]> frames = stage.record(() -> TransitionManager.go(next, transition), UNTIL, EVERY, () -> {
      View title = titles[1];
      Matrix matrix = title.getAnimationMatrix();
      float[] values = new float[9];
      if (matrix != null) matrix.getValues(values);
      double x = holders[1].getLeft() + title.getLeft() + values[Matrix.MTRANS_X];
      double y = holders[1].getTop() + title.getTop() + values[Matrix.MTRANS_Y];
      return new double[] {stage.dp(x), stage.dp(y), stage.dp(title.getWidth()), stage.dp(title.getHeight()), overlaid(root)};
    });
    return Take.of(name, given, "x y width height overlay", frames);
  }

  /** How many views the scene root's overlay draws: a ghost of one whose parent changed. */
  private static int overlaid(FrameLayout root) {
    try {
      java.lang.reflect.Field field = android.view.ViewOverlay.class.getDeclaredField("mOverlayViewGroup");
      field.setAccessible(true);
      return ((android.view.ViewGroup) field.get(root.getOverlay())).getChildCount();
    } catch (ReflectiveOperationException failed) {
      throw new IllegalStateException(failed);
    }
  }

  private static Take take(Stage stage, String name, Map<String, Object> given, Transition transition) {
    FrameLayout root = stage.show(360, 640, FrameLayout::new);
    View[] views = new View[4];
    FrameLayout[] layouts = new FrameLayout[2];
    stage.run(() -> {
      for (int scene = 0; scene < 2; scene++) {
        FrameLayout layout = new FrameLayout(root.getContext());
        View title = new View(root.getContext());
        title.setId(TITLE_ID);
        layout.addView(title, placed(stage, BOXES[scene]));
        View other = new View(root.getContext());
        layout.addView(other, placed(stage, BOXES[2 + scene]));
        views[scene] = title;
        views[2 + scene] = other;
        layouts[scene] = layout;
      }
      new Scene(root, (View) layouts[0]).enter();
    });
    stage.step(EVERY);
    Scene next = new Scene(root, (View) layouts[1]);
    List<double[]> frames = stage.record(() -> TransitionManager.go(next, transition), UNTIL, EVERY, () -> new double[] {
      stage.dp(views[1].getLeft()), stage.dp(views[1].getTop()), stage.dp(views[1].getBottom()),
      layouts[1].getTransitionAlpha(), stage.dp(layouts[1].getTranslationX()),
      layouts[0].getTransitionAlpha(), stage.dp(layouts[0].getTranslationX())});
    return Take.of(name, given, "titleLeft titleTop titleBottom comesAlpha comesX goesAlpha goesX", frames);
  }
}
