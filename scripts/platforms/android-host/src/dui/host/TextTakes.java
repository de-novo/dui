package dui.host;

import static dui.host.Hidden.read;

import android.content.Context;
import android.text.Layout;
import android.text.TextPaint;
import android.text.TextUtils;
import android.view.View;
import android.view.ViewGroup;
import android.view.ViewGroup.LayoutParams;
import android.widget.ArrayAdapter;
import android.widget.FrameLayout;
import android.widget.ScrollView;
import android.widget.Spinner;
import android.widget.TextView;
import java.util.ArrayList;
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

  /**
   * How much a line is narrowed so that it fits. A spinner measures its item before it takes it
   * in, when the item does not know yet that its window is hardware accelerated; a view in a
   * window does. Each row is one text: the pixels it asks for, those of its box, and the scale.
   */
  private static Take narrowed(Stage stage, boolean spinner) {
    List<double[]> rows = new ArrayList<>();
    for (String text : new String[] {"I", "On", "Item", "Two words", "A longer item"}) {
      View shown = stage.show(320, 48, context -> {
        FrameLayout box = new FrameLayout(context);
        box.addView(spinner ? spinner(context, text) : line(context, text), new FrameLayout.LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT));
        return box;
      });
      View child = ((ViewGroup) shown).getChildAt(0);
      TextView view = (TextView) (spinner ? ((ViewGroup) child).getChildAt(0) : child);
      TextPaint paint = new TextPaint(view.getPaint());
      paint.setTextScaleX(1);
      rows.add(new double[] {Layout.getDesiredWidth(text, paint), view.getWidth() - view.getTotalPaddingLeft() - view.getTotalPaddingRight(), view.getTextScaleX()});
    }
    return new Take(spinner ? "narrowed-spinner" : "narrowed-view", Map.of(), List.of("text", "box", "scaleX"), rows);
  }

  private static Spinner spinner(Context context, String text) {
    Spinner made = new Spinner(context);
    made.setAdapter(new ArrayAdapter<>(context, android.R.layout.simple_spinner_item, new String[] {text}));
    return made;
  }

  /** A view with what the layout of a spinner's item gives its own. */
  private static TextView line(Context context, String text) {
    TextView made = new TextView(context);
    made.setSingleLine(true);
    made.setEllipsize(TextUtils.TruncateAt.MARQUEE);
    made.setTextSize(16);
    made.setText(text);
    return made;
  }

  static List<Take> all(Stage stage) {
    return List.of(narrowed(stage, true), narrowed(stage, false), marquee(stage, 1, 12000), marquee(stage, 2, 22000), scrollbar(stage, false), scrollbar(stage, true));
  }
}
