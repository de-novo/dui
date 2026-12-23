package dui.host;

import android.animation.Animator;
import android.animation.AnimatorInflater;
import android.animation.ObjectAnimator;
import android.graphics.Matrix;
import android.view.View;
import android.view.animation.Animation;
import android.view.animation.AnimationUtils;
import android.view.animation.Transformation;
import android.widget.FrameLayout;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/** Movements that the framework reads from its own animation resources. */
final class ResourceTakes {
  private static final int EVERY = 20;
  /** The framework's own files whose way is a share of the parent, `%p`. */
  private static final List<String> OF_PARENT = List.of("slide_in_left", "slide_out_right", "push_down_in_no_alpha", "slide_out_micro");
  private static final List<String> ALONG = List.of("ft_avd_toarrow_rectangle_4_animation", "ft_avd_toarrow_rectangle_1_pivot_animation");

  private ResourceTakes() {}

  /** An object with the two properties that the files name. */
  static final class Place {
    float x;
    float y;

    public void setTranslateX(float value) {
      x = value;
    }

    public void setTranslateY(float value) {
      y = value;
    }
  }

  private static Take ofParent(Stage stage, String name) {
    FrameLayout box = stage.show(100, 200, context -> {
      FrameLayout made = new FrameLayout(context);
      made.addView(new View(context), new FrameLayout.LayoutParams(stage.pixels(40), stage.pixels(30)));
      return made;
    });
    View view = box.getChildAt(0);
    Animation animation = stage.make(context -> AnimationUtils.loadAnimation(context, context.getResources().getIdentifier(name, "anim", "android")));
    int length = (int) animation.computeDurationHint();
    List<double[]> frames = stage.record(() -> view.startAnimation(animation), length + EVERY * 2, EVERY, () -> {
      Transformation found = new Transformation();
      float[] values = new float[9];
      if (view.getAnimation() == null) return new double[] {0, 0, 1, 0};
      animation.getTransformation(AnimationUtils.currentAnimationTimeMillis(), found);
      found.getMatrix().getValues(values);
      return new double[] {stage.dp(values[Matrix.MTRANS_X]), stage.dp(values[Matrix.MTRANS_Y]), found.getAlpha(), 1};
    });
    return Take.of("anim-" + name, Map.of("resource", "@android:anim/" + name, "container", List.of(100, 200), "content", List.of(40, 30), "duration", length), "x y alpha running", frames);
  }

  private static Take along(Stage stage, String name) {
    Place place = new Place();
    Animator animator = stage.make(context -> AnimatorInflater.loadAnimator(context, context.getResources().getIdentifier(name, "anim", "android")));
    animator.setTarget(place);
    List<double[]> frames = stage.record(animator::start, (int) animator.getTotalDuration() + EVERY, EVERY, () -> new double[] {place.x, place.y});
    return Take.of("animator-" + name, Map.of("resource", "@android:anim/" + name), "translateX translateY", frames);
  }

  /** A wait before the start, to tell a rule of the framework from a clock that skips waits. */
  private static Take delayed(Stage stage) {
    Place place = new Place();
    Animator animator = stage.make(context -> ObjectAnimator.ofFloat(place, "translateX", 0, 1).setDuration(300));
    animator.setStartDelay(300);
    return Take.of("animator-startDelay", Map.of("startDelay", 300, "duration", 300), "translateX", stage.record(animator::start, 700, EVERY, () -> new double[] {place.x}));
  }

  static List<Take> all(Stage stage) {
    List<Take> takes = new ArrayList<>();
    for (String name : OF_PARENT) takes.add(ofParent(stage, name));
    for (String name : ALONG) takes.add(along(stage, name));
    takes.add(delayed(stage));
    return takes;
  }
}
