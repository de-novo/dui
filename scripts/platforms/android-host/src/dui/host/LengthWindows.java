package dui.host;

import android.view.View;
import android.view.ViewGroup.LayoutParams;
import android.widget.FrameLayout;
import com.android.ide.common.rendering.api.RecyclableImage;
import com.android.ide.common.rendering.api.RenderSession;
import java.io.File;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Locale;
import java.util.Set;
import java.util.TimeZone;
import javax.imageio.ImageIO;

/** Full-window layoutlib captures of independent original, changed and omitted attributes. */
public final class LengthWindows {
  private LengthWindows() {}

  public static void main(String[] args) throws Exception {
    Locale.setDefault(Locale.US);
    TimeZone.setDefault(TimeZone.getTimeZone("UTC"));
    File res = new File(args[1]);
    Studio studio = new Studio(new File(args[0]), Library.app(res));
    List<Spec> files = args.length == 4 && args[3].equals("--shapes")
        ? ShapeCases.read(new File(args[1], "../shapes.tsv").getPath()) : LayoutCases.of(res);
    if (files.isEmpty()) throw new IllegalStateException("missing layouts");
    boolean metrics = args.length == 4 && args[3].equals("--metrics");
    for (int scale : List.of(1, 2)) {
      draw(studio, files, Path.of(args[2]), 390, 844, scale, metrics ? res.toPath() : null);
      draw(studio, files, Path.of(args[2]), 1440, 920, scale, metrics ? res.toPath() : null);
    }
    studio.log.errors.forEach(System.err::println);
    System.exit(studio.log.errors.isEmpty() ? 0 : 1);
  }

  private static void draw(Studio studio, List<Spec> files, Path out, int w, int h, int scale, Path resources) throws Exception {
    Path folder = Files.createDirectories(out.resolve(w + "x" + h).resolve(Integer.toString(scale)));
    RenderSession session = studio.open(Design.DEVICE.light, new Screen(false, scale), w, h);
    try {
      Clock clock = new Clock(session);
      FrameLayout page = (FrameLayout) session.getRootViews().get(0).getViewObject();
      for (Spec file : files) {
        String stem = file.source.replace(".xml", "");
        if (resources != null && stem.startsWith("invalid_")) {
          session.execute(() -> TextSizes.invalid(page, resources.resolve("layout").resolve(file.source), folder.resolve(stem + ".txt")));
          continue;
        }
        session.execute(() -> {
          page.removeAllViews();
          FrameLayout view = (FrameLayout) file.build.in(page.getContext(), Set.of());
          if (!view.getClipChildren()) throw new IllegalStateException("expected a clipping layout room");
          FrameLayout.LayoutParams params = new FrameLayout.LayoutParams(
              LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT);
          params.setMargins(8 * scale, 8 * scale, 8 * scale, 8 * scale);
          page.addView(view, params);
          page.measure(View.MeasureSpec.makeMeasureSpec(w * scale, View.MeasureSpec.EXACTLY),
              View.MeasureSpec.makeMeasureSpec(h * scale, View.MeasureSpec.EXACTLY));
          page.layout(0, 0, w * scale, h * scale);
        });
        clock.frame();
        clock.frame();
        clock.settle();
        try (RecyclableImage image = session.getRecyclableImage()) {
          ImageIO.write(image.getCopy(0, 0, w * scale, h * scale), "png", folder.resolve(stem + ".png").toFile());
        }
        session.execute(() -> {
          FrameLayout room = (FrameLayout) page.getChildAt(0);
          View child = room.getChildAt(0);
          if (resources != null) TextSizes.record(child, folder.resolve(stem + ".txt"));
          System.out.printf("%s/%s %d %d %d %d %d %d%n", w + "x" + h + "/" + scale, stem,
              room.getLeft() + child.getLeft(), room.getTop() + child.getTop(), child.getWidth(), child.getHeight(), child.getScrollX(), child.getScrollY());
        });
      }
    } finally {
      session.dispose();
    }
  }
}
