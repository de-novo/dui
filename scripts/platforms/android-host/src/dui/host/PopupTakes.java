package dui.host;

import android.graphics.Rect;
import android.transition.Transition;
import android.transition.TransitionInflater;
import android.transition.TransitionManager;
import android.view.View;
import android.widget.FrameLayout;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/**
 * The content of a popup window while its transition runs, as PopupWindow's decor runs it: the
 * decor targets its child, the popup's background, with the anchor as the epicenter
 * (PopupDecorView.startEnterTransition and startExitTransition). The transitions are the
 * platform's popup_window_enter and popup_window_exit. Each take reads the child's translation,
 * its translation in depth, its clip, its alpha and whether it is shown.
 */
final class PopupTakes {
  private static final int EVERY = 20;
  private static final int UNTIL = 400;
  /** The popup, below its anchor, which is 100 x 40 dp, 20 dp from the popup's left. */
  static final int WIDTH = 200;
  static final int HEIGHT = 300;
  static final int ELEVATION = 16;
  static final int[] ANCHOR = {20, -40, 120, 0};

  private PopupTakes() {}

  static List<Take> all(Stage stage) {
    List<Take> takes = new ArrayList<>();
    takes.add(take(stage, "popup-enter", "popup_window_enter", true));
    takes.add(take(stage, "popup-exit", "popup_window_exit", false));
    takes.add(take(stage, "popup-exit-of-enter", "popup_window_enter", false));
    return takes;
  }

  private static Take take(Stage stage, String name, String resource, boolean enters) {
    FrameLayout decor = stage.show(WIDTH, HEIGHT, context -> {
      FrameLayout made = new FrameLayout(context);
      View background = new View(context);
      background.setElevation(stage.pixels(ELEVATION));
      made.addView(background, new FrameLayout.LayoutParams(stage.pixels(WIDTH), stage.pixels(HEIGHT)));
      return made;
    });
    View content = decor.getChildAt(0);
    Transition transition = stage.make(context -> TransitionInflater.from(context).inflateTransition(context.getResources().getIdentifier(resource, "transition", "android")));
    Rect anchor = new Rect(stage.pixels(ANCHOR[0]), stage.pixels(ANCHOR[1]), stage.pixels(ANCHOR[2]), stage.pixels(ANCHOR[3]));
    transition.setEpicenterCallback(new Transition.EpicenterCallback() {
      @Override
      public Rect onGetEpicenter(Transition ignored) {
        return anchor;
      }
    });
    transition.addTarget(content);
    if (enters) {
      stage.run(() -> content.setTransitionVisibility(View.INVISIBLE));
      stage.step(EVERY);
    }
    List<double[]> frames = stage.record(() -> {
      TransitionManager.beginDelayedTransition(decor, transition);
      content.setTransitionVisibility(enters ? View.VISIBLE : View.INVISIBLE);
    }, UNTIL, EVERY, () -> {
      Rect clip = content.getClipBounds();
      double[] edges = clip == null ? new double[] {-1, -1, -1, -1} : new double[] {stage.dp(clip.left), stage.dp(clip.top), stage.dp(clip.right), stage.dp(clip.bottom)};
      return new double[] {stage.dp(content.getTranslationX()), stage.dp(content.getTranslationY()), stage.dp(content.getTranslationZ()), edges[0], edges[1], edges[2], edges[3], content.getTransitionAlpha(), content.getVisibility() == View.VISIBLE ? 1 : 0};
    });
    return Take.of(name, Map.of("width", WIDTH, "height", HEIGHT, "elevation", ELEVATION, "anchor", List.of(ANCHOR[0], ANCHOR[1], ANCHOR[2], ANCHOR[3])), "x y z clipLeft clipTop clipRight clipBottom alpha shown", frames);
  }
}
