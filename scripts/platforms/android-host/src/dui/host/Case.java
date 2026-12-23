package dui.host;

import android.content.Context;
import android.graphics.Color;
import android.graphics.drawable.Drawable;
import android.view.View;
import android.view.ViewGroup;
import android.view.ViewGroup.LayoutParams;
import android.widget.FrameLayout;
import com.android.ide.common.rendering.api.RecyclableImage;
import com.android.ide.common.rendering.api.RenderSession;
import java.io.File;
import java.util.List;
import java.util.Map;
import java.util.Set;
import javax.imageio.ImageIO;

/** One view in one set of states, drawn on the open page of a theme. */
final class Case {
  /** The window around the view in each picture, in dp. */
  static final int MARGIN = 8;
  private static final String TWICE = "@2x.png";
  final Spec spec;
  final List<String> states;

  Case(Spec spec, List<String> states) {
    this.spec = spec;
    this.states = states;
  }

  String id() {
    return spec.id(states);
  }

  static int pixels(Context context, int dp) {
    return Math.round(dp * context.getResources().getDisplayMetrics().density);
  }

  /** Draws the case into a picture and answers what its view says. */
  Facts draw(RenderSession session, Clock clock, File picture) throws Exception {
    FrameLayout page = (FrameLayout) session.getRootViews().get(0).getViewObject();
    View[] made = new View[1];
    session.execute(() -> {
      made[0] = place(page);
      layOut(page);
    });
    clock.frame();
    if (!spec.starting) move(session, clock, page, made[0]);
    Facts[] facts = new Facts[1];
    session.execute(() -> facts[0] = new Facts(made[0]));
    write(session, made[0], picture);
    if (picture.getName().endsWith(TWICE)) drawOnGrounds(session, page, made[0], picture);
    return facts[0];
  }

  /** Lets the view come to the moment that the case shows. */
  private void move(RenderSession session, Clock clock, View page, View view) {
    session.execute(() -> {
      touched(view).setPressed(states.contains("pressed"));
      layOut(page);
    });
    clock.frame();
    if (states.contains("indeterminate")) clock.midway();
    else if (states.contains("pressed")) clock.hold();
    else {
      clock.settle();
      // What the focus started then only began to move.
      if (states.contains("focused")) clock.settle();
      if (spec.followed) {
        // A movement counts its time from its first frame.
        clock.frame();
        clock.settle();
        // The second movement need not ask for a new picture.
        session.execute(view::invalidate);
        clock.frame();
      }
    }
  }

  private static void write(RenderSession session, View view, File picture) throws Exception {
    int margin = pixels(view.getContext(), MARGIN);
    try (RecyclableImage image = session.getRecyclableImage()) {
      ImageIO.write(image.getCopy(0, 0, view.getWidth() + 2 * margin, view.getHeight() + 2 * margin), "png", picture);
    }
  }

  /** Draws the same moment over black and over white, which gives the opacity of each paint. */
  private static void drawOnGrounds(RenderSession session, View page, View view, File picture) throws Exception {
    Drawable window = page.getBackground();
    for (Map.Entry<String, Integer> ground : Map.of("black", Color.BLACK, "white", Color.WHITE).entrySet()) {
      session.execute(() -> page.setBackgroundColor(ground.getValue()));
      Studio.require(session.render(true));
      write(session, view, new File(picture.getParentFile(), picture.getName().replace(TWICE, "-on-" + ground.getKey() + TWICE)));
    }
    session.execute(() -> page.setBackground(window));
  }

  private View place(FrameLayout page) {
    Context context = page.getContext();
    page.removeAllViews();
    View view = spec.build.in(context, Set.copyOf(states));
    LayoutParams asked = view.getLayoutParams();
    FrameLayout.LayoutParams params = new FrameLayout.LayoutParams(
        spec.width == null ? LayoutParams.WRAP_CONTENT : pixels(context, spec.width),
        spec.height != null ? pixels(context, spec.height) : asked == null ? LayoutParams.WRAP_CONTENT : asked.height);
    int margin = pixels(context, MARGIN);
    params.setMargins(margin, margin, margin, margin);
    page.addView(view, params);
    if (states.contains("disabled")) disable(view);
    View touched = touched(view);
    // A group gives the focus to the view inside it that takes it.
    if (states.contains("focused") && !touched.requestFocus()) {
      touched.setFocusableInTouchMode(true);
      touched.requestFocus();
    }
    view.setSelected(states.contains("selected"));
    touched.setHovered(states.contains("hovered"));
    return view;
  }

  private View touched(View view) {
    return spec.touched == null ? view : view.findViewById(spec.touched);
  }

  /** The bridge lays a page out once; its content changes with every case. */
  private static void layOut(View page) {
    page.measure(View.MeasureSpec.makeMeasureSpec(page.getWidth(), View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(page.getHeight(), View.MeasureSpec.EXACTLY));
    page.layout(page.getLeft(), page.getTop(), page.getRight(), page.getBottom());
  }

  private static void disable(View view) {
    view.setEnabled(false);
    if (view instanceof ViewGroup group) for (int at = 0; at < group.getChildCount(); at++) disable(group.getChildAt(at));
  }
}
