package dui.host;

import static dui.host.Markup.style;
import static dui.host.Markup.text;

import android.view.View;
import com.google.android.material.floatingactionbutton.FloatingActionButton;
import java.util.stream.Stream;

/** The views of Material Components in the design before Material 3, {@code Widget.MaterialComponents.*}. */
final class OlderCases {
  private static final String PLACE = "com.google.android.material.";
  private static final int ICON = 24;
  private static final int WIDTH = 360;

  private OlderCases() {}

  private static Stream<Spec> buttons() {
    return Stream.of(
        MaterialButtons.button(null, "Button"), MaterialButtons.button("unelevated", "Button.UnelevatedButton"), MaterialButtons.button("outlined", "Button.OutlinedButton"), MaterialButtons.button("text", "Button.TextButton"),
        floating(null, "normal").states("", "pressed", "focused", "hovered"), floating("small", "mini"), extended(),
        MaterialButtons.group());
  }

  private static Spec floating(String size, String named) {
    Spec plain = Markup.spec("floating-action-button", PLACE + "floatingactionbutton.FloatingActionButton", style("FloatingActionButton") + " app:fabSize=\"" + named + "\"");
    return new Spec(plain.kind, plain.source, (context, states) -> {
      FloatingActionButton button = (FloatingActionButton) plain.build.in(context, states);
      button.setImageTintList(null);
      button.setImageDrawable(Piece.icon(context, ICON));
      return button;
    }).size(size).slot("icon", MaterialButtons.PICTURE);
  }

  private static Spec extended() {
    return Markup.spec("floating-action-button", PLACE + "floatingactionbutton.ExtendedFloatingActionButton", style("ExtendedFloatingActionButton") + text("New")).variant("extended").slot("label", "New").states("", "pressed");
  }

  private static Stream<Spec> choices() {
    String[] marks = {"", "checked", "disabled", "checked,disabled", "pressed", "focused", "checked,pressed", "checked,focused"};
    return Stream.of(
        MaterialInputs.choice("checkbox", "checkbox.MaterialCheckBox", null).states(marks), MaterialInputs.choice("checkbox", "checkbox.MaterialCheckBox", null).form("mixed").states("mixed"), MaterialInputs.choice("checkbox", "checkbox.MaterialCheckBox", "Check").states("", "checked"),
        MaterialInputs.choice("radio-button", "radiobutton.MaterialRadioButton", null).states(marks), MaterialInputs.choice("radio-button", "radiobutton.MaterialRadioButton", "Radio").states("", "checked"),
        MaterialInputs.choice("switch", "switchmaterial.SwitchMaterial", null).states(marks), MaterialInputs.choice("switch", "switchmaterial.SwitchMaterial", "Switch").states("", "checked"),
        MaterialInputs.chip("assist", "Action", "", "disabled", "pressed", "focused"), MaterialInputs.chip("filter", "Filter", "", "selected", "disabled", "selected,disabled"),
        MaterialInputs.chip("choice", "Choice", "", "selected", "disabled", "selected,disabled"), MaterialInputs.chip("input", "Entry", "", "selected", "disabled"),
        MaterialInputs.slider("slider", "Slider", "android:value=\"40\"").number("value", 40).states("", "disabled", "focused"), MaterialInputs.range());
  }

  private static Stream<Spec> fields(String variant, String size, String name) {
    Stream<Spec> whole = Stream.of(MaterialInputs.field(variant, name, "Label", null).states("", "disabled", "focused"), MaterialInputs.field(variant, name, "Label", "Text").states("", "disabled", "focused"));
    Stream<Spec> rest = size != null ? Stream.of() : Stream.of(MaterialInputs.field(variant, name, null, "Text"), MaterialInputs.failed(variant, name, null), MaterialInputs.failed(variant, name, "Text"));
    return Stream.concat(whole, rest).map(spec -> spec.size(size));
  }

  private static Stream<Spec> panes() {
    return Stream.of(
        MaterialPanes.card(null, null), Markup.spec("divider", PLACE + "divider.MaterialDivider", "").given(240, 1),
        MaterialPanes.tabs(null, null, false), MaterialPanes.tabs(null, null, true), MaterialPanes.tabs("primary", "Colored", false),
        MaterialPanes.places("tab-bar", "tab-bar-item", "bottomnavigation.BottomNavigationView", WIDTH, null), MaterialPanes.places("navigation-rail", "navigation-rail-item", "navigationrail.NavigationRailView", null, 280),
        MaterialPanes.toolbar(null, false), MaterialPanes.toolbar("Subtitle", false), MaterialPanes.toolbar(null, true), MaterialPanes.actions(null, ""),
        MaterialPanes.places("tab-bar", "tab-bar-item", "bottomnavigation.BottomNavigationView", "primary", style("BottomNavigationView.Colored"), WIDTH, null),
        MaterialPanes.places("navigation-rail", "navigation-rail-item", "navigationrail.NavigationRailView", "primary", style("NavigationRailView.Colored"), null, 280),
        MaterialPanes.toolbar("primary", style("Toolbar.Primary"), "Subtitle", false),
        MaterialPanes.badge(null), MaterialPanes.badge("8"), MaterialPanes.badge("88"), PaneCases.tooltip(),
        MaterialBars.drawer(false), MaterialBars.sheet(false));
  }

  private static Stream<Spec> windows() {
    return Stream.of(
        MaterialWindows.snackBar(null), MaterialWindows.snackBar("Action"), MaterialWindows.item("", "disabled", "hovered", "pressed", "focused"), MaterialWindows.menu(), MaterialWindows.alert(),
        MaterialWindows.progress("progress-bar", "LinearProgressIndicator", 160), MaterialWindows.progress("progress-ring", "CircularProgressIndicator", null));
  }

  /** Styles with the accent color in light mode and that of a surface in the dark. */
  private static Stream<Spec> primarySurface() {
    String variant = "primary-surface";
    return Stream.of(
        MaterialPanes.tabs(variant, "PrimarySurface", false),
        MaterialPanes.places("tab-bar", "tab-bar-item", "bottomnavigation.BottomNavigationView", variant, style("BottomNavigationView.PrimarySurface"), WIDTH, null),
        MaterialPanes.places("navigation-rail", "navigation-rail-item", "navigationrail.NavigationRailView", variant, style("NavigationRailView.PrimarySurface"), null, 280),
        MaterialPanes.toolbar(variant, style("Toolbar.PrimarySurface"), "Subtitle", false), MaterialPanes.toolbar("surface", style("Toolbar.Surface"), "Subtitle", false),
        MaterialBars.bottom("bottom", "", false), MaterialBars.anchored(MaterialBars.bottom("bottom", "", false), "", 56), MaterialBars.anchored(MaterialBars.bottom("bottom-primary", style("BottomAppBar.Colored"), false), "", 56),
        MaterialBars.anchored(MaterialBars.bottom("bottom", "app:fabAlignmentMode=\"end\"", false), "", 56).form("button-end").number("button-end", 1), MaterialBars.bottom("bottom-primary", style("BottomAppBar.Colored"), false), MaterialBars.bottom("bottom-primary-surface", style("BottomAppBar.PrimarySurface"), false));
  }

  static Stream<Spec> all() {
    return Stream.of(buttons(), choices(), fields(null, null, "FilledBox"), fields("outlined", null, "OutlinedBox"), fields(null, "dense", "FilledBox.Dense"), fields("outlined", "dense", "OutlinedBox.Dense"), panes(), windows(), MaterialPickers.all(), primarySurface(), MaterialInputs.dropDowns(), MaterialInputs.steps(), MaterialInputs.hovered("switchmaterial.SwitchMaterial")).flatMap(one -> one);
  }
}
