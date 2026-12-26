package dui.host;

import android.view.View;
import android.widget.FrameLayout;
import com.android.ide.common.rendering.api.RecyclableImage;
import com.android.ide.common.rendering.api.RenderSession;
import java.io.File;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Locale;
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
    List<Path> files;
    try (var paths = Files.list(res.toPath().resolve("layout"))) {
      files = paths.filter(p -> p.toString().endsWith(".xml")).sorted().toList();
    }
    if (files.isEmpty()) throw new IllegalStateException("missing layouts");
    for (int scale : List.of(1, 2)) {
      draw(studio, files, Path.of(args[2]), 390, 844, scale);
      draw(studio, files, Path.of(args[2]), 1440, 920, scale);
    }
    studio.log.errors.forEach(System.err::println);
    System.exit(studio.log.errors.isEmpty() ? 0 : 1);
  }

  private static void draw(Studio studio, List<Path> files, Path out, int w, int h, int scale) throws Exception {
    Path folder = Files.createDirectories(out.resolve(w + "x" + h).resolve(Integer.toString(scale)));
    RenderSession session = studio.open(Design.DEVICE.light, new Screen(false, scale), w, h);
    try {
      Clock clock = new Clock(session);
      FrameLayout page = (FrameLayout) session.getRootViews().get(0).getViewObject();
      for (Path file : files) {
        String xml = Files.readString(file);
        session.execute(() -> {
          page.removeAllViews();
          View view = LayoutCases.view(page.getContext(), xml);
          FrameLayout.LayoutParams params = (FrameLayout.LayoutParams) view.getLayoutParams();
          params.setMargins(8 * scale, 8 * scale, 8 * scale, 8 * scale);
          page.addView(view, params);
          page.measure(View.MeasureSpec.makeMeasureSpec(w * scale, View.MeasureSpec.EXACTLY),
              View.MeasureSpec.makeMeasureSpec(h * scale, View.MeasureSpec.EXACTLY));
          page.layout(0, 0, w * scale, h * scale);
        });
        clock.frame();
        clock.settle();
        String stem = file.getFileName().toString().replace(".xml", "");
        try (RecyclableImage image = session.getRecyclableImage()) {
          ImageIO.write(image.getCopy(0, 0, w * scale, h * scale), "png", folder.resolve(stem + ".png").toFile());
        }
        session.execute(() -> {
          View child = page.getChildAt(0);
          System.out.printf("%s/%s %d %d %d %d %d %d%n", w + "x" + h + "/" + scale, stem,
              child.getLeft(), child.getTop(), child.getWidth(), child.getHeight(), child.getScrollX(), child.getScrollY());
        });
      }
    } finally {
      session.dispose();
    }
  }
}
