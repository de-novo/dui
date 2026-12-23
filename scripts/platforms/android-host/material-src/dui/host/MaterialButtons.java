package dui.host;

import static dui.host.Markup.style;
import static dui.host.Markup.text;

import android.view.View;
import com.google.android.material.button.MaterialButton;
import com.google.android.material.button.MaterialButtonToggleGroup;
import com.google.android.material.floatingactionbutton.ExtendedFloatingActionButton;
import com.google.android.material.floatingactionbutton.FloatingActionButton;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.stream.Stream;

/** Buttons of Material Components. */
final class MaterialButtons {
  private static final String[] STATES = {"", "disabled", "pressed", "focused", "hovered"};
  private static final String PLACE = "com.google.android.material.";
  private static final int ICON = 24;

  /** A picture that the view gives its size. */
  private static final Map<String, Object> PICTURE = Map.of("box", Map.of("color", "#3366cc"));

  private MaterialButtons() {}

  private static Spec button(String variant, String name) {
    return Markup.spec("button", PLACE + "button.MaterialButton", style(name) + text("Button")).variant(variant).text("title", "Button").states(STATES);
  }

  private static Spec icon(String variant, String name) {
    Spec plain = Markup.spec("icon-button", PLACE + "button.MaterialButton", style("Button.IconButton" + name));
    return new Spec(plain.kind, plain.source, (context, states) -> {
      MaterialButton button = (MaterialButton) plain.build.in(context, states);
      button.setIconTint(null);
      button.setIcon(Piece.icon(context, ICON));
      return button;
    }).variant(variant).slot("icon", PICTURE).states(STATES);
  }

  private static Spec floating(String size, String name) {
    Spec plain = Markup.spec("floating-action-button", PLACE + "floatingactionbutton.FloatingActionButton", style("FloatingActionButton." + name));
    return new Spec(plain.kind, plain.source, (context, states) -> {
      FloatingActionButton button = (FloatingActionButton) plain.build.in(context, states);
      button.setImageTintList(null);
      button.setImageDrawable(Piece.icon(context, ICON));
      return button;
    }).size(size).slot("icon", PICTURE).states("", "pressed", "focused", "hovered");
  }

  private static Spec extended() {
    return Markup.spec("floating-action-button", PLACE + "floatingactionbutton.ExtendedFloatingActionButton", style("ExtendedFloatingActionButton.Primary") + text("New"))
        .variant("extended").slot("label", "New").states("", "pressed");
  }

  /** A group whose second button is chosen, as an application writes it. */
  private static Spec group() {
    String[] words = {"Day", "Week", "Month"};
    Object[] segments = new Object[words.length];
    for (int at = 0; at < words.length; at++) {
      Map<String, Object> piece = new LinkedHashMap<>(Piece.control("segment", "label", words[at]));
      if (at == 1) piece.put("states", List.of("selected"));
      segments[at] = piece;
    }
    return new Spec("segmented-control", PLACE + "button.MaterialButtonToggleGroup", (context, states) -> {
      MaterialButtonToggleGroup group = (MaterialButtonToggleGroup) Markup.view(context, PLACE + "button.MaterialButtonToggleGroup", "app:singleSelection=\"true\"");
      for (int at = 0; at < words.length; at++) {
        View button = Markup.view(context, PLACE + "button.MaterialButton", "style=\"?attr/materialButtonOutlinedStyle\"" + text(words[at]));
        button.setId(at + 1);
        group.addView(button);
      }
      group.check(2);
      return group;
    }).slot("content", segments).number("index", 1);
  }

  static Stream<Spec> all() {
    return Stream.of(
        button(null, "Button"), button("tonal", "Button.TonalButton"), button("elevated", "Button.ElevatedButton"), button("outlined", "Button.OutlinedButton"), button("text", "Button.TextButton"),
        icon(null, ""), icon("filled", ".Filled"), icon("tonal", ".Filled.Tonal"), icon("outlined", ".Outlined"),
        floating(null, "Primary"), floating("small", "Small.Primary"), floating("large", "Large.Primary"), extended(), group());
  }
}
