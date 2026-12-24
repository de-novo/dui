package dui.host;

import android.view.ContextThemeWrapper;
import android.view.View;
import android.widget.AnalogClock;
import android.widget.TextView;
import android.widget.Toolbar;
import android.widget.ZoomControls;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.time.Instant;
import java.time.ZoneOffset;
import java.util.List;
import java.util.stream.Stream;

/** Bars and what opens over a page. A toast is not here: since Android 11 the system draws it, not the app. */
final class PaneCases {
  private static final int WIDTH = 360;
  private static final int ICON = 24;

  private PaneCases() {}

  private static Spec toolbar(String subtitle) {
    Spec spec = new Spec("navigation-bar", "android.widget.Toolbar", (context, states) -> {
      Toolbar bar = new Toolbar(context);
      bar.setTitle("Title");
      if (subtitle != null) bar.setSubtitle(subtitle);
      return bar;
    }).variant("toolbar").slot("title", "Title").given(WIDTH, null);
    return subtitle == null ? spec : spec.form("subtitle").slot("subtitle", subtitle);
  }

  private static Spec actions() {
    return new Spec("navigation-bar", "android.widget.Toolbar menu", (context, states) -> {
      Toolbar bar = new Toolbar(context);
      bar.setTitle("Title");
      Piece.addActions(context, bar.getMenu(), ICON);
      return bar;
    }).variant("toolbar").form("actions").slot("title", "Title").slot("actions", Piece.actions(ICON)).given(WIDTH, null);
  }

  /** A view of the application stands after the title. */
  private static Spec custom() {
    return new Spec("navigation-bar", "android.widget.Toolbar with a child", (context, states) -> {
      Toolbar bar = new Toolbar(context);
      bar.setTitle("Title");
      View own = new View(context);
      own.setBackgroundColor(Piece.COLOR);
      bar.addView(own, new Toolbar.LayoutParams(Case.pixels(context, 2 * ICON), Case.pixels(context, ICON)));
      return bar;
    }).variant("toolbar").form("content").slot("title", "Title").slot("content", Piece.icon(2 * ICON, ICON)).given(WIDTH, null);
  }

  private static Spec inflated(String kind, String name, int layout, String text) {
    return new Spec(kind, "@android:layout/" + name, (context, states) -> {
      android.view.View view = android.view.LayoutInflater.from(new ContextThemeWrapper(context, 0)).inflate(layout, null);
      ((TextView) view.findViewById(android.R.id.message)).setText(text);
      return view;
    }).text("string", text);
  }

  /** What {@code View.setTooltipText} shows. */
  static Spec tooltip() {
    return inflated("tooltip", "tooltip", com.android.internal.R.layout.tooltip, "Tooltip");
  }

  /** A clock with hands at 9:41. The view takes the system's clock when it comes to a page. */
  private static Spec clock() {
    return new Spec("clock", "android.widget.AnalogClock", (context, states) -> {
      AnalogClock view = new AnalogClock(context);
      view.addOnAttachStateChangeListener(new View.OnAttachStateChangeListener() {
        @Override
        public void onViewAttachedToWindow(View attached) {
          stop(view, java.time.Clock.fixed(Instant.parse("2026-04-15T09:41:00Z"), ZoneOffset.UTC));
        }

        @Override
        public void onViewDetachedFromWindow(View detached) {}
      });
      return view;
    }).number("hour", 9).number("minute", 41).given(200, 200);
  }

  private static void stop(AnalogClock view, java.time.Clock at) {
    try {
      Field field = AnalogClock.class.getDeclaredField("mClock");
      field.setAccessible(true);
      field.set(view, at);
      Method change = AnalogClock.class.getDeclaredMethod("onTimeChanged");
      change.setAccessible(true);
      change.invoke(view);
    } catch (ReflectiveOperationException error) {
      throw new IllegalStateException(error);
    }
  }

  static List<Spec> all() {
    return Stream.of(
        clock(),
        new Spec("zoom-controls", "android.widget.ZoomControls", (context, states) -> new ZoomControls(context)),
        toolbar(null),
        toolbar("Subtitle"),
        actions(),
        custom(),
        tooltip())
        .toList();
  }
}
