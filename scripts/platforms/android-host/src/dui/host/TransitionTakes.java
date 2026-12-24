package dui.host;

import android.animation.LayoutTransition;
import android.content.Context;
import android.graphics.Path;
import android.transition.ArcMotion;
import android.transition.ChangeBounds;
import android.transition.Fade;
import android.transition.PathMotion;
import android.transition.PatternPathMotion;
import android.transition.Slide;
import android.transition.Transition;
import android.transition.TransitionManager;
import android.view.Gravity;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/** What a transition of a scene does to a view and to the views beside it. */
final class TransitionTakes {
  private static final int WIDTH = 100;
  private static final int HEIGHT = 200;
  private static final int UNTIL = 360;
  private static final int EVERY = 20;
  private static final String EDGES = "left top right bottom";

  private TransitionTakes() {}

  /** A column with a view of 50 x 20 and another one below it. */
  private static LinearLayout column(Stage stage) {
    return stage.show(WIDTH, HEIGHT, context -> {
      LinearLayout made = new LinearLayout(context);
      made.setOrientation(LinearLayout.VERTICAL);
      for (int child = 0; child < 2; child++) made.addView(new View(context), stage.pixels(50), stage.pixels(20));
      return made;
    });
  }

  private static double[] edges(Stage stage, View... views) {
    double[] all = new double[views.length * 4];
    for (int at = 0; at < views.length; at++) {
      View view = views[at];
      int[] own = {view.getLeft(), view.getTop(), view.getRight(), view.getBottom()};
      for (int side = 0; side < 4; side++) all[at * 4 + side] = stage.dp(own[side]);
    }
    return all;
  }

  private static Take shown(Stage stage, String name, Map<String, Object> given, Transition transition, boolean enters) {
    LinearLayout box = column(stage);
    View view = box.getChildAt(1);
    if (enters) {
      stage.run(() -> view.setVisibility(View.INVISIBLE));
      stage.step(EVERY);
    }
    List<double[]> frames = stage.record(() -> {
      TransitionManager.beginDelayedTransition(box, transition);
      view.setVisibility(enters ? View.VISIBLE : View.INVISIBLE);
    }, UNTIL, EVERY, () -> new double[] {stage.dp(view.getTranslationX()), stage.dp(view.getTranslationY()), view.getTransitionAlpha(), view.getVisibility() == View.VISIBLE ? 1 : 0});
    return Take.of(name + (enters ? "-enter" : "-exit"), given, "x y alpha visible", frames);
  }

  private static List<Take> appearing(Stage stage) {
    List<Take> takes = new ArrayList<>();
    Map<String, Integer> sides = Map.of("left", Gravity.LEFT, "top", Gravity.TOP, "right", Gravity.RIGHT, "bottom", Gravity.BOTTOM, "start", Gravity.START, "end", Gravity.END);
    for (boolean enters : new boolean[] {true, false}) {
      for (String side : List.of("left", "top", "right", "bottom", "start", "end"))
        takes.add(shown(stage, "slide-" + side, Map.of("slideEdge", side, "container", List.of(WIDTH, HEIGHT)), stage.make(context -> new Slide(sides.get(side))), enters));
      takes.add(shown(stage, "fade", Map.of(), stage.make(context -> new Fade()), enters));
    }
    return takes;
  }

  /** The first view grows by 40 dp; the second one below it has to give way. */
  private static Take grows(Stage stage, String name, Transition transition, boolean alone) {
    LinearLayout box = column(stage);
    View view = box.getChildAt(0);
    if (alone) transition.addTarget(view);
    List<double[]> frames = stage.record(() -> {
      TransitionManager.beginDelayedTransition(box, transition);
      view.getLayoutParams().height = stage.pixels(60);
      view.requestLayout();
    }, UNTIL, EVERY, () -> edges(stage, view, box.getChildAt(1)));
    return Take.of(name, Map.of("targets", alone ? "the view" : "all views"), EDGES + " nextLeft nextTop nextRight nextBottom", frames);
  }

  /** A view moves from one corner to another along the path of the transition. */
  private static Take moves(Stage stage, String name, Map<String, Object> given, PathMotion path) {
    FrameLayout box = stage.show(WIDTH, HEIGHT, context -> {
      FrameLayout made = new FrameLayout(context);
      made.addView(new View(context), new FrameLayout.LayoutParams(stage.pixels(20), stage.pixels(20)));
      return made;
    });
    View view = box.getChildAt(0);
    Transition transition = stage.make(context -> new ChangeBounds());
    if (path != null) transition.setPathMotion(path);
    List<double[]> frames = stage.record(() -> {
      TransitionManager.beginDelayedTransition(box, transition);
      FrameLayout.LayoutParams params = (FrameLayout.LayoutParams) view.getLayoutParams();
      params.leftMargin = stage.pixels(80);
      params.topMargin = stage.pixels(60);
      view.requestLayout();
    }, UNTIL, EVERY, () -> edges(stage, view));
    return Take.of(name, given, EDGES, frames);
  }

  /** A text in a box that gets narrower: how many lines it has says when it is laid out. */
  private static Take text(Stage stage, boolean clips) {
    LinearLayout box = stage.show(WIDTH, HEIGHT, context -> {
      LinearLayout made = new LinearLayout(context);
      TextView text = new TextView(context);
      text.setText("Four words of text");
      made.addView(text, stage.pixels(WIDTH), stage.pixels(80));
      return made;
    });
    TextView view = (TextView) box.getChildAt(0);
    List<double[]> frames = stage.record(() -> {
      ChangeBounds transition = new ChangeBounds();
      transition.setResizeClip(clips);
      TransitionManager.beginDelayedTransition(box, transition);
      view.getLayoutParams().width = stage.pixels(40);
      view.requestLayout();
    }, UNTIL, EVERY, () -> new double[] {stage.dp(view.getWidth()), view.getClipBounds() == null ? -1 : stage.dp(view.getClipBounds().width()), view.getLineCount(), stage.dp(view.getLayout().getWidth()), view.getScaleX()});
    return Take.of(clips ? "changeBounds-text-resizeClip" : "changeBounds-text", Map.of("resizeClip", clips), "width clip lines textWidth scale", frames);
  }

  /** `animateLayoutChanges`: the view between two others comes or goes. */
  private static Take layoutChanges(Stage stage, boolean enters) {
    LinearLayout box = stage.show(WIDTH, HEIGHT, context -> {
      LinearLayout made = new LinearLayout(context);
      made.setOrientation(LinearLayout.VERTICAL);
      for (int child = 0; child < 2; child++) made.addView(new View(context), stage.pixels(50), stage.pixels(20));
      return made;
    });
    View view = box.getChildAt(0);
    if (enters) {
      stage.run(() -> view.setVisibility(View.GONE));
      stage.step(EVERY);
    }
    stage.run(() -> box.setLayoutTransition(new LayoutTransition()));
    stage.step(EVERY);
    List<double[]> frames = stage.record(() -> view.setVisibility(enters ? View.VISIBLE : View.GONE), 720, EVERY, () -> new double[] {view.getAlpha(), view.getVisibility() == View.VISIBLE ? 1 : 0, stage.dp(box.getChildAt(1).getTop()), stage.dp(box.getChildAt(1).getBottom())});
    return Take.of("animateLayoutChanges-" + (enters ? "enter" : "exit"), Map.of(), "alpha visible nextTop nextBottom", frames);
  }

  static List<Take> all(Stage stage) {
    List<Take> takes = new ArrayList<>(appearing(stage));
    takes.add(grows(stage, "changeBounds", stage.make(context -> new ChangeBounds()), false));
    takes.add(grows(stage, "changeBounds-target", stage.make(context -> new ChangeBounds()), true));
    takes.add(moves(stage, "changeBounds-line", Map.of(), null));
    takes.add(moves(stage, "changeBounds-arcMotion", Map.of("type", "arcMotion"), stage.make(context -> new ArcMotion())));
    takes.add(moves(stage, "changeBounds-arcMotion-limited", Map.of("type", "arcMotion", "minimumHorizontalAngle", 40, "minimumVerticalAngle", 30, "maximumAngle", 80), stage.make(context -> {
      ArcMotion arc = new ArcMotion();
      arc.setMinimumHorizontalAngle(40);
      arc.setMinimumVerticalAngle(30);
      arc.setMaximumAngle(80);
      return arc;
    })));
    takes.add(moves(stage, "changeBounds-patternPathMotion", Map.of("type", "patternPathMotion", "patternPathData", "M10 10 L10 30 Q20 30 30 10"), stage.make(context -> {
      Path path = new Path();
      path.moveTo(10, 10);
      path.lineTo(10, 30);
      path.quadTo(20, 30, 30, 10);
      return new PatternPathMotion(path);
    })));
    takes.add(text(stage, false));
    takes.add(text(stage, true));
    takes.add(layoutChanges(stage, true));
    takes.add(layoutChanges(stage, false));
    return takes;
  }
}
