package dui.host;

import static dui.host.Markup.style;
import static dui.host.Markup.text;

import android.content.Context;
import android.view.View;
import android.widget.CompoundButton;
import com.google.android.material.checkbox.MaterialCheckBox;
import com.google.android.material.chip.Chip;
import com.google.android.material.slider.RangeSlider;
import com.google.android.material.textfield.MaterialAutoCompleteTextView;
import com.google.android.material.textfield.TextInputEditText;
import com.google.android.material.textfield.TextInputLayout;
import java.util.Set;
import java.util.stream.Stream;

/** Views of Material Components that take a choice, a value or a text. */
final class MaterialInputs {
  private static final String PLACE = "com.google.android.material.";
  private static final int WIDTH = 240;
  private static final int FIELD = 280;

  private MaterialInputs() {}

  static Spec choice(String kind, String type, String text) {
    Spec plain = Markup.spec(kind, PLACE + type, text == null ? "" : text(text));
    Spec spec = new Spec(kind, plain.source, (context, states) -> {
      CompoundButton view = (CompoundButton) plain.build.in(context, states);
      view.setChecked(states.contains("checked"));
      if (view instanceof MaterialCheckBox box && states.contains("mixed")) box.setCheckedState(MaterialCheckBox.STATE_INDETERMINATE);
      return view;
    });
    return text == null ? spec : spec.form("label").text("title", text);
  }

  static Spec chip(String variant, String name, String... states) {
    Spec plain = Markup.spec("chip", PLACE + "chip.Chip", style("Chip." + name) + text("Chip"));
    return new Spec(plain.kind, plain.source, (context, all) -> {
      Chip chip = (Chip) plain.build.in(context, all);
      if (all.contains("selected")) chip.setChecked(true);
      return chip;
    }).variant(variant).slot("label", "Chip").states(states);
  }

  static Spec slider(String kind, String type, String values) {
    return Markup.spec(kind, PLACE + "slider." + type, "android:valueFrom=\"0\" android:valueTo=\"100\" app:labelBehavior=\"gone\" " + values).number("minimum", 0).number("maximum", 100).given(WIDTH, null);
  }

  /** A slider that stops at five places between its ends. */
  private static Spec stepped() {
    return slider("slider", "Slider", "android:value=\"60\" android:stepSize=\"20\"").form("steps").number("value", 60).number("steps", 4).states("", "disabled");
  }

  /** A slider with more steps than its track has room for. */
  private static Spec crowded(String form, int size) {
    return slider("slider", "Slider", "android:value=\"60\" android:stepSize=\"" + size + "\"").form(form).number("value", 60).number("steps", 100 / size - 1);
  }

  /** The sliders with steps: a few, more than there is room for, and between two handles. */
  static Stream<Spec> steps() {
    return Stream.of(stepped(), crowded("steps-5", 5), crowded("steps-4", 4), crowded("steps-2", 2), crowded("steps-1", 1), range("android:stepSize=\"20\"").form("steps").number("steps", 4));
  }

  static Spec range() {
    return range("");
  }

  private static Spec range(String more) {
    Spec plain = slider("range-slider", "RangeSlider", more);
    return new Spec(plain.kind, plain.source, (context, states) -> {
      RangeSlider view = (RangeSlider) plain.build.in(context, states);
      view.setValues(20f, 60f);
      return view;
    }).number("minimum", 0).number("maximum", 100).number("start", 20).number("value", 60).given(WIDTH, null).states("", "disabled");
  }

  private static View field(Context context, String name, String hint, String text, Set<String> states) {
    TextInputLayout box = (TextInputLayout) Markup.view(context, PLACE + "textfield.TextInputLayout", style("TextInputLayout." + name) + " app:hintAnimationEnabled=\"false\"" + (hint == null ? " app:hintEnabled=\"false\"" : " android:hint=\"" + hint + "\""));
    TextInputEditText edit = new TextInputEditText(box.getContext());
    box.addView(edit, new android.widget.LinearLayout.LayoutParams(android.view.ViewGroup.LayoutParams.MATCH_PARENT, android.view.ViewGroup.LayoutParams.WRAP_CONTENT));
    if (text != null) edit.setText(text);
    edit.setCursorVisible(false);
    if (states.contains("error")) box.setError("Error");
    return box;
  }

  static Spec field(String variant, String name, String hint, String text) {
    Spec spec = new Spec("text-field", PLACE + "textfield.TextInputLayout " + style("TextInputLayout." + name).replace('"', '\''), (context, states) -> field(context, name, hint, text, states))
        .variant(variant).given(FIELD, null);
    if (hint != null) spec.slot("label", hint);
    if (text != null) spec.slot("text", text);
    return spec.form((hint == null ? "" : "label") + (hint != null && text != null ? "-" : "") + (text == null ? "" : "text"));
  }

  /** A field with an error, whose text stands below it. */
  static Spec failed(String variant, String name, String text) {
    return field(variant, name, "Label", text).slot("supporting-text", "Error").states("error");
  }

  /** A field that opens a menu: the text is chosen there, and an arrow stands at the end. */
  private static Spec dropDown(String variant, String name, String text, boolean failed) {
    String style = "TextInputLayout." + name + ".ExposedDropdownMenu";
    Spec spec = new Spec("drop-down-list", PLACE + "textfield.TextInputLayout " + style(style).replace('"', '\''), (context, states) -> {
      TextInputLayout box = (TextInputLayout) Markup.view(context, PLACE + "textfield.TextInputLayout", style(style) + " app:hintAnimationEnabled=\"false\" android:hint=\"Label\"");
      MaterialAutoCompleteTextView edit = new MaterialAutoCompleteTextView(box.getContext(), null);
      edit.setInputType(android.text.InputType.TYPE_NULL);
      box.addView(edit, new android.widget.LinearLayout.LayoutParams(android.view.ViewGroup.LayoutParams.MATCH_PARENT, android.view.ViewGroup.LayoutParams.WRAP_CONTENT));
      if (text != null) edit.setText(text, false);
      edit.setCursorVisible(false);
      if (failed) box.setError("Error");
      return box;
    }).variant(variant).form(text == null ? "label" : "label-text").given(FIELD, null).slot("label", "Label");
    if (failed) spec.slot("supporting-text", "Error").states("error");
    else spec.states("", "disabled", "focused");
    return text == null ? spec : spec.slot("text", text);
  }

  static Stream<Spec> dropDowns() {
    return Stream.of(false, true).flatMap(failed -> Stream.of(dropDown(null, "FilledBox", null, failed), dropDown(null, "FilledBox", "Text", failed), dropDown("outlined", "OutlinedBox", null, failed), dropDown("outlined", "OutlinedBox", "Text", failed)));
  }

  /** The marks under a pointer. */
  static Stream<Spec> hovered(String toggle) {
    return Stream.of(choice("checkbox", "checkbox.MaterialCheckBox", null), choice("radio-button", "radiobutton.MaterialRadioButton", null), choice("switch", toggle, null)).map(one -> one.states("hovered", "checked,hovered"));
  }

  static Stream<Spec> all() {
    return Stream.of(rest(), dropDowns(), hovered("materialswitch.MaterialSwitch"), steps()).flatMap(one -> one);
  }

  private static Stream<Spec> rest() {
    return Stream.of(
        choice("checkbox", "checkbox.MaterialCheckBox", null).states("", "checked", "mixed", "disabled", "checked,disabled", "pressed", "focused", "checked,pressed", "checked,focused"),
        choice("checkbox", "checkbox.MaterialCheckBox", "Check").states("", "checked"),
        choice("radio-button", "radiobutton.MaterialRadioButton", null).states("", "checked", "disabled", "checked,disabled", "pressed", "focused", "checked,pressed", "checked,focused"),
        choice("radio-button", "radiobutton.MaterialRadioButton", "Radio").states("", "checked"),
        choice("switch", "materialswitch.MaterialSwitch", null).states("", "checked", "disabled", "checked,disabled", "pressed", "focused", "checked,pressed", "checked,focused"),
        choice("switch", "materialswitch.MaterialSwitch", "Switch").states("", "checked"),
        chip("assist", "Assist", "", "disabled", "pressed", "focused"),
        chip("filter", "Filter", "", "selected", "disabled", "selected,disabled"),
        chip("input", "Input", "", "disabled"), chip("suggestion", "Suggestion", "", "disabled"),
        slider("slider", "Slider", "android:value=\"40\"").number("value", 40).states("", "disabled", "focused"),
        range(),
        field(null, "FilledBox", "Label", null).states("", "disabled", "focused"), field(null, "FilledBox", "Label", "Text").states("", "disabled", "focused"), field(null, "FilledBox", null, "Text"), failed(null, "FilledBox", null), failed(null, "FilledBox", "Text"),
        field("outlined", "OutlinedBox", "Label", null).states("", "disabled", "focused"), field("outlined", "OutlinedBox", "Label", "Text").states("", "disabled", "focused"), field("outlined", "OutlinedBox", null, "Text"), failed("outlined", "OutlinedBox", null), failed("outlined", "OutlinedBox", "Text"));
  }
}
