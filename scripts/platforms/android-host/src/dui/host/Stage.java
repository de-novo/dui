package dui.host;

import android.content.Context;
import android.view.View;
import android.widget.FrameLayout;
import com.android.ide.common.rendering.api.RecyclableImage;
import com.android.ide.common.rendering.api.RenderSession;
import java.awt.image.BufferedImage;
import java.util.ArrayList;
import java.util.List;

/** A page on which something moves, one frame after another, and what is read of each frame. */
final class Stage {
  /** Reads what one frame shows, in dp and shares. */
  interface Reading {
    double[] now() throws Exception;
  }

  private static final int FRAME = 10;
  private final RenderSession session;
  private final Clock clock;
  final FrameLayout page;
  final Context context;

  Stage(RenderSession session, Clock clock) {
    this.session = session;
    this.clock = clock;
    page = (FrameLayout) session.getRootViews().get(0).getViewObject();
    context = page.getContext();
  }

  int pixels(double dp) {
    return (int) Math.round(dp * context.getResources().getDisplayMetrics().density);
  }

  double dp(double pixels) {
    return pixels / context.getResources().getDisplayMetrics().density;
  }

  interface Maker<T> {
    T make(Context context) throws Exception;
  }

  /** Makes something while the page is the current one, as the framework asks. */
  <T> T make(Maker<T> maker) {
    List<T> made = new ArrayList<>();
    run(() -> made.add(maker.make(context)));
    return made.get(0);
  }

  /** Puts a new view of a size on the empty page and lets it settle. */
  <T extends View> T show(double width, double height, Maker<T> maker) {
    T view = make(maker);
    run(() -> {
      page.removeAllViews();
      page.addView(view, new FrameLayout.LayoutParams(pixels(width), pixels(height)));
    });
    for (int frame = 0; frame < 3; frame++) step(FRAME);
    return view;
  }

  interface Action {
    void act() throws Exception;
  }

  void run(Action action) {
    session.execute(() -> {
      try {
        action.act();
      } catch (Exception error) {
        throw new IllegalStateException(error);
      }
    });
  }

  /** The next frame, as the window of a device makes it: the clock, the layout, then the drawing. */
  void step(int milliseconds) {
    session.execute(this::layOut);
    clock.forward(milliseconds);
    session.execute(() -> {
      layOut();
      page.getViewTreeObserver().dispatchOnPreDraw();
      layOut();
    });
    Studio.require(session.render(true));
  }

  private void layOut() {
    page.measure(View.MeasureSpec.makeMeasureSpec(page.getWidth(), View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(page.getHeight(), View.MeasureSpec.EXACTLY));
    page.layout(page.getLeft(), page.getTop(), page.getRight(), page.getBottom());
  }

  /** What the last frame shows of a view at the start of the page. */
  BufferedImage picture(View view) throws Exception {
    try (RecyclableImage image = session.getRecyclableImage()) {
      return image.getCopy(0, 0, view.getWidth(), view.getHeight());
    }
  }

  /** Starts a movement and reads it at every frame of `every` milliseconds, up to `until`. */
  List<double[]> record(Action start, int until, int every, Reading reading) {
    return record(start, until, every, every, reading);
  }

  /** The same with more frames than are read: what counts its own frames needs short ones. */
  List<double[]> record(Action start, int until, int every, int frame, Reading reading) {
    List<double[]> frames = new ArrayList<>();
    run(start);
    for (int time = 0; time <= until; time += every) {
      int at = time;
      if (time > 0) for (int part = 0; part < every; part += frame) step(frame);
      run(() -> {
        double[] values = reading.now();
        double[] row = new double[values.length + 1];
        row[0] = at;
        System.arraycopy(values, 0, row, 1, values.length);
        frames.add(row);
      });
    }
    return frames;
  }
}
