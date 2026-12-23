package dui.host;

import static dui.host.Markup.style;
import static dui.host.Markup.text;

import android.content.Context;
import android.view.ContextThemeWrapper;
import android.view.Gravity;
import android.view.LayoutInflater;
import android.view.Menu;
import android.view.MenuItem;
import android.view.View;
import android.view.ViewGroup.LayoutParams;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import androidx.coordinatorlayout.widget.CoordinatorLayout;
import androidx.drawerlayout.widget.DrawerLayout;
import com.google.android.material.R;
import com.google.android.material.bottomappbar.BottomAppBar;
import com.google.android.material.bottomsheet.BottomSheetBehavior;
import com.google.android.material.button.MaterialButton;
import com.google.android.material.card.MaterialCardView;
import com.google.android.material.floatingactionbutton.FloatingActionButton;
import com.google.android.material.listitem.ListItemLayout;
import com.google.android.material.navigation.NavigationView;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.stream.Stream;

/** Toolbars, drawers, sheets and the rows of a list of Material Components. */
final class MaterialBars {
  private static final String PLACE = "com.google.android.material.";
  private static final int WIDTH = 360;
  private static final int ICON = 24;
  private static final int BUTTONS = 3;
  private static final int SHEET = 160;
  private static final String BORDERLESS = "style=\"?attr/borderlessButtonStyle\"";
  /** Room above a bar for the part of a button that stands out of it. */
  private static final int ABOVE = 40;

  private MaterialBars() {}

  private static MaterialButton iconButton(Context context) {
    MaterialButton button = (MaterialButton) Markup.view(context, PLACE + "button.MaterialButton", "style=\"?attr/materialIconButtonStyle\"");
    button.setIconTint(null);
    button.setIcon(Piece.icon(context, ICON));
    return button;
  }

  /** A bar of picture buttons, in a row or below each other. */
  private static Spec toolbar(String variant, String type, String name, boolean upright, Integer width) {
    Object[] pieces = new Object[BUTTONS];
    for (int at = 0; at < BUTTONS; at++) pieces[at] = Map.of("kind", "icon-button", "variant", "toolbar", "slots", Map.of("icon", List.of(Piece.icon(ICON))));
    Spec plain = Markup.spec("toolbar", PLACE + type, style(name));
    return new Spec(plain.kind, plain.source, (context, states) -> {
      FrameLayout bar = (FrameLayout) plain.build.in(context, states);
      LinearLayout row = new LinearLayout(bar.getContext());
      row.setOrientation(upright ? LinearLayout.VERTICAL : LinearLayout.HORIZONTAL);
      for (int at = 0; at < BUTTONS; at++) row.addView(iconButton(bar.getContext()));
      bar.addView(row, new FrameLayout.LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT, Gravity.CENTER_VERTICAL));
      return bar;
    }).variant(variant).slot("content", pieces).given(width, null);
  }

  /** A toolbar of buttons with texts. */
  private static Spec words(String variant, String type, String name) {
    return words(variant, type, name, BORDERLESS, "One", "Two").form("text");
  }

  /** Buttons whose texts are wider than a button has to be, so that their sides show. */
  private static Spec wide(String variant, String type, String name, String button) {
    return words(variant, type, name, button, "Longer text", "Longest of texts");
  }

  private static Spec words(String variant, String type, String name, String button, String... texts) {
    Object[] pieces = java.util.Arrays.stream(texts).map(text -> Map.of("kind", "button", "variant", variant.endsWith("vibrant") ? "toolbar-vibrant" : "toolbar", "slots", Map.of("label", List.of(text)))).toArray();
    Spec plain = Markup.spec("toolbar", PLACE + type, style(name));
    return new Spec(plain.kind, plain.source, (context, states) -> {
      FrameLayout bar = (FrameLayout) plain.build.in(context, states);
      LinearLayout row = new LinearLayout(bar.getContext());
      for (String text : texts) row.addView(Markup.view(bar.getContext(), PLACE + "button.MaterialButton", button + text(text)));
      bar.addView(row, new FrameLayout.LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT, Gravity.CENTER_VERTICAL));
      return bar;
    }).variant(variant).slot("content", pieces);
  }

  /** The bar below a page, with a picture at its start and two actions at its end. */
  static Spec bottom(String variant, String style, boolean tinted) {
    Map<String, Object> action = Map.of("kind", "icon-button", "variant", "toolbar", "slots", Map.of("icon", List.of(Piece.icon(ICON))));
    Object[] actions = {action, action};
    Spec plain = Markup.spec("toolbar", PLACE + "bottomappbar.BottomAppBar", style);
    return new Spec(plain.kind, plain.source, (context, states) -> {
      BottomAppBar bar = (BottomAppBar) plain.build.in(context, states);
      bar.setNavigationIcon(Piece.icon(context, ICON));
      for (int at = 0; at < actions.length; at++) bar.getMenu().add("Action").setIcon(Piece.icon(context, ICON)).setShowAsAction(MenuItem.SHOW_AS_ACTION_ALWAYS);
      return bar;
    }).variant(variant).slot("leading", tinted ? Map.of("block", ICON) : Piece.icon(ICON)).slot("actions", actions).given(WIDTH, null);
  }

  /** The bar with a floating button that is anchored to it, for which it may have a cut. */
  static Spec anchored(Spec bar, String attributes, int height) {
    Map<String, Object> button = new java.util.TreeMap<>(Map.of("kind", "floating-action-button", "slots", Map.of("icon", List.of(Piece.icon(ICON)))));
    if (Design.DRAWN != Design.OLDER && "bottom".equals(bar.variant)) button.put("given", Map.of("elevation", 0));
    Spec page = new Spec(bar.kind, bar.source, (context, states) -> {
      CoordinatorLayout around = new CoordinatorLayout(context);
      View below = bar.build.in(context, states);
      below.setId(View.generateViewId());
      CoordinatorLayout.LayoutParams place = new CoordinatorLayout.LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT);
      place.gravity = Gravity.BOTTOM;
      around.addView(below, place);
      FloatingActionButton floating = (FloatingActionButton) Markup.view(context, PLACE + "floatingactionbutton.FloatingActionButton", attributes);
      floating.setImageTintList(null);
      floating.setImageDrawable(Piece.icon(context, ICON));
      CoordinatorLayout.LayoutParams anchored = new CoordinatorLayout.LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT);
      anchored.setAnchorId(below.getId());
      around.addView(floating, anchored);
      return around;
    }).variant(bar.variant).form("button").slot("floating-button", button).given(WIDTH, height + ABOVE).below(ABOVE);
    bar.slots.forEach((name, pieces) -> page.slot(name, pieces.toArray()));
    return page;
  }

  private static void add(NavigationView drawer, List<Object> pieces, int group, String text, boolean chosen) {
    MenuItem item = drawer.getMenu().add(group, pieces.size() + 1, Menu.NONE, text).setIcon(Piece.icon(drawer.getContext(), ICON)).setCheckable(true);
    item.setChecked(chosen);
    pieces.add(place(text, chosen));
  }

  private static Map<String, Object> place(String text, boolean chosen) {
    Map<String, Object> piece = Piece.control("navigation-drawer-item", "label", text);
    piece.put("slots", new java.util.TreeMap<>(Map.of("label", List.of(text), "icon", List.of(Piece.icon(ICON)))));
    if (chosen) piece.put("states", List.of("selected"));
    return piece;
  }

  /** @param slides whether it is the drawer of a DrawerLayout, which gives it its corners */
  static Spec drawer(boolean slides) {
    return new Spec("navigation-drawer", PLACE + "navigation.NavigationView", (context, states) -> {
      NavigationView drawer = (NavigationView) Markup.view(context, PLACE + "navigation.NavigationView", "");
      drawer.setItemIconTintList(null);
      List<Object> pieces = new ArrayList<>();
      add(drawer, pieces, 0, "One", true);
      add(drawer, pieces, 0, "Two", false);
      if (!slides) return drawer;
      DrawerLayout page = new DrawerLayout(context);
      // The rest of the page beside the drawer would be in the picture.
      Hidden.write(page, "mMinDrawerMargin", 0);
      page.addView(drawer, new DrawerLayout.LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT, Gravity.START));
      page.openDrawer(drawer, false);
      return page;
    }).variant(slides ? null : "permanent").slot("content", place("One", true), place("Two", false)).given(WIDTH, 240);
  }

  /** The window of a BottomSheetDialog with its sheet, which is as high as the page. */
  static Spec sheet(boolean handle) {
    return new Spec("bottom-sheet", PLACE + "bottomsheet.BottomSheetDialog", (context, states) -> {
      Context themed = new ContextThemeWrapper(context, Design.DRAWN == Design.OLDER ? R.style.ThemeOverlay_MaterialComponents_BottomSheetDialog : R.style.ThemeOverlay_Material3_BottomSheetDialog);
      View window = LayoutInflater.from(themed).inflate(R.layout.design_bottom_sheet_dialog, new FrameLayout(themed), false);
      FrameLayout sheet = window.findViewById(R.id.design_bottom_sheet);
      LinearLayout column = new LinearLayout(themed);
      column.setOrientation(LinearLayout.VERTICAL);
      if (handle) column.addView(Markup.view(themed, PLACE + "bottomsheet.BottomSheetDragHandleView", "android:layout_width=\"match_parent\""));
      sheet.addView(column, new FrameLayout.LayoutParams(LayoutParams.MATCH_PARENT, Case.pixels(context, SHEET)));
      BottomSheetBehavior.from(sheet).setState(BottomSheetBehavior.STATE_EXPANDED);
      return window;
    }).variant(handle ? null : "plain").given(WIDTH, SHEET);
  }

  private static View words(Context context, String overline, String supporting) {
    LinearLayout column = new LinearLayout(context);
    column.setOrientation(LinearLayout.VERTICAL);
    String type = "TextView";
    if (overline != null) column.addView(Markup.view(context, type, style("TextView.ListItem.Overline") + text(overline)));
    column.addView(Markup.view(context, type, style("TextView.ListItem.LabelText") + text("Title")));
    if (supporting != null) column.addView(Markup.view(context, type, style("TextView.ListItem.SupportingText") + text(supporting)));
    return column;
  }

  /** A row whose card and texts have the library's styles; the application puts them together. */
  private static Spec row(String form, int position, String overline, String supporting, boolean segmented) {
    Spec spec = new Spec("list-row", PLACE + "listitem.ListItemCardView" + (segmented ? " " + style("ListItemCardView.Segmented").replace('"', '\'') : ""), (context, states) -> {
      ListItemLayout item = new ListItemLayout(context);
      MaterialCardView card = (MaterialCardView) Markup.view(item.getContext(), PLACE + "listitem.ListItemCardView", "android:checkable=\"true\" android:clickable=\"true\"" + (segmented ? " " + style("ListItemCardView.Segmented") : ""));
      card.addView(words(card.getContext(), overline, supporting));
      card.setChecked(states.contains("selected"));
      item.addView(card, new FrameLayout.LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT));
      item.updateAppearance(position);
      return item;
    }).variant(segmented ? "segmented" : null).form(form).slot("title", "Title").given(WIDTH, null);
    if (overline != null) spec.slot("overline", overline);
    if (supporting != null) spec.slot("supporting-text", supporting);
    return spec.number("index", position == ListItemLayout.POSITION_FIRST || position == ListItemLayout.POSITION_SINGLE ? 0 : position == ListItemLayout.POSITION_LAST ? 2 : 1)
        .number("count", position == ListItemLayout.POSITION_SINGLE ? 1 : 3);
  }

  private static Stream<Spec> rows(boolean segmented) {
    String[] states = {"", "selected", "disabled", "pressed", "hovered", "focused"};
    return Stream.of(
        row(null, ListItemLayout.POSITION_MIDDLE, null, null, segmented).states(states),
        row("first", ListItemLayout.POSITION_FIRST, null, null, segmented), row("last", ListItemLayout.POSITION_LAST, null, null, segmented), row("only", ListItemLayout.POSITION_SINGLE, null, null, segmented),
        row("supporting", ListItemLayout.POSITION_MIDDLE, null, "Supporting", segmented).states("", "selected", "disabled"), row("full", ListItemLayout.POSITION_MIDDLE, "Overline", "Supporting", segmented).states("", "selected"));
  }

  static Stream<Spec> all() {
    return Stream.of(
        Stream.of(
            toolbar("docked", "dockedtoolbar.DockedToolbarLayout", "DockedToolbar", false, WIDTH), toolbar("docked-vibrant", "dockedtoolbar.DockedToolbarLayout", "DockedToolbar.Vibrant", false, WIDTH),
            toolbar("floating", "floatingtoolbar.FloatingToolbarLayout", "FloatingToolbar", false, null), toolbar("floating-vibrant", "floatingtoolbar.FloatingToolbarLayout", "FloatingToolbar.Vibrant", false, null),
            toolbar("floating-vertical", "floatingtoolbar.FloatingToolbarLayout", "FloatingToolbar", true, null),
            words("docked", "dockedtoolbar.DockedToolbarLayout", "DockedToolbar"), words("docked-vibrant", "dockedtoolbar.DockedToolbarLayout", "DockedToolbar.Vibrant"), words("floating", "floatingtoolbar.FloatingToolbarLayout", "FloatingToolbar"), words("floating-vibrant", "floatingtoolbar.FloatingToolbarLayout", "FloatingToolbar.Vibrant"), bottom("bottom", "", true), anchored(bottom("bottom", "", true), "", 80), bottom("bottom-legacy", style("BottomAppBar.Legacy"), true), anchored(bottom("bottom-legacy", style("BottomAppBar.Legacy"), true), "", 56), wide("docked-vibrant", "dockedtoolbar.DockedToolbarLayout", "DockedToolbar.Vibrant", "").form("filled"), wide("docked", "dockedtoolbar.DockedToolbarLayout", "DockedToolbar", "").form("filled"),
            wide("docked", "dockedtoolbar.DockedToolbarLayout", "DockedToolbar", BORDERLESS).form("text-wide"),
            drawer(true), drawer(false), sheet(true), sheet(false)),
        rows(false), rows(true)).flatMap(one -> one);
  }
}
