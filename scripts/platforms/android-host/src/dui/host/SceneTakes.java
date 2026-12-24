package dui.host;

import android.transition.AutoTransition;
import android.transition.Scene;
import android.transition.Slide;
import android.transition.Transition;
import android.transition.TransitionManager;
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
    return takes;
  }

  private static FrameLayout.LayoutParams placed(Stage stage, int[] box) {
    FrameLayout.LayoutParams params = new FrameLayout.LayoutParams(stage.pixels(box[2]), stage.pixels(box[3]));
    params.leftMargin = stage.pixels(box[0]);
    params.topMargin = stage.pixels(box[1]);
    return params;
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
