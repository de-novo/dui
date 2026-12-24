package dui.host;

import android.content.Context;
import android.view.View;
import android.view.ViewGroup;
import android.view.animation.AccelerateInterpolator;
import android.view.animation.AlphaAnimation;
import android.view.animation.Animation;
import android.view.animation.AnimationSet;
import android.view.animation.GridLayoutAnimationController;
import android.view.animation.LayoutAnimationController;
import android.view.animation.TranslateAnimation;
import android.widget.LinearLayout;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/**
 * The waits of the children of a group that runs a layout animation: the controller gives the
 * animation of each child a start offset by its place. Each take has a row for each child: its
 * place and the start offset of its animation once the group has drawn.
 */
final class LayoutAnimationTakes {
  private static final int CHILDREN = 6;
  private static final int COLUMNS = 3;

  private LayoutAnimationTakes() {}

  static List<Take> all(Stage stage) {
    List<Take> takes = new ArrayList<>();
    takes.add(list(stage, "layout-normal", Map.of("delay", 0.5, "animationOrder", "normal"), LayoutAnimationController.ORDER_NORMAL, 0.5f, null, false));
    takes.add(list(stage, "layout-reverse", Map.of("delay", 0.5, "animationOrder", "reverse"), LayoutAnimationController.ORDER_REVERSE, 0.5f, null, false));
    takes.add(list(stage, "layout-accelerate", Map.of("delay", 0.3, "interpolator", "accelerate_interpolator"), LayoutAnimationController.ORDER_NORMAL, 0.3f, new AccelerateInterpolator(), false));
    takes.add(list(stage, "layout-set", Map.of("delay", 0.5, "set", "alpha 200 and translate 400 after 100, set offset 50"), LayoutAnimationController.ORDER_NORMAL, 0.5f, null, true));
    int backwards = GridLayoutAnimationController.DIRECTION_RIGHT_TO_LEFT | GridLayoutAnimationController.DIRECTION_BOTTOM_TO_TOP;
    takes.add(grid(stage, "layout-grid", Map.of("direction", "left_to_right|top_to_bottom", "directionPriority", "none"), 0, GridLayoutAnimationController.PRIORITY_NONE));
    takes.add(grid(stage, "layout-grid-backwards", Map.of("direction", "right_to_left|bottom_to_top", "directionPriority", "none"), backwards, GridLayoutAnimationController.PRIORITY_NONE));
    takes.add(grid(stage, "layout-grid-row", Map.of("direction", "right_to_left|bottom_to_top", "directionPriority", "row"), backwards, GridLayoutAnimationController.PRIORITY_ROW));
    takes.add(grid(stage, "layout-grid-column", Map.of("direction", "left_to_right|top_to_bottom", "directionPriority", "column"), 0, GridLayoutAnimationController.PRIORITY_COLUMN));
    return takes;
  }

  private static Animation fade() {
    Animation fade = new AlphaAnimation(0, 1);
    fade.setDuration(300);
    return fade;
  }

  /** A set without its own duration: an alpha of 200 ms and a translation of 400 ms after 100 ms. */
  private static Animation set() {
    AnimationSet set = new AnimationSet(true);
    Animation alpha = new AlphaAnimation(0, 1);
    alpha.setDuration(200);
    Animation move = new TranslateAnimation(0, 0, 40, 0);
    move.setDuration(400);
    move.setStartOffset(100);
    set.addAnimation(alpha);
    set.addAnimation(move);
    set.setStartOffset(50);
    return set;
  }

  private static Take list(Stage stage, String name, Map<String, Object> given, int order, float delay, android.view.animation.Interpolator interpolator, boolean isSet) {
    LayoutAnimationController controller = new LayoutAnimationController(isSet ? set() : fade(), delay);
    controller.setOrder(order);
    if (interpolator != null) controller.setInterpolator(interpolator);
    return offsets(stage, name, given, controller, false);
  }

  private static Take grid(Stage stage, String name, Map<String, Object> given, int direction, int priority) {
    GridLayoutAnimationController controller = new GridLayoutAnimationController(fade(), 0.5f, 0.25f);
    controller.setDirection(direction);
    controller.setDirectionPriority(priority);
    return offsets(stage, name, given, controller, true);
  }

  private static Take offsets(Stage stage, String name, Map<String, Object> given, LayoutAnimationController controller, boolean isGrid) {
    LinearLayout group = stage.show(300, 200, context -> {
      LinearLayout made = isGrid ? new Grid(context) : new LinearLayout(context);
      made.setOrientation(LinearLayout.VERTICAL);
      for (int child = 0; child < CHILDREN; child++) made.addView(new View(context), stage.pixels(40), stage.pixels(20));
      return made;
    });
    stage.run(() -> {
      group.setLayoutAnimation(controller);
      group.scheduleLayoutAnimation();
      group.invalidate();
    });
    stage.step(20);
    List<double[]> rows = new ArrayList<>();
    stage.run(() -> {
      for (int child = 0; child < group.getChildCount(); child++) rows.add(new double[] {child, group.getChildAt(child).getAnimation().getStartOffset()});
    });
    return Take.of(name, given, "offset", rows);
  }

  /** A group that places its children in a grid of three columns, as GridView does from the top. */
  private static final class Grid extends LinearLayout {
    Grid(Context context) {
      super(context);
    }

    @Override
    protected void attachLayoutAnimationParameters(View child, ViewGroup.LayoutParams params, int index, int count) {
      GridLayoutAnimationController.AnimationParameters place = new GridLayoutAnimationController.AnimationParameters();
      place.index = index;
      place.count = count;
      place.columnsCount = COLUMNS;
      place.rowsCount = count / COLUMNS;
      place.column = index % COLUMNS;
      place.row = index / COLUMNS;
      params.layoutAnimationParameters = place;
    }
  }
}
