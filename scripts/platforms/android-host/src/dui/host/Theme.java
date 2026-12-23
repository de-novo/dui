package dui.host;

import android.content.Context;
import android.content.res.ColorStateList;
import android.content.res.Resources;
import android.util.TypedValue;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/** The colors and opacities a theme gives its views, by the name of its attributes. */
final class Theme {
  private static final List<String> COLORS = List.of(
      "colorAccent", "colorBackground", "colorBackgroundFloating", "colorButtonNormal", "colorControlActivated",
      "colorControlHighlight", "colorControlNormal", "colorError", "colorForeground", "colorForegroundInverse", "colorPrimary",
      "colorPrimaryDark", "colorProgressBackgroundNormal", "colorSwitchThumbNormal", "textColorHint", "textColorLink",
      "textColorPrimary", "textColorPrimaryInverse", "textColorSecondary", "textColorTertiary", "textColorPrimaryDisableOnly",
      "textColorAlertDialogListItem", "actionMenuTextColor", "tooltipForegroundColor", "tooltipBackgroundColor");
  private static final List<String> OPACITIES = List.of("disabledAlpha", "primaryContentAlpha", "secondaryContentAlpha");
  private static final int[] DISABLED = {-android.R.attr.state_enabled};
  private static final int[] ENABLED = {android.R.attr.state_enabled};

  private Theme() {}

  /** Each color, and as `…Disabled` that of a disabled view where it is another one. */
  static Map<String, Object> read(Context context) {
    Map<String, Object> found = new LinkedHashMap<>();
    TypedValue value = new TypedValue();
    for (String name : COLORS) {
      if (!resolve(context, name, value)) continue;
      ColorStateList colors = value.resourceId == 0 ? ColorStateList.valueOf(value.data) : context.getColorStateList(value.resourceId);
      String enabled = Facts.hex(colors.getColorForState(ENABLED, colors.getDefaultColor()));
      String disabled = Facts.hex(colors.getColorForState(DISABLED, colors.getDefaultColor()));
      found.put(name, enabled);
      if (!disabled.equals(enabled)) found.put(name + "Disabled", disabled);
    }
    for (String name : OPACITIES) if (resolve(context, name, value)) found.put(name, Math.round(value.getFloat() * 1000) / 1000.0);
    return found;
  }

  private static boolean resolve(Context context, String name, TypedValue value) {
    Resources resources = context.getResources();
    int id = resources.getIdentifier(name, "attr", "android");
    return id != 0 && context.getTheme().resolveAttribute(id, value, true);
  }
}
