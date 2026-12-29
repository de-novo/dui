package dui.host;

import android.view.View;
import com.android.ide.common.rendering.api.HardwareConfig;
import com.android.ide.common.rendering.api.RenderSession;
import com.android.ide.common.rendering.api.ResourceNamespace;
import com.android.ide.common.rendering.api.Result;
import com.android.ide.common.rendering.api.SessionParams;
import com.android.layoutlib.bridge.Bridge;
import com.android.resources.ScreenOrientation;
import com.android.resources.ScreenRound;
import com.android.resources.ScreenSize;
import java.io.File;
import java.io.FileReader;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Properties;

/** Starts layoutlib on an unpacked layoutlib-runtime and layoutlib-resources, and opens pages. */
final class Studio {
  private static final int API = 37;
  private static final int BASELINE_DPI = 160;
  private static final String SPRINGS = "androidx.dynamicanimation.animation.AnimationHandler";
  final Log log = new Log();
  final Properties release = new Properties();
  private final Bridge bridge = new Bridge();
  private final File root;
  private final Map<Screen, Resources> resources = new HashMap<>();
  private final Library library;

  /** @param library what the application adds to the framework, or null */
  Studio(File root, Library library) throws Exception {
    this.root = root;
    this.library = library;
    try (FileReader reader = new FileReader(new File(root, "build.prop"))) {
      release.load(reader);
    }
    Map<String, String> properties = new HashMap<>();
    release.forEach((name, value) -> properties.put(name.toString(), value.toString()));
    File data = new File(root, "data");
    String machine = System.getProperty("os.name").startsWith("Mac") ? "mac-arm" : "linux";
    boolean started = bridge.init(
        properties,
        new File(data, "fonts"),
        new File(data, machine + "/lib64").getPath(),
        new File(data, "icu/icudt78l.dat").getPath(),
        new File(data, "hyphen-data").getPath(),
        new String[] {new File(data, "keyboards/Generic.kcm").getPath()},
        resources(new Screen(false, 1)).attributeWords(),
        log);
    if (!started) throw new IllegalStateException("layoutlib did not start: " + log.errors);
  }

  private Resources resources(Screen screen) throws Exception {
    Resources known = resources.get(screen);
    if (known == null) resources.put(screen, known = new Resources(ResourceNamespace.ANDROID, List.of(new File(root, "res")), screen));
    return known;
  }

  /** An empty page of a theme that fills the screen; it holds the bridge until it is disposed. */
  RenderSession open(String theme, Screen screen) throws Exception {
    return open(theme, screen, Folder.WIDTH, Folder.HEIGHT);
  }

  RenderSession open(String theme, Screen screen, int width, int height) throws Exception {
    int scale = screen.scale();
    float dpi = BASELINE_DPI * scale;
    HardwareConfig hardware = new HardwareConfig(width * scale, height * scale, screen.density(), dpi, dpi, ScreenSize.NORMAL, width > height ? ScreenOrientation.LANDSCAPE : ScreenOrientation.PORTRAIT, ScreenRound.NOTROUND, false);
    SessionParams params = new SessionParams(new Layout(), SessionParams.RenderingMode.NORMAL, this, hardware, library == null ? Resources.under(theme, resources(screen)) : Resources.under(theme, resources(screen), library.resources(screen)), new Callback(library == null ? Map.of() : library.numbers()), API, API, log);
    params.setAssetRepository(new Assets());
    params.setForceNoDecor();
    // Every new application says so in its manifest. Otherwise a left padding wins over a start one.
    params.setRtlSupport(true);
    params.setLocale("en-US");
    params.setUiMode(0x01 | (screen.dark() ? 0x20 : 0x10));
    RenderSession session = bridge.createSession(params);
    // The springs of the libraries would wait for the frames of the first page.
    if (library != null && library.compiled() && Hidden.has(SPRINGS)) Hidden.forget(SPRINGS, "sAnimatorHandler");
    require(session.getResult());
    session.execute(() -> accelerate((View) session.getRootViews().get(0).getViewObject()));
    return session;
  }

  /**
   * The window of a device draws with its graphics processor, and views ask for that: a TextView
   * narrows a line that is slightly too wide only where it is not so.
   */
  private static void accelerate(View page) {
    Hidden.write(Hidden.read(page, "mAttachInfo"), "mHardwareAccelerated", true);
    if (!page.isHardwareAccelerated()) throw new IllegalStateException("the page is not hardware accelerated");
  }

  static void require(Result result) {
    if (!result.isSuccess()) throw new IllegalStateException(result.getStatus() + ": " + result.getErrorMessage(), result.getException());
  }
}
