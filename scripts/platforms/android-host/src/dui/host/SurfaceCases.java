package dui.host;

import android.R;
import android.content.Context;
import android.content.res.TypedArray;
import android.graphics.Rect;
import android.text.SpannableString;
import android.text.Spanned;
import android.text.style.URLSpan;
import android.view.LayoutInflater;
import android.view.View;
import android.view.ViewGroup;
import android.widget.BaseAdapter;
import android.widget.FrameLayout;
import android.widget.Gallery;
import android.widget.HorizontalScrollView;
import android.widget.QuickContactBadge;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.ToastPresenter;
import java.util.List;
import java.util.stream.Stream;

/** Surfaces that hold what the application gives them, and the marks the framework adds. */
final class SurfaceCases {
  private static final int PAGE = 120;
  private static final int LONG = 300;
  private static final int CARD = 80;

  private SurfaceCases() {}

  private static View block(Context context, int width, int height) {
    View block = new View(context);
    block.setBackground(Piece.icon(context, 1));
    // A view that scrolls asks its content how large it is, and a gallery each of its items.
    block.setMinimumWidth(Case.pixels(context, width));
    block.setMinimumHeight(Case.pixels(context, height));
    block.setLayoutParams(new FrameLayout.LayoutParams(Case.pixels(context, width), Case.pixels(context, height)));
    return block;
  }

  private static Spec avatar() {
    return new Spec("avatar", "android.widget.QuickContactBadge", (context, states) -> {
      QuickContactBadge badge = new QuickContactBadge(context);
      badge.setImageDrawable(Piece.icon(context, CARD / 2));
      return badge;
    }).slot("content", Piece.icon(CARD / 2)).states("", "pressed");
  }

  /** The corner that the framework draws over the picture, without a picture under it. */
  private static Spec badge() {
    return new Spec("avatar", "android.widget.QuickContactBadge", (context, states) -> new QuickContactBadge(context)).form("empty").given(CARD / 2, CARD / 2);
  }

  /** A window that is larger than its content shows what the background paints between them. */
  private static Spec popover(boolean larger) {
    Spec spec = new Spec("popover", "android.widget.PopupWindow", (context, states) -> {
      FrameLayout window = new FrameLayout(context);
      TypedArray style = context.obtainStyledAttributes(null, new int[] {R.attr.popupBackground, R.attr.popupElevation}, R.attr.popupWindowStyle, 0);
      window.setBackground(style.getDrawable(0));
      window.setElevation(style.getDimension(1, 0));
      window.addView(block(context, CARD, CARD / 2));
      return window;
    }).slot("content", Piece.icon(CARD, CARD / 2));
    return larger ? spec.form("larger").given(CARD + 20, CARD / 2 + 20) : spec;
  }

  /**
   * The text toast of a current application: the system draws it with the application's icon. The
   * framework's other layout, without one, is that of an application made for Android 10 or older.
   */
  private static Spec toast(boolean icon) {
    Spec spec = new Spec("toast", "android.widget.Toast", (context, states) -> {
      View toast = ToastPresenter.getTextToastViewWithIcon(context, "Saved", Piece.icon(context, 24));
      if (!icon) toast.findViewById(R.id.icon).setVisibility(View.GONE);
      return toast;
    }).slot("text", "Saved");
    return icon ? spec.form("icon").slot("icon", Piece.icon(24)) : spec;
  }

  private static Spec link() {
    return new Spec("link", "android.widget.TextView android.text.style.URLSpan", (context, states) -> {
      SpannableString text = new SpannableString("Link");
      text.setSpan(new URLSpan("https://example.com"), 0, text.length(), Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
      TextView view = new TextView(context);
      view.setText(text);
      return view;
    }).slot("content", "Link");
  }

  private static Spec separator() {
    return new Spec("menu-separator", "android.view.Menu setGroupDividerEnabled", (context, states) -> {
      View item = LayoutInflater.from(context).inflate(com.android.internal.R.layout.popup_menu_item_layout, new FrameLayout(context), false);
      View line = item.findViewById(com.android.internal.R.id.group_divider);
      line.setVisibility(View.VISIBLE);
      ViewGroup.LayoutParams place = line.getLayoutParams();
      ((ViewGroup) line.getParent()).removeView(line);
      FrameLayout room = new FrameLayout(context);
      room.addView(line, new FrameLayout.LayoutParams((ViewGroup.MarginLayoutParams) place));
      return room;
    }).given(196, null);
  }

  /** The bar of a view that scrolls, at the start of what it shows, before it fades. */
  private static Spec scroll(boolean across) {
    Spec spec = new Spec("scrollbar", across ? "android.widget.HorizontalScrollView" : "android.widget.ScrollView", (context, states) -> {
      FrameLayout view = across ? new HorizontalScrollView(context) : new ScrollView(context);
      view.addView(across ? block(context, LONG, 40) : block(context, 40, LONG));
      view.setScrollbarFadingEnabled(false);
      // The page lets shadows pass; a page of an application cuts what scrolls out of view.
      int size = Case.pixels(context, PAGE);
      view.setClipBounds(new Rect(0, 0, size, size));
      return view;
    }).number("extent", (double) PAGE / LONG).number("value", 0).given(PAGE, PAGE);
    return across ? spec.variant("horizontal").slot("content", Piece.icon(LONG, 40)) : spec.slot("content", Piece.icon(40, LONG));
  }

  private static Spec gallery() {
    return new Spec("carousel", "android.widget.Gallery", (context, states) -> {
      Gallery view = new Gallery(context);
      view.setAdapter(new BaseAdapter() {
        @Override
        public int getCount() {
          return 3;
        }

        @Override
        public Object getItem(int at) {
          return at;
        }

        @Override
        public long getItemId(int at) {
          return at;
        }

        @Override
        public View getView(int at, View old, ViewGroup parent) {
          View card = block(context, CARD, CARD);
          card.setLayoutParams(new Gallery.LayoutParams(Case.pixels(context, CARD), Case.pixels(context, CARD)));
          return card;
        }
      });
      view.setSelection(1);
      return view;
    }).slot("content", Piece.icon(CARD), Piece.icon(CARD), Piece.icon(CARD)).number("index", 1).given(LONG, null);
  }

  static List<Spec> all() {
    return Stream.of(avatar(), badge(), popover(false), popover(true), toast(false), toast(true), link(), separator(), scroll(false), scroll(true), gallery()).toList();
  }
}
