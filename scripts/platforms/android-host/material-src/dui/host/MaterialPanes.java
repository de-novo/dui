package dui.host;

import static dui.host.Markup.style;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Rect;
import android.graphics.drawable.Drawable;
import android.view.Menu;
import android.view.View;
import android.view.ViewGroup;
import android.widget.FrameLayout;
import com.google.android.material.appbar.MaterialToolbar;
import com.google.android.material.badge.BadgeDrawable;
import com.google.android.material.card.MaterialCardView;
import com.google.android.material.navigation.NavigationBarView;
import com.google.android.material.search.SearchBar;
import com.google.android.material.tabs.TabLayout;
import java.lang.reflect.Field;
import java.util.List;
import java.util.Map;
import java.util.stream.IntStream;
import java.util.stream.Stream;

/** Bars, cards and marks of Material Components. */
final class MaterialPanes {
  private static final String PLACE = "com.google.android.material.";
  private static final String[] WORDS = {"One", "Two", "Three"};
  private static final int WIDTH = 360;
  private static final int ICON = 24;

  private MaterialPanes() {}

  /** One control for each word, the first of them chosen. */
  private static Object[] chosen(String kind, Map<String, Object> extra) {
    return IntStream.range(0, WORDS.length).mapToObj(at -> {
      Map<String, Object> piece = Piece.control(kind, "label", WORDS[at]);
      Map<String, Object> slots = new java.util.TreeMap<>(extra);
      slots.put("label", List.of(WORDS[at]));
      piece.put("slots", slots);
      if (at == 0) piece.put("states", List.of("selected"));
      return piece;
    }).toArray();
  }

  static Spec card(String variant, String name) {
    Spec plain = Markup.spec("card", PLACE + "card.MaterialCardView", style("CardView" + (name == null ? "" : "." + name)));
    return new Spec(plain.kind, plain.source, (context, states) -> {
      MaterialCardView card = (MaterialCardView) plain.build.in(context, states);
      View content = new View(context);
      content.setMinimumHeight(Case.pixels(context, 60));
      card.addView(content, new ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, Case.pixels(context, 60)));
      return card;
    }).variant(variant).given(160, 60);
  }

  static Spec tabs(String variant, String name, boolean icons) {
    Spec plain = Markup.spec("tab-strip", PLACE + "tabs.TabLayout", name == null ? "" : style("TabLayout." + name));
    Map<String, Object> icon = icons ? Map.of("icon", List.of(Piece.icon(ICON))) : Map.of();
    Object[] pieces = chosen("tab", icon);
    if (variant != null) for (Object piece : pieces) ((Map<String, Object>) piece).put("variant", variant);
    return new Spec(plain.kind, plain.source, (context, states) -> {
      TabLayout strip = (TabLayout) plain.build.in(context, states);
      if (icons) strip.setTabIconTint(null);
      for (String word : WORDS) strip.addTab(strip.newTab().setText(word).setIcon(icons ? Piece.icon(context, ICON) : null));
      return strip;
    }).variant(variant).form(icons ? "icons" : null).slot("content", pieces).number("index", 0).given(WIDTH, null);
  }

  /** A bar of destinations with a picture and a label each. */
  static Spec places(String kind, String item, String type, Integer width, Integer height) {
    return places(kind, item, type, null, "", width, height);
  }

  static Spec places(String kind, String item, String type, String variant, String style, Integer width, Integer height) {
    Object[] pieces = chosen(item, Map.of("icon", List.of(Piece.icon(ICON))));
    if (variant != null) for (Object piece : pieces) ((Map<String, Object>) piece).put("variant", variant);
    return new Spec(kind, PLACE + type, (context, states) -> {
      NavigationBarView bar = (NavigationBarView) Markup.view(context, PLACE + type, style + " app:labelVisibilityMode=\"labeled\"");
      bar.setItemIconTintList(null);
      for (int at = 0; at < WORDS.length; at++) bar.getMenu().add(Menu.NONE, at + 1, at, WORDS[at]).setIcon(Piece.icon(context, ICON));
      return bar;
    }).variant(variant).slot("content", pieces).number("index", 0).given(width, height);
  }

  static Spec toolbar(String subtitle, boolean icon) {
    return toolbar(null, "", subtitle, icon);
  }

  static Spec toolbar(String variant, String style, String subtitle, boolean icon) {
    Spec plain = Markup.spec("navigation-bar", PLACE + "appbar.MaterialToolbar", style + " app:title=\"Title\"");
    Spec spec = new Spec(plain.kind, plain.source, (context, states) -> {
      MaterialToolbar bar = (MaterialToolbar) plain.build.in(context, states);
      bar.setSubtitle(subtitle);
      if (icon) bar.setNavigationIcon(Piece.icon(context, ICON));
      return bar;
    }).variant(variant).form(icon ? "leading" : subtitle == null ? null : "subtitle").slot("title", "Title").given(WIDTH, null);
    if (icon) spec.slot("leading", Piece.icon(ICON));
    return subtitle == null ? spec : spec.slot("subtitle", subtitle);
  }

  static Spec actions(String variant, String style) {
    Spec plain = Markup.spec("navigation-bar", PLACE + "appbar.MaterialToolbar", style + " app:title=\"Title\"");
    return new Spec(plain.kind, plain.source + " menu", (context, states) -> {
      MaterialToolbar bar = (MaterialToolbar) plain.build.in(context, states);
      Piece.addActions(context, bar.getMenu(), ICON);
      return bar;
    }).variant(variant).form("actions").slot("title", "Title").slot("actions", Piece.actions(ICON)).given(WIDTH, null);
  }

  /** The bar gives its picture the color of a content. */
  private static Spec search(String slot) {
    Spec plain = Markup.spec("search-field", PLACE + "search.SearchBar", "android:hint=\"Search\"");
    return new Spec(plain.kind, plain.source, (context, states) -> {
      SearchBar bar = (SearchBar) plain.build.in(context, states);
      bar.setNavigationIcon(Piece.icon(context, ICON));
      if (slot.equals("text")) bar.setText("Search");
      return bar;
    }).form(slot).slot("leading-icon", Map.of("block", ICON)).slot(slot, "Search").given(WIDTH, null);
  }

  /** A mark, which the library draws over the corner of another view: here it has a view of its own. */
  static Spec badge(String number) {
    Spec spec = new Spec("badge", PLACE + "badge.BadgeDrawable", (context, states) -> {
      BadgeDrawable badge = BadgeDrawable.create(context);
      if (number != null) badge.setNumber(Integer.parseInt(number));
      View owner = new View(context);
      new FrameLayout(context).addView(owner);
      owner.layout(0, 0, Case.pixels(context, 48), Case.pixels(context, 48));
      badge.updateBadgeCoordinates(owner, null);
      badge.setBounds(placeOf(badge));
      return shown(context, badge, badge.getBounds());
    }).form(number);
    return number == null ? spec : spec.slot("label", number);
  }

  /** The mark's own bounds are those of the view it is for; where it draws itself it does not say. */
  private static Rect placeOf(BadgeDrawable badge) {
    try {
      Field field = BadgeDrawable.class.getDeclaredField("badgeBounds");
      field.setAccessible(true);
      return (Rect) field.get(badge);
    } catch (ReflectiveOperationException error) {
      throw new IllegalStateException(error);
    }
  }

  /** A view that shows a drawable where the library put it. */
  private static View shown(Context context, Drawable drawable, Rect place) {
    return new View(context) {
      @Override
      protected void onMeasure(int width, int height) {
        setMeasuredDimension(place.width(), place.height());
      }

      @Override
      protected void onDraw(Canvas canvas) {
        canvas.translate(-place.left, -place.top);
        drawable.draw(canvas);
      }
    };
  }

  static Stream<Spec> all() {
    return Stream.of(
        card(null, "Elevated"), card("filled", "Filled"), card("outlined", "Outlined"),
        Markup.spec("divider", PLACE + "divider.MaterialDivider", "").given(240, 1),
        tabs(null, null, false), tabs(null, null, true), tabs("secondary", "Secondary", false),
        places("tab-bar", "tab-bar-item", "bottomnavigation.BottomNavigationView", WIDTH, null),
        places("navigation-rail", "navigation-rail-item", "navigationrail.NavigationRailView", null, 280),
        toolbar(null, false), toolbar("Subtitle", false), toolbar(null, true), actions(null, ""),
        search("placeholder"), search("text"), badge(null), badge("8"), badge("88"), PaneCases.tooltip());
  }
}
