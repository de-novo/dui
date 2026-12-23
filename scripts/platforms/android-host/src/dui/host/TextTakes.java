package dui.host;

import static dui.host.Hidden.read;

import android.text.TextUtils;
import android.view.View;
import android.widget.ScrollView;
import android.widget.TextView;
import java.util.List;
import java.util.Map;

/** Text that runs through its box, and the bars that fade after a scroll. */
final class TextTakes {
  private static final int WIDTH = 90;
  private static final int HEIGHT = 30;
  private static final int FRAME = 10;
  private static final String LONG = "A text that is much too long for its box";

  private TextTakes() {}

  private static Take marquee(Stage stage, int rounds, int until) {
    TextView view = stage.show(WIDTH, HEIGHT, context -> {
      TextView made = new TextView(context);
      made.setSingleLine(true);
      made.setEllipsize(TextUtils.TruncateAt.MARQUEE);
      made.setMarqueeRepeatLimit(rounds);
      made.setText(LONG);
      return made;
    });
    List<double[]> frames = stage.record(() -> view.setSelected(true), until, 200, FRAME, () -> {
      Object run = read(view, "mMarquee");
      return new double[] {stage.dp((Float) read(run, "mScroll")), stage.dp((Float) read(run, "mGhostOffset")), (Byte) read(run, "mStatus") == 0 ? 0 : 1};
    });
    return Take.of("marquee-" + rounds, Map.of("content", stage.dp(view.getLayout().getLineWidth(0)), "container", WIDTH, "marqueeRepeatLimit", rounds), "scroll ghost running", frames);
  }

  /**
   * The bar of a scroller is as strong as its drawable's alpha when the view draws it.
   * @param again whether the bar still shows from a scroll 500 ms before
   */
  private static Take scrollbar(Stage stage, boolean again) {
    ScrollView view = stage.show(WIDTH, HEIGHT, context -> {
      ScrollView made = new ScrollView(context);
      View content = new View(context);
      content.setMinimumHeight(1000);
      made.addView(content);
      return made;
    });
    for (int wait = 0; wait < 20; wait++) stage.step(100);
    if (again) {
      stage.run(() -> view.scrollBy(0, 1));
      for (int wait = 0; wait < 5; wait++) stage.step(100);
    }
    List<double[]> frames = stage.record(() -> view.scrollBy(0, 1), 1000, 10, () -> {
      Object cache = read(view, "mScrollCache");
      Object bar = read(cache, "scrollBar");
      return new double[] {(Integer) read(cache, "state"), (Integer) read(bar, "mAlpha") / 255.0};
    });
    return Take.of(again ? "scrollbar-again" : "scrollbar", Map.of("shown", again), "state alpha", frames);
  }

  static List<Take> all(Stage stage) {
    return List.of(marquee(stage, 1, 12000), marquee(stage, 2, 22000), scrollbar(stage, false), scrollbar(stage, true));
  }
}
