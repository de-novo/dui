package dui.host;

import android.R;
import android.widget.ProgressBar;
import android.widget.SeekBar;
import java.util.List;
import java.util.stream.Stream;

/** Views that show a number as a length. */
final class RangeCases {
  private static final int WIDTH = 200;
  private static final int MAXIMUM = 100;

  private RangeCases() {}

  private static Spec seek(int value) {
    return new Spec("slider", "android.widget.SeekBar", (context, states) -> {
      SeekBar bar = new SeekBar(context);
      bar.setMax(MAXIMUM);
      bar.setProgress(value);
      return bar;
    }).number("value", value).number("maximum", MAXIMUM).given(WIDTH, null);
  }

  private static Spec bar(Integer value, Integer secondary) {
    Spec spec = new Spec("progress-bar", "android.widget.ProgressBar style=?android:attr/progressBarStyleHorizontal", (context, states) -> {
      ProgressBar bar = new ProgressBar(context, null, R.attr.progressBarStyleHorizontal);
      bar.setMax(MAXIMUM);
      bar.setIndeterminate(value == null);
      if (value != null) bar.setProgress(value);
      if (secondary != null) bar.setSecondaryProgress(secondary);
      return bar;
    }).number("maximum", MAXIMUM).given(WIDTH, null);
    if (value != null) spec.number("value", value);
    if (secondary != null) spec.number("secondary", secondary);
    return spec;
  }

  private static Spec ring(String size, int style) {
    return new Spec("progress-ring", "android.widget.ProgressBar", (context, states) -> new ProgressBar(context, null, style)).size(size).states("indeterminate");
  }

  static List<Spec> all() {
    return Stream.of(
        seek(40).states("", "disabled", "pressed", "focused"),
        seek(0).form("empty"),
        seek(MAXIMUM).form("full"),
        bar(40, null).states("", "disabled"),
        bar(40, 70).form("secondary"),
        bar(0, null).form("empty"),
        bar(null, null).states("indeterminate"),
        ring(null, R.attr.progressBarStyle),
        ring("small", R.attr.progressBarStyleSmall),
        ring("large", R.attr.progressBarStyleLarge))
        .toList();
  }
}
