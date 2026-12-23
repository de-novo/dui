package dui.host;

import com.google.android.material.button.MaterialButton;
import java.util.List;
import java.util.stream.Stream;

/** The views of Material Components for Android. */
final class MaterialCases {
  private static final String[] STATES = {"", "disabled", "pressed", "focused", "hovered"};

  private MaterialCases() {}

  static List<Spec> all() {
    return Stream.of(
        new Spec("button", "com.google.android.material.button.MaterialButton", (context, states) -> {
          MaterialButton button = new MaterialButton(context);
          button.setText("Button");
          return button;
        }).text("title", "Button").states(STATES))
        .toList();
  }
}
