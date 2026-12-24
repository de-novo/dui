package dui.host;

import android.view.View;
import com.android.ide.common.rendering.api.RenderSession;
import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.TreeMap;
import java.util.Set;
import java.util.TimeZone;
import java.util.stream.Stream;

/**
 * Draws every case in the device's own theme, light and dark, at 1x and 2x, and writes the
 * pictures and what the views answer to a folder. Arguments: the folder with layoutlib's runtime
 * and resources, the folder to write, {@code i/n} for every n-th case from the i-th on, and
 * optionally the kinds to draw, separated by commas. With {@code dui.library}, the folder of
 * libraries.mjs, it draws the views of Material Components instead, in the theme of {@code dui.design}.
 * With {@code dui.app}, the resources of an application, each of its layouts is a case.
 */
public final class Host {
  private static final String LIBRARY = System.getProperty("dui.library");
  private static final String APP = System.getProperty("dui.app");
  /** The scale whose facts are recorded, first: no device of today has one pixel for a dp. */
  private static final int RECORDED = 2;
  private static final int[] SCALES = {RECORDED, 1};
  private final Studio studio;
  private final File pictures;
  private final Map<String, Map<String, Object>> facts = new LinkedHashMap<>();
  private final Map<String, Object> theme = new LinkedHashMap<>();

  private Host(Studio studio, File pictures) {
    this.studio = studio;
    this.pictures = pictures;
  }

  private static List<Case> cases() throws ReflectiveOperationException {
    return specs().flatMap(spec -> spec.states.stream().map(states -> new Case(spec, states))).toList();
  }

  private static Library library() throws IOException {
    return APP != null ? Library.app(new File(APP)) : LIBRARY != null ? Library.of(new File(LIBRARY)) : null;
  }

  /** The library's cases are compiled only where the library is. */
  private static Stream<Spec> specs() throws ReflectiveOperationException {
    if (APP != null) return LayoutCases.of(new File(APP)).stream();
    if (LIBRARY != null) return ((List<Spec>) Class.forName(System.getProperty("dui.cases", "dui.host.MaterialCases")).getDeclaredMethod("all").invoke(null)).stream();
    return Stream.of(ButtonCases.all(), ChoiceCases.all(), RangeCases.all(), FieldCases.all(), ListCases.all(), PickerCases.all(), PaneCases.all(), WindowCases.all(), DialogCases.all(), ActionCases.all(), SurfaceCases.all(), PanelCases.all())
        .flatMap(List::stream);
  }

  /** Draws the cases on one page, one after the other. */
  private void draw(List<Case> cases, Screen screen) throws Exception {
    RenderSession session = studio.open(screen.dark() ? Design.DRAWN.dark : Design.DRAWN.light, screen);
    Clock clock = new Clock(session);
    View page = (View) session.getRootViews().get(0).getViewObject();
    if (screen.scale() == 1) session.execute(() -> theme.put(screen.scheme(), Theme.read(page.getContext())));
    try {
      for (Case one : cases) {
        Facts found;
        try {
          found = one.draw(session, clock, new File(pictures, one.id() + "-" + screen.scheme() + "@" + screen.scale() + "x.png"));
        } catch (Exception error) {
          throw new IllegalStateException(one.id() + " in " + screen, error);
        }
        if (screen.scale() == RECORDED) record(one, screen, found);
        else compare(one, found);
      }
    } finally {
      session.dispose();
    }
  }

  private void record(Case one, Screen screen, Facts found) {
    Map<String, Object> known = facts.computeIfAbsent(one.id(), id -> describe(one, found));
    Map<String, Object> scenes = (Map<String, Object>) known.computeIfAbsent("scenes", name -> new LinkedHashMap<String, Object>());
    scenes.put(screen.scheme(), Map.of("colors", found.colors));
  }

  /** A size that Android rounds to whole pixels may differ between the scales; that of 1x is noted. */
  private void compare(Case one, Facts found) {
    Map<String, Object> known = facts.get(one.id());
    if (!((Map<String, Object>) known.get("geometry")).get("frame").equals(found.frame())) known.put("frame1x", found.frame());
  }

  private static Map<String, Object> describe(Case one, Facts found) {
    Spec spec = one.spec;
    Map<String, Object> described = new LinkedHashMap<>();
    described.put("kind", spec.kind);
    if (spec.variant != null) described.put("variant", spec.variant);
    if (spec.size != null) described.put("size", spec.size);
    described.put("source", spec.source);
    described.put("states", one.states);
    if (!spec.texts.isEmpty()) described.put("texts", spec.texts);
    if (!spec.numbers.isEmpty()) described.put("numbers", spec.numbers);
    if (!spec.slots.isEmpty()) described.put("slots", spec.slots);
    if (spec.tree != null) described.put("tree", spec.tree);
    Map<String, Object> given = new LinkedHashMap<>();
    if (spec.width != null) given.put("width", spec.width);
    if (spec.top != null) given.put("top", spec.top);
    else if (spec.height != null) given.put("height", spec.height);
    if (!given.isEmpty()) described.put("given", given);
    described.put("geometry", new TreeMap<>(Map.of("frame", found.frame())));
    described.put("parts", new TreeMap<>(Map.of("labels", found.labels, "nodes", found.nodes)));
    return described;
  }

  private Map<String, Object> document() {
    Map<String, Object> system = new LinkedHashMap<>();
    system.put("release", studio.release.getProperty("ro.build.version.release"));
    system.put("sdk", studio.release.getProperty("ro.build.version.sdk_full"));
    system.put("build", studio.release.getProperty("ro.build.id"));
    system.put("scales", List.of(1, 2));
    system.put("screen", Map.of("width", Folder.WIDTH, "height", Folder.HEIGHT));
    return Map.of("system", system, "theme", theme, "cases", facts);
  }

  public static void main(String[] arguments) throws Exception {
    Locale.setDefault(Locale.US);
    TimeZone.setDefault(TimeZone.getTimeZone("UTC"));
    File out = new File(arguments[1]);
    File pictures = new File(out, "pictures");
    Files.createDirectories(pictures.toPath());
    String[] share = arguments[2].split("/");
    Set<String> kinds = arguments.length > 3 ? Set.of(arguments[3].split(",")) : Set.of();
    List<Case> mine = new ArrayList<>();
    int at = 0;
    for (Case one : cases()) {
      if (!kinds.isEmpty() && !kinds.contains(one.spec.kind)) continue;
      if (at++ % Integer.parseInt(share[1]) == Integer.parseInt(share[0])) mine.add(one);
    }
    Studio studio = new Studio(new File(arguments[0]), library());
    Host host = new Host(studio, pictures);
    for (int scale : SCALES) for (boolean dark : new boolean[] {false, true}) host.draw(mine, new Screen(dark, scale));
    Files.writeString(new File(out, "facts-" + share[0] + ".json").toPath(), Json.write(host.document()));
    studio.log.errors.forEach(System.err::println);
    // The bridge keeps threads of its own.
    System.exit(studio.log.errors.isEmpty() ? 0 : 1);
  }
}
