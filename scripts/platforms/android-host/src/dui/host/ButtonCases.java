package dui.host;

import android.R;
import android.content.Context;
import android.view.View;
import android.widget.Button;
import android.widget.ImageButton;
import android.widget.ToggleButton;
import java.util.List;
import java.util.stream.Stream;

/** Views that are pressed. */
final class ButtonCases {
  private static final int ICON = 24;
  private static final String[] STATES = {"", "disabled", "pressed", "focused", "hovered"};

  private ButtonCases() {}

  private static Spec button(String variant, String source, int style) {
    return new Spec("button", source, (context, states) -> {
      Button button = new Button(context, null, style == 0 ? R.attr.buttonStyle : 0, style);
      button.setText("Button");
      return button;
    }).variant(variant).text("title", "Button").states(STATES);
  }

  private static Spec small() {
    return new Spec("button", "android.widget.Button style=?android:attr/buttonStyleSmall", (context, states) -> {
      Button button = new Button(context, null, R.attr.buttonStyleSmall);
      button.setText("Button");
      return button;
    }).size("small").text("title", "Button").states("", "disabled");
  }

  /** A picture as high as the padding of a text button leaves, which is what a smaller one is scaled to. */
  private static Spec flatImage() {
    int size = 28;
    return new Spec("icon-button", "android.widget.ImageButton style=?android:attr/borderlessButtonStyle", (context, states) -> {
      ImageButton button = new ImageButton(context, null, R.attr.borderlessButtonStyle);
      button.setImageDrawable(Piece.icon(context, size));
      return button;
    }).variant("borderless").slot("icon", Piece.icon(size)).states(STATES);
  }

  private static View image(Context context, int attribute) {
    ImageButton button = new ImageButton(context, null, attribute);
    button.setImageDrawable(Piece.icon(context, ICON));
    return button;
  }

  private static Spec toggle() {
    return new Spec("toggle-button", "android.widget.ToggleButton", (context, states) -> {
      ToggleButton toggle = new ToggleButton(context);
      toggle.setTextOn("On");
      toggle.setTextOff("Off");
      toggle.setChecked(states.contains("checked"));
      return toggle;
    });
  }

  static List<Spec> all() {
    return Stream.of(
        button(null, "android.widget.Button", 0),
        button("colored", "android.widget.Button style=@android:style/Widget.DeviceDefault.Button.Colored", R.style.Widget_DeviceDefault_Button_Colored),
        button("borderless", "android.widget.Button style=@android:style/Widget.DeviceDefault.Button.Borderless", R.style.Widget_DeviceDefault_Button_Borderless),
        button("borderless-colored", "android.widget.Button style=@android:style/Widget.DeviceDefault.Button.Borderless.Colored", R.style.Widget_DeviceDefault_Button_Borderless_Colored),
        small(),
        new Spec("icon-button", "android.widget.ImageButton", (context, states) -> image(context, R.attr.imageButtonStyle)).slot("icon", Piece.icon(ICON)).states(STATES),
        flatImage(),
        toggle().text("title", "Off").states(STATES),
        toggle().text("title", "On").states("checked", "checked,disabled", "checked,pressed", "checked,focused"))
        .toList();
  }
}
