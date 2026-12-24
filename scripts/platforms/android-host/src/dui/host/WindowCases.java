package dui.host;

import android.R;
import android.content.Context;
import android.content.res.TypedArray;
import android.view.LayoutInflater;
import android.view.View;
import android.view.ViewGroup;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;
import com.android.internal.view.menu.ListMenuItemView;
import com.android.internal.view.menu.MenuBuilder;
import com.android.internal.view.menu.MenuItemImpl;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.stream.Stream;

/**
 * Menus and the lists under a view. The host has no window manager, so a case puts what the framework inflates
 * for the window into a view with the background and the height that the theme gives the window.
 */
final class WindowCases {
  /** The narrowest menu; its window is as wide as its widest item. */
  private static final int MENU_WIDTH = 196;

  private WindowCases() {}

  private static ListMenuItemView item(Context context, MenuBuilder menu, String text, Set<String> states) {
    MenuItemImpl item = (MenuItemImpl) menu.add(text);
    item.setEnabled(!states.contains("disabled"));
    if (states.contains("checkable")) item.setCheckable(true).setChecked(states.contains("checked"));
    ListMenuItemView view = (ListMenuItemView) LayoutInflater.from(context).inflate(com.android.internal.R.layout.popup_menu_item_layout, new FrameLayout(context), false);
    view.initialize(item, 0);
    view.setGroupDividerEnabled(false);
    return view;
  }

  private static Spec item(String... states) {
    return new Spec("menu-item", "android.widget.PopupMenu item", (context, all) ->
        item(context, new MenuBuilder(context), "Item", all.contains("checked") ? Set.of("checkable", "checked") : all)).slot("label", "Item").given(MENU_WIDTH, null).states(states);
  }

  private static Spec menu() {
    return new Spec("menu", "android.widget.PopupMenu", (context, states) -> {
      LinearLayout list = new LinearLayout(context);
      list.setOrientation(LinearLayout.VERTICAL);
      MenuBuilder menu = new MenuBuilder(context);
      for (String text : new String[] {"First", "Second"}) list.addView(item(context, menu, text, Set.of()));
      TypedArray style = context.obtainStyledAttributes(null, new int[] {R.attr.popupBackground, R.attr.popupElevation}, R.attr.popupMenuStyle, 0);
      list.setBackground(style.getDrawable(0));
      list.setElevation(style.getDimension(1, 0));
      return list;
    }).slot("content", Piece.control("menu-item", "label", "First"), Piece.control("menu-item", "label", "Second")).given(MENU_WIDTH, null);
  }

  /** A row of the list under a spinner or a field, which is a text of the framework's layout. */
  static View dropRow(Context context, int layout, String text) {
    TextView row = (TextView) LayoutInflater.from(context).inflate(layout, new FrameLayout(context), false);
    row.setText(text);
    return row;
  }

  private static Spec dropRow(String variant, String name, int layout) {
    return new Spec("menu-item", "@android:layout/" + name, (context, states) -> dropRow(context, layout, "Item")).variant(variant).slot("label", "Item").given(MENU_WIDTH, null);
  }

  /** The list that opens under a view, whose style names its background and its elevation. */
  private static Spec drop(String variant, String source, int layout, int viewStyle, int[] window, String hint) {
    Spec spec = new Spec("menu", source, (context, states) -> {
      LinearLayout list = new LinearLayout(context);
      list.setOrientation(LinearLayout.VERTICAL);
      for (String text : new String[] {"First", "Second"}) list.addView(dropRow(context, layout, text));
      if (hint != null) list.addView(dropRow(context, com.android.internal.R.layout.simple_dropdown_hint, hint), new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
      TypedArray style = context.obtainStyledAttributes(null, window, viewStyle, 0);
      list.setBackground(style.getDrawable(0));
      list.setElevation(style.getDimension(1, 0));
      return list;
    }).variant(variant).slot("content", row(variant, "First"), row(variant, "Second")).given(MENU_WIDTH, null);
    return hint == null ? spec : spec.slot("hint", hint);
  }

  static Object row(String variant, String text) {
    Map<String, Object> piece = new LinkedHashMap<>(Piece.control("menu-item", "label", text));
    piece.put("variant", variant);
    return piece;
  }

  static List<Spec> all() {
    int[] popup = {R.attr.popupBackground, R.attr.popupElevation};
    return Stream.of(
        item("", "disabled", "checked"), menu(),
        dropRow("spinner", "simple_spinner_dropdown_item", R.layout.simple_spinner_dropdown_item),
        dropRow("completion", "simple_dropdown_item_1line", R.layout.simple_dropdown_item_1line),
        drop("spinner", "android.widget.Spinner popup", R.layout.simple_spinner_dropdown_item, R.attr.dropDownSpinnerStyle, popup, null),
        drop("completion", "android.widget.AutoCompleteTextView popup", R.layout.simple_dropdown_item_1line, R.attr.autoCompleteTextViewStyle, popup, "Hint"))
        .toList();
  }
}
