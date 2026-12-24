package dui.host;

import static dui.host.Markup.style;

import android.content.Context;
import android.content.res.TypedArray;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.InsetDrawable;
import android.view.ContextThemeWrapper;
import android.view.LayoutInflater;
import android.view.View;
import android.view.ViewGroup;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;
import androidx.appcompat.view.menu.ListMenuItemView;
import androidx.appcompat.view.menu.MenuBuilder;
import androidx.appcompat.view.menu.MenuItemImpl;
import com.google.android.material.R;
import com.google.android.material.dialog.MaterialAlertDialogBuilder;
import com.google.android.material.progressindicator.BaseProgressIndicator;
import com.google.android.material.snackbar.Snackbar;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.stream.Stream;

/** What Material Components opens over a page, put into a view, and its indicators of progress. */
final class MaterialWindows {
  private static final String PLACE = "com.google.android.material.";
  private static final int MENU_WIDTH = 196;
  private static final int DIALOG_WIDTH = 312;

  private MaterialWindows() {}

  static Spec snackBar(String action) {
    Spec spec = new Spec("snack-bar", PLACE + "snackbar.Snackbar", (context, states) -> {
      Snackbar bar = Snackbar.make(context, new FrameLayout(context), "Message", Snackbar.LENGTH_INDEFINITE);
      if (action != null) bar.setAction(action, view -> {});
      return bar.getView();
    }).form(action == null ? null : "action").slot("text", "Message").given(344, null);
    return action == null ? spec : spec.slot("action", action);
  }

  private static Map<String, Object> button(String text) {
    Map<String, Object> piece = Piece.control("button", "label", text);
    piece.put("variant", "button-bar");
    return piece;
  }

  private static ListMenuItemView item(Context context, MenuBuilder menu, String text, Set<String> states) {
    MenuItemImpl item = (MenuItemImpl) menu.add(text);
    item.setEnabled(!states.contains("disabled"));
    ListMenuItemView view = (ListMenuItemView) LayoutInflater.from(context).inflate(androidx.appcompat.R.layout.abc_popup_menu_item_layout, new FrameLayout(context), false);
    view.initialize(item, 0);
    view.setGroupDividerEnabled(false);
    // The list of the menu shows the highlight of the row that has the pointer or the focus.
    if (states.contains("pressed") || states.contains("hovered") || states.contains("focused"))
      view.setBackground(context.obtainStyledAttributes(null, new int[] {android.R.attr.listSelector}, android.R.attr.dropDownListViewStyle, 0).getDrawable(0));
    return view;
  }

  static Spec item(String... states) {
    return new Spec("menu-item", "androidx.appcompat.widget.PopupMenu item", (context, all) -> item(context, new MenuBuilder(context), "Item", all))
        .slot("label", "Item").given(MENU_WIDTH, null).states(states);
  }

  static Spec menu() {
    return new Spec("menu", "androidx.appcompat.widget.PopupMenu", (context, states) -> {
      LinearLayout list = new LinearLayout(context);
      list.setOrientation(LinearLayout.VERTICAL);
      MenuBuilder menu = new MenuBuilder(context);
      for (String text : new String[] {"First", "Second"}) list.addView(item(context, menu, text, Set.of()));
      TypedArray style = context.obtainStyledAttributes(null, new int[] {android.R.attr.popupBackground, android.R.attr.popupElevation}, androidx.appcompat.R.attr.popupMenuStyle, 0);
      list.setBackground(style.getDrawable(0));
      list.setElevation(style.getDimension(1, 0));
      return list;
    }).slot("content", Piece.control("menu-item", "label", "First"), Piece.control("menu-item", "label", "Second")).given(MENU_WIDTH, null);
  }

  private static void show(View dialog, int id, String text) {
    TextView view = dialog.findViewById(id);
    view.setText(text);
    view.setVisibility(View.VISIBLE);
  }

  /**
   * The layout of an alert dialog, filled as appcompat's own controller fills it. The builder
   * would find its theme in the page's by a value that the bridge leaves out, so it is named here.
   */
  static Spec alert() {
    return new Spec("alert-dialog", PLACE + "dialog.MaterialAlertDialogBuilder", (context, states) -> {
      MaterialAlertDialogBuilder builder = new MaterialAlertDialogBuilder(context, Design.DRAWN == Design.OLDER ? R.style.ThemeOverlay_MaterialComponents_MaterialAlertDialog : R.style.ThemeOverlay_Material3_MaterialAlertDialog);
      Context themed = builder.getContext();
      TypedArray style = themed.obtainStyledAttributes(null, new int[] {android.R.attr.layout}, androidx.appcompat.R.attr.alertDialogStyle, 0);
      ViewGroup dialog = (ViewGroup) LayoutInflater.from(themed).inflate(style.getResourceId(0, 0), new FrameLayout(themed), false);
      dialog.findViewById(android.R.id.icon).setVisibility(View.GONE);
      dialog.findViewById(androidx.appcompat.R.id.customPanel).setVisibility(View.GONE);
      show(dialog, androidx.appcompat.R.id.alertTitle, "Title");
      show(dialog, android.R.id.message, "Text");
      show(dialog, android.R.id.button1, "OK");
      show(dialog, android.R.id.button2, "Cancel");
      dialog.findViewById(android.R.id.button3).setVisibility(View.GONE);
      FrameLayout window = new FrameLayout(themed);
      window.addView(dialog);
      Drawable ground = builder.getBackground();
      window.setBackground(ground instanceof InsetDrawable inset ? inset.getDrawable() : ground);
      window.setElevation(themed.obtainStyledAttributes(new int[] {android.R.attr.windowElevation}).getDimension(0, 0));
      return window;
    }).slot("title", "Title").slot("text", "Text").slot("actions", button("Cancel"), button("OK")).given(DIALOG_WIDTH, null);
  }

  static Spec progress(String kind, String type, Integer width) {
    return Markup.spec(kind, PLACE + "progressindicator." + type, "android:progress=\"40\"").number("value", 0.4).number("minimum", 0).number("maximum", 1).given(width, null);
  }

  /**
   * An indicator whose line has the shape of a wave. The wave rises only after the value has moved, so
   * the view gets its value once it is on the page.
   */
  private static Spec wavy(String kind, String type, Integer width) {
    String attributes = "style=\"@style/Widget.Material3Expressive." + type + ".Wavy\"";
    return new Spec(kind, PLACE + "progressindicator." + type + " " + attributes.replace('"', '\''), (context, states) -> {
      BaseProgressIndicator<?> view = (BaseProgressIndicator<?>) Markup.view(context, PLACE + "progressindicator." + type, attributes);
      view.addOnAttachStateChangeListener(new View.OnAttachStateChangeListener() {
        @Override
        public void onViewAttachedToWindow(View attached) {
          view.setProgressCompat(40, true);
        }

        @Override
        public void onViewDetachedFromWindow(View detached) {}
      });
      return view;
    }).variant("wavy").number("value", 0.4).number("minimum", 0).number("maximum", 1).given(width, null).followed();
  }

  /** The shape that turns into others; it has no known part. */
  private static Spec loading(String variant, String name) {
    return Markup.spec("progress-ring", PLACE + "loadingindicator.LoadingIndicator", style(name)).variant(variant).states("indeterminate").starting();
  }

  static Stream<Spec> all() {
    return Stream.of(
        snackBar(null), snackBar("Action"), item("", "disabled", "hovered", "pressed", "focused"), menu(), wavy("progress-bar", "LinearProgressIndicator", 160), wavy("progress-bar", "LinearProgressIndicator", 190).form("uneven"), wavy("progress-ring", "CircularProgressIndicator", null), alert(),
        progress("progress-bar", "LinearProgressIndicator", 160), progress("progress-ring", "CircularProgressIndicator", null),
        loading("morphing", "LoadingIndicator"), loading("morphing-contained", "LoadingIndicator.Contained"));
  }
}
