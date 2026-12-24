package dui.host;

import android.content.Context;
import android.graphics.drawable.ColorDrawable;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.InsetDrawable;
import java.util.Map;

/** What the cases put into a view, as a drawable and as the piece of the facts. */
final class Piece {
  /** The color of a picture that the application supplies, the same in both schemes. */
  static final int COLOR = 0xff3366cc;
  private static final String HEX = "#3366cc";

  private Piece() {}

  /** A solid square that stands for a picture of the application's. */
  static Drawable icon(Context context, int size) {
    int pixels = Case.pixels(context, size);
    ColorDrawable block = new ColorDrawable(COLOR);
    block.setBounds(0, 0, pixels, pixels);
    return new InsetDrawable(block, 0) {
      @Override
      public int getIntrinsicWidth() {
        return pixels;
      }

      @Override
      public int getIntrinsicHeight() {
        return pixels;
      }
    };
  }

  static Map<String, Object> icon(int size) {
    return icon(size, size);
  }

  static Map<String, Object> icon(int width, int height) {
    return Map.of("box", new java.util.TreeMap<>(Map.of("width", width, "height", height, "color", HEX)));
  }

  /** What a bar shows of a menu of three: an item with a picture, one with a word, and the button of the rest. */
  static Object[] actions(int icon) {
    return new Object[] {control("toolbar-button", "icon", icon(icon)), control("toolbar-button", "label", "Edit"), Map.of("kind", "menu-button")};
  }

  static void addActions(Context context, android.view.Menu menu, int icon) {
    menu.add("Find").setIcon(icon(context, icon)).setShowAsAction(android.view.MenuItem.SHOW_AS_ACTION_ALWAYS);
    menu.add("Edit").setShowAsAction(android.view.MenuItem.SHOW_AS_ACTION_ALWAYS);
    menu.add("Later").setShowAsAction(android.view.MenuItem.SHOW_AS_ACTION_NEVER);
  }

  /** Another control inside the view. */
  static Map<String, Object> control(String kind, String slot, Object content) {
    Map<String, Object> piece = new java.util.LinkedHashMap<>();
    piece.put("kind", kind);
    piece.put("slots", Map.of(slot, java.util.List.of(content)));
    return piece;
  }
}
