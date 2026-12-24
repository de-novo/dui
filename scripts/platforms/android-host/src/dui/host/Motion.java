package dui.host;

import com.android.ide.common.rendering.api.RenderSession;
import java.io.File;
import java.nio.file.Files;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.function.Function;

/**
 * Lets the framework's own movements run on a clock that the host moves, and writes where things
 * are at each time. Arguments: the folder with layoutlib's runtime and resources, and the file.
 */
public final class Motion {
  private static final List<Function<Stage, List<Take>>> THEMES = List.of(TextTakes::all, TransitionTakes::all, ResourceTakes::all, MarkTakes::all, PictureTakes::all, WindowTakes::all, ContentTransitionTakes::all, LayoutAnimationTakes::all, SceneTakes::all, PopupTakes::all, VectorTakes::all);

  private Motion() {}

  public static void main(String[] arguments) throws Exception {
    Locale.setDefault(Locale.US);
    Studio studio = new Studio(new File(arguments[0]), null);
    Map<String, Object> takes = new LinkedHashMap<>();
    RenderSession session = studio.open("Theme.DeviceDefault.Light.NoActionBar", new Screen(false, 2));
    Stage stage = new Stage(session, new Clock(session));
    for (Function<Stage, List<Take>> theme : THEMES) for (Take take : theme.apply(stage)) takes.put(take.name(), take.described());
    session.dispose();
    Files.writeString(new File(arguments[1]).toPath(), Json.write(Map.of("release", studio.release.getProperty("ro.build.version.release"), "takes", takes)));
    studio.log.errors.forEach(System.err::println);
    System.exit(studio.log.errors.isEmpty() ? 0 : 1);
  }
}
