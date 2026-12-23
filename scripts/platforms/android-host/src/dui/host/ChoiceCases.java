package dui.host;

import android.R;
import android.widget.CheckBox;
import android.widget.CompoundButton;
import android.widget.RadioButton;
import android.widget.RatingBar;
import android.widget.Switch;
import java.util.List;
import java.util.function.Function;
import java.util.stream.Stream;

/** Views that hold a choice. */
final class ChoiceCases {
  private static final String[] STATES = {
    "", "disabled", "pressed", "focused", "checked", "checked,disabled", "checked,pressed", "checked,focused"
  };

  private ChoiceCases() {}

  private static Spec choice(String kind, String name, String text, Function<android.content.Context, CompoundButton> make) {
    Spec spec = new Spec(kind, "android.widget." + name, (context, states) -> {
      CompoundButton button = make.apply(context);
      if (text != null) button.setText(text);
      button.setChecked(states.contains("checked"));
      return button;
    });
    return text == null ? spec.form("bare").states("", "checked") : spec.text("title", text).states(STATES);
  }

  private static Spec rating(String size, int style, float value) {
    Spec spec = new Spec("rating-bar", "android.widget.RatingBar", (context, states) -> {
      RatingBar bar = new RatingBar(context, null, style);
      bar.setNumStars(5);
      bar.setRating(value);
      return bar;
    }).number("value", value).number("count", 5);
    return spec.size(size);
  }

  static List<Spec> all() {
    return Stream.of(
        choice("checkbox", "CheckBox", "Check", CheckBox::new),
        choice("checkbox", "CheckBox", null, CheckBox::new),
        choice("radio-button", "RadioButton", "Radio", RadioButton::new),
        choice("radio-button", "RadioButton", null, RadioButton::new),
        choice("switch", "Switch", "Switch", Switch::new),
        choice("switch", "Switch", null, Switch::new),
        rating(null, R.attr.ratingBarStyle, 3).states("", "disabled"),
        rating(null, R.attr.ratingBarStyle, 2.5f).form("half"),
        rating("indicator", R.attr.ratingBarStyleIndicator, 3),
        rating("small", R.attr.ratingBarStyleSmall, 3))
        .toList();
  }
}
