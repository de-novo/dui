package dui.host;

import com.android.ide.common.rendering.api.RenderSession;

/** The time of a page. It runs only when the host says so, so every run draws the same moments. */
final class Clock {
  private static final long START = 1_000_000_000L;
  private static final long FRAME = 16_000_000L;
  /** Half of the 1333 ms that one round of the framework's indicators takes. */
  private static final long MIDWAY = 667_000_000L;
  /** The ripple of a touch covers its view after 450 ms, in frames. */
  private static final int HELD = 28;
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

  /** Runs what waits for a frame `milliseconds` later, without drawing. */
  void forward(int milliseconds) {
    now += milliseconds * 1_000_000L;
    set();
  }

  /** Draws an endless movement half way through its first round, when it shows most of itself. */
  void midway() {
    now += MIDWAY;
    set();
    Studio.require(session.render(true));
  }

  /**
   * Draws a touch whose ripple is complete. The ripple of the framework's own buttons then stays,
   * but in the host the one of a MaterialButton ends by itself, though its button stays pressed.
   */
  void hold() {
    for (int at = 0; at < HELD; at++) frame();
  }

  /** Draws after a time that ends every movement that has an end. */
  void settle() {
    now += 5 * START;
    set();
    Studio.require(session.render(true));
  }
}
