package dui.host;

import android.content.Context;
import android.content.res.TypedArray;
import android.graphics.Color;
import android.graphics.Rect;
import android.transition.Explode;
import android.transition.Fade;
import android.transition.Slide;
import android.transition.Transition;
import android.transition.TransitionInflater;
import android.transition.TransitionManager;
import android.transition.TransitionSet;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.widget.FrameLayout;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/**
 * The views of a window while a side of a navigation runs its content transition: the framework
 * takes the views that move (captureTransitioningViews), puts the transition of the theme or the
 * resource in a set that targets them (ActivityTransitionCoordinator.setTargets) and runs it on
 * the window as the views become visible or invisible. Each take reads every view that moves.
 */
final class ContentTransitionTakes {
  private static final int EVERY = 20;
  private static final int UNTIL = 760;
  /** The window, as large as the screen. */
  private static final int WIDTH = 360;
  private static final int HEIGHT = 640;
  /** The views: left, top, width and height; the last one is a group with a background and two
   * views in it, which moves as one. */
  static final int[][] BOXES = {{20, 40, 100, 40}, {200, 300, 80, 80}, {40, 560, 280, 60}, {0, 400, 360, 100}};
  private static final int GROUP = 3;
  private static final int SECOND_ID = 0x7f0a0002;

  private ContentTransitionTakes() {}

  static List<Take> all(Stage stage) {
    List<Take> takes = new ArrayList<>();
    for (boolean enters : new boolean[] {true, false}) {
      String side = enters ? "-enter" : "-exit";
      takes.add(take(stage, "content-theme" + side, Map.of("windowEnterTransition", "theme"), stage.make(ContentTransitionTakes::ofTheme), null, enters));
      takes.add(take(stage, "content-slide" + side, Map.of("resource", "@android:transition/slide_bottom"), inflated(stage, android.R.transition.slide_bottom), null, enters));
      takes.add(take(stage, "content-slide-start" + side, Map.of("slideEdge", "start"), stage.make(context -> new Slide(Gravity.START)), null, enters));
      takes.add(take(stage, "content-explode" + side, Map.of("resource", "@android:transition/explode"), inflated(stage, android.R.transition.explode), null, enters));
      takes.add(take(stage, "content-explode-epicenter" + side, Map.of("epicenter", List.of(200, 300, 80, 80)), stage.make(context -> new Explode()), new int[] {200, 300, 80, 80}, enters));
      takes.add(take(stage, "content-set" + side, Map.of("set", "sequential"), stage.make(ContentTransitionTakes::sequence), null, enters));
    }
    return takes;
  }

  /** The transition that the theme names for windows that come in. */
  private static Transition ofTheme(Context context) {
    TypedArray items = context.obtainStyledAttributes(new int[] {android.R.attr.windowEnterTransition});
    int resource = items.getResourceId(0, 0);
    items.recycle();
    return TransitionInflater.from(context).inflateTransition(resource);
  }

  private static Transition inflated(Stage stage, int resource) {
    return stage.make(context -> TransitionInflater.from(context).inflateTransition(resource));
  }

  /** A set of 200 ms that fades the second view, waits 50 ms and slides everything else from the left. */
  private static Transition sequence(Context context) {
    TransitionSet set = new TransitionSet().setOrdering(TransitionSet.ORDERING_SEQUENTIAL);
    set.addTransition(new Fade().addTarget(SECOND_ID));
    Transition slide = new Slide(Gravity.LEFT).excludeTarget(SECOND_ID, true);
    slide.setStartDelay(50);
    set.addTransition(slide);
    set.setDuration(200);
    return set;
  }

  private static FrameLayout window(Stage stage) {
    return stage.show(WIDTH, HEIGHT, context -> {
      FrameLayout made = new FrameLayout(context);
      for (int at = 0; at < BOXES.length; at++) {
        View view = at == GROUP ? group(stage, context) : new View(context);
        if (at == 1) view.setId(SECOND_ID);
        made.addView(view, placed(stage, BOXES[at]));
      }
      return made;
    });
  }

  private static FrameLayout group(Stage stage, Context context) {
    FrameLayout group = new FrameLayout(context);
    group.setBackgroundColor(Color.WHITE);
    group.addView(new View(context), placed(stage, new int[] {10, 10, 100, 40}));
    group.addView(new View(context), placed(stage, new int[] {200, 50, 100, 40}));
    return group;
  }

  private static FrameLayout.LayoutParams placed(Stage stage, int[] box) {
    FrameLayout.LayoutParams params = new FrameLayout.LayoutParams(stage.pixels(box[2]), stage.pixels(box[3]));
    params.leftMargin = stage.pixels(box[0]);
    params.topMargin = stage.pixels(box[1]);
    return params;
  }

  private static Take take(Stage stage, String name, Map<String, Object> given, Transition transition, int[] epicenter, boolean enters) {
    FrameLayout window = window(stage);
    List<View> moving = new ArrayList<>();
    window.captureTransitioningViews(moving);
    Transition own = transition.clone();
    if (epicenter != null) {
      Rect rect = new Rect(stage.pixels(epicenter[0]), stage.pixels(epicenter[1]), stage.pixels(epicenter[0] + epicenter[2]), stage.pixels(epicenter[1] + epicenter[3]));
      own.setEpicenterCallback(new Transition.EpicenterCallback() {
        @Override
        public Rect onGetEpicenter(Transition ignored) {
          return rect;
        }
      });
    }
    TransitionSet targeted = new TransitionSet();
    for (int at = moving.size() - 1; at >= 0; at--) targeted.addTarget(moving.get(at));
    targeted.addTransition(own);
    if (enters) {
      stage.run(() -> moving.forEach(view -> view.setVisibility(View.INVISIBLE)));
      stage.step(EVERY);
    }
    List<double[]> frames = stage.record(() -> {
      TransitionManager.beginDelayedTransition(window, targeted);
      moving.forEach(view -> view.setVisibility(enters ? View.VISIBLE : View.INVISIBLE));
    }, UNTIL, EVERY, () -> read(stage, window));
    return Take.of(name, given, columns(window), frames);
  }

  private static String columns(ViewGroup window) {
    StringBuilder names = new StringBuilder();
    for (int at = 0; at < window.getChildCount(); at++) names.append(at == 0 ? "" : " ").append("x").append(at).append(" y").append(at).append(" alpha").append(at);
    return names.toString();
  }

  private static double[] read(Stage stage, ViewGroup window) {
    double[] row = new double[window.getChildCount() * 3];
    for (int at = 0; at < window.getChildCount(); at++) {
      View view = window.getChildAt(at);
      row[at * 3] = stage.dp(view.getTranslationX());
      row[at * 3 + 1] = stage.dp(view.getTranslationY());
      row[at * 3 + 2] = view.getTransitionAlpha();
    }
    return row;
  }
}
