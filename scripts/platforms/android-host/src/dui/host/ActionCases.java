package dui.host;

import android.R;
import android.content.Context;
import android.view.Menu;
import android.view.MenuItem;
import android.view.View;
import android.view.ViewGroup;
import android.view.ViewGroup.LayoutParams;
import android.widget.ActionMenuView;
import android.widget.ImageButton;
import android.widget.Toolbar;
import android.widget.ZoomButton;
import java.util.List;
import java.util.Set;
import java.util.stream.IntStream;
import java.util.stream.Stream;

/** What stands in an app bar: its buttons, and the menu that holds them. */
final class ActionCases {
  private static final int ICON = 24;
  private static final int HEIGHT = 56;
  private static final String[] STATES = {"", "disabled", "pressed", "focused"};

  private ActionCases() {}

  private static void add(Menu menu, String title, boolean icon) {
    MenuItem item = menu.add(title).setShowAsActionFlags(MenuItem.SHOW_AS_ACTION_ALWAYS);
    if (icon) item.setIcon(R.drawable.ic_menu_add);
  }

  /** Takes a view out of the one that made it, with the size it asked for. */
  static View alone(View view) {
    LayoutParams asked = view.getLayoutParams();
    ((ViewGroup) view.getParent()).removeView(view);
    view.setLayoutParams(new LayoutParams(asked.width, asked.height));
    return view;
  }

  /** The menu lays its items out when it is measured, so an item is taken from a measured one. */
  private static ActionMenuView measured(ActionMenuView menu) {
    menu.measure(View.MeasureSpec.UNSPECIFIED, View.MeasureSpec.makeMeasureSpec(Case.pixels(menu.getContext(), HEIGHT), View.MeasureSpec.AT_MOST));
    return menu;
  }

  private static View action(Context context, boolean icon) {
    ActionMenuView menu = new ActionMenuView(context);
    add(menu.getMenu(), "Action", icon);
    View item = measured(menu).getChildAt(0);
    if (icon) ((com.android.internal.view.menu.ActionMenuItemView) item).setIcon(Piece.icon(context, ICON));
    return alone(item);
  }

  private static View more(Context context) {
    ActionMenuView menu = new ActionMenuView(context);
    menu.getMenu().add("Later").setShowAsActionFlags(MenuItem.SHOW_AS_ACTION_NEVER);
    measured(menu);
    return alone(menu.getChildAt(0));
  }

  private static View back(Context context) {
    Toolbar bar = new Toolbar(context);
    bar.setNavigationIcon(context.obtainStyledAttributes(new int[] {R.attr.homeAsUpIndicator}).getDrawable(0));
    View button = IntStream.range(0, bar.getChildCount()).mapToObj(bar::getChildAt).filter(ImageButton.class::isInstance).findFirst().orElseThrow();
    // The bar gives its button the height of the bar.
    ((ViewGroup) button.getParent()).removeView(button);
    button.setLayoutParams(new LayoutParams(LayoutParams.WRAP_CONTENT, Case.pixels(context, HEIGHT)));
    return button;
  }

  private static Spec toolbar() {
    return new Spec("toolbar", "android.widget.ActionMenuView", (context, states) -> {
      ActionMenuView menu = new ActionMenuView(context);
      add(menu.getMenu(), "Edit", false);
      add(menu.getMenu(), "Share", false);
      menu.getMenu().add("Later").setShowAsActionFlags(MenuItem.SHOW_AS_ACTION_NEVER);
      return menu;
    }).slot("content", Piece.control("toolbar-button", "label", "Edit"), Piece.control("toolbar-button", "label", "Share"), java.util.Map.of("kind", "menu-button"));
  }

  private static View zoom(Context context, Set<String> states) {
    ZoomButton button = new ZoomButton(context);
    button.setImageDrawable(Piece.icon(context, ICON));
    return button;
  }

  static List<Spec> all() {
    return Stream.of(
        toolbar(),
        new Spec("toolbar-button", "android.view.MenuItem showAsAction=always", (context, states) -> action(context, false)).slot("label", "Action").states(STATES),
        new Spec("toolbar-button", "android.view.MenuItem showAsAction=always icon", (context, states) -> action(context, true)).form("icon").slot("icon", Piece.icon(ICON)).states("", "disabled", "pressed"),
        new Spec("menu-button", "android.widget.ActionMenuView overflow", (context, states) -> more(context)).states("", "pressed", "focused"),
        new Spec("back-button", "android.widget.Toolbar navigationIcon=?android:attr/homeAsUpIndicator", (context, states) -> back(context)).states("", "pressed", "focused"),
        new Spec("zoom-button", "android.widget.ZoomButton", ActionCases::zoom).slot("content", Piece.icon(ICON)).states("", "disabled", "pressed"))
        .toList();
  }
}
