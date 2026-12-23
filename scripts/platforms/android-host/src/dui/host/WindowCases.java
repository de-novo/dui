package dui.host;

import android.R;
import android.content.Context;
import android.content.res.TypedArray;
import android.graphics.drawable.InsetDrawable;
import android.util.TypedValue;
import android.view.ContextThemeWrapper;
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
 * Menus and dialogs. The host has no window manager, so a case puts what the framework inflates
 * for the window into a view with the background and the height that the theme gives the window.
 */
final class WindowCases {
  /** The narrowest menu; its window is as wide as its widest item. */
  private static final int MENU_WIDTH = 196;
  private static final int DIALOG_WIDTH = 312;

  private WindowCases() {}

  private static int resource(Context context, int attribute) {
    TypedValue value = new TypedValue();
    context.getTheme().resolveAttribute(attribute, value, true);
    return value.resourceId;
  }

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

  private static Object action(String text) {
    Map<String, Object> piece = new LinkedHashMap<>(Piece.control("button", "label", text));
    piece.put("variant", "button-bar");
    return piece;
  }

  private static void show(View dialog, int id, String text) {
    TextView view = dialog.findViewById(id);
    view.setText(text);
    view.setVisibility(View.VISIBLE);
  }

  /** The layout of an alert dialog, filled as the framework's own controller fills it. */
  private static Spec alert() {
    return new Spec("alert-dialog", "android.app.AlertDialog", (context, states) -> {
      Context themed = new ContextThemeWrapper(context, resource(context, R.attr.alertDialogTheme));
      TypedArray style = themed.obtainStyledAttributes(null, new int[] {R.attr.layout}, R.attr.alertDialogStyle, 0);
      ViewGroup dialog = (ViewGroup) LayoutInflater.from(themed).inflate(style.getResourceId(0, 0), new FrameLayout(themed), false);
      dialog.findViewById(R.id.icon).setVisibility(View.GONE);
      dialog.findViewById(com.android.internal.R.id.customPanel).setVisibility(View.GONE);
      show(dialog, com.android.internal.R.id.alertTitle, "Title");
      show(dialog, R.id.message, "Text");
      show(dialog, R.id.button1, "OK");
      show(dialog, R.id.button2, "Cancel");
      dialog.findViewById(R.id.button3).setVisibility(View.GONE);
      FrameLayout window = new FrameLayout(themed);
      window.addView(dialog);
      // The window is larger than what it shows by the room around the shape of its background.
      window.setBackground(((InsetDrawable) themed.getDrawable(resource(themed, R.attr.windowBackground))).getDrawable());
      window.setElevation(themed.obtainStyledAttributes(new int[] {R.attr.windowElevation}).getDimension(0, 0));
      return window;
    }).slot("title", "Title").slot("text", "Text").slot("actions", action("Cancel"), action("OK")).given(DIALOG_WIDTH, null);
  }

  static List<Spec> all() {
    return Stream.of(item("", "disabled", "checked"), menu(), alert()).toList();
  }
}
