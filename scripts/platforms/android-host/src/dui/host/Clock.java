package dui.host;

import com.android.ide.common.rendering.api.RenderSession;

/** The time of a page. It runs only when the host says so, so every run draws the same moments. */
final class Clock {
  private static final long START = 1_000_000_000L;
  private static final long FRAME = 16_000_000L;
  private final RenderSession session;
  private long now = START;

  Clock(RenderSession session) {
    this.session = session;
    session.setSystemBootTimeNanos(0);
    set();
  }

  private void set() {
    session.setSystemTimeNanos(now);
    session.setElapsedFrameTimeNanos(now);
    session.executeCallbacks(now);
  }

  /** Draws the next frame. */
  void frame() {
    now += FRAME;
    set();
    Studio.require(session.render(true));
  }

  /** Draws after a time that ends every movement that has an end. */
  void settle() {
    now += 5 * START;
    set();
    Studio.require(session.render(true));
  }
}
