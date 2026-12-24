package dui.host;

import android.content.Context;
import android.inputmethodservice.Keyboard;
import android.inputmethodservice.KeyboardView;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.MediaController;
import java.lang.reflect.Proxy;
import java.util.Arrays;
import java.util.List;
import java.util.Map;
import java.util.stream.Stream;

/** Panels of the framework that stand at the end of a page: media buttons and keyboards. */
final class PanelCases {
  private static final int WIDTH = 360;
  private static final int LENGTH = 200_000;
  private static final int POSITION = 80_000;
  private static final String LETTERS = "qwertyuiop";

  private PanelCases() {}

  /** A player that stands still in the middle of what it plays. */
  private static MediaController.MediaPlayerControl player(boolean playing) {
    Map<String, Object> answers = Map.of("getDuration", LENGTH, "getCurrentPosition", POSITION, "getBufferPercentage", 0, "getAudioSessionId", 0, "isPlaying", playing);
    return (MediaController.MediaPlayerControl) Proxy.newProxyInstance(PanelCases.class.getClassLoader(), new Class<?>[] {MediaController.MediaPlayerControl.class}, (proxy, method, arguments) -> {
      if (method.getReturnType() == void.class) return null;
      return answers.getOrDefault(method.getName(), true);
    });
  }

  private static Spec media(boolean playing) {
    return new Spec("media-controls", "android.widget.MediaController", (context, states) -> {
      // The constructor with attributes is the one that opens no window.
      MediaController view = new MediaController(context, null);
      view.setMediaPlayer(player(playing));
      view.setAnchorView(new View(context));
      View.OnClickListener nothing = pressed -> {};
      view.setPrevNextListeners(nothing, nothing);
      update(view);
      return view;
    }).states(playing ? "checked" : "").slot("elapsed", "01:20").slot("total", "03:20").number("value", 0.4).given(WIDTH, null);
  }

  /** What the controller does when it shows itself, but for its window. */
  private static void update(MediaController view) {
    try {
      for (String name : new String[] {"setProgress", "updatePausePlay"}) {
        java.lang.reflect.Method method = MediaController.class.getDeclaredMethod(name);
        method.setAccessible(true);
        method.invoke(view);
      }
    } catch (ReflectiveOperationException error) {
      throw new IllegalStateException(error);
    }
  }

  /** Square keys side by side, ten in a row: the framework's own keyboards leave gaps that an application's need not. */
  private static Keyboard letters(Context context) {
    int template = context.getResources().getIdentifier("password_kbd_popup_template", "xml", "android");
    int size = Case.pixels(context, WIDTH / LETTERS.length());
    Keyboard keyboard = new Keyboard(context, template, LETTERS, LETTERS.length(), 0) {
      @Override
      public int getHeight() {
        return size;
      }

      @Override
      public int getMinWidth() {
        return size * LETTERS.length();
      }
    };
    int at = 0;
    for (Keyboard.Key key : keyboard.getKeys()) {
      key.x = size * at++;
      key.y = 0;
      key.gap = 0;
      key.width = size;
      key.height = size;
    }
    return keyboard;
  }

  private static Spec keyboard() {
    Object[] keys = Arrays.stream(LETTERS.split("")).map(letter -> Piece.control("keyboard-key", "letter", letter)).toArray();
    Map<String, Object> row = Map.of("kind", "keyboard-row", "slots", Map.of("content", List.of(keys)));
    return new Spec("keyboard", "android.inputmethodservice.KeyboardView", (context, states) -> {
      KeyboardView view = new KeyboardView(context, null);
      view.setKeyboard(letters(context));
      view.setPreviewEnabled(false);
      return view;
    }).slot("content", row);
  }

  static List<Spec> all() {
    return Stream.of(media(false), media(true), keyboard()).toList();
  }
}
