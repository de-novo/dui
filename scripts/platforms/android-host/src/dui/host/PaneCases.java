package dui.host;

import android.view.ContextThemeWrapper;
import android.widget.TextView;
import android.widget.Toolbar;
import java.util.List;
import java.util.stream.Stream;

/** Bars and what opens over a page. */
final class PaneCases {
  private static final int WIDTH = 360;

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

  private static Spec inflated(String kind, String name, int layout, String text) {
    return new Spec(kind, "@android:layout/" + name, (context, states) -> {
      android.view.View view = android.view.LayoutInflater.from(new ContextThemeWrapper(context, 0)).inflate(layout, null);
      ((TextView) view.findViewById(android.R.id.message)).setText(text);
      return view;
    }).text("string", text);
  }

  static List<Spec> all() {
    return Stream.of(
        toolbar(null),
        toolbar("Subtitle"),
        inflated("toast", "transient_notification", com.android.internal.R.layout.transient_notification, "Saved"),
        inflated("tooltip", "tooltip", com.android.internal.R.layout.tooltip, "Tooltip"))
        .toList();
  }
}
