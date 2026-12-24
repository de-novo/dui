package dui.host;

import static com.android.ide.common.rendering.api.ResourceNamespace.RES_AUTO;

import android.content.Context;
import android.view.LayoutInflater;
import android.view.View;
import android.widget.FrameLayout;
import com.android.layoutlib.bridge.android.BridgeContext;
import com.android.layoutlib.bridge.android.BridgeXmlBlockParser;
import java.io.File;
import java.io.FileReader;
import java.io.Reader;
import java.io.StringReader;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.List;
import java.util.Objects;
import org.kxml2.io.KXmlParser;
import org.xmlpull.v1.XmlPullParser;

/**
 * The layouts of an application, each a case of its own: {@code NAME.xml}, or
 * {@code NAME__STATE.xml} for one that is drawn in a state.
 */
final class LayoutCases {
  private static final String STATE = "__";

  private LayoutCases() {}

  static List<Spec> of(File res) {
    File[] layouts = Objects.requireNonNull(new File(res, "layout").listFiles((folder, name) -> name.endsWith(".xml")));
    return Arrays.stream(layouts).sorted().map(LayoutCases::spec).toList();
  }

  private static Spec spec(File layout) {
    String[] name = layout.getName().replace(".xml", "").split(STATE);
    return new Spec("layout", layout.getName(), (context, states) -> inflate(context, layout))
        .variant(name[0])
        .states(name.length > 1 ? name[1] : "");
  }

  /** The layout in a room that is as large as the layout asks to be. */
  private static View inflate(Context context, File layout) {
    try (FileReader input = new FileReader(layout, StandardCharsets.UTF_8)) {
      return inflate(context, input);
    } catch (Exception error) {
      throw new IllegalStateException(layout.getName(), error);
    }
  }

  /** The one view of a layout, for what only an attribute sets. */
  static View view(Context context, String layout) {
    try {
      FrameLayout room = inflate(context, new StringReader(layout));
      View view = room.getChildAt(0);
      room.removeView(view);
      return view;
    } catch (Exception error) {
      throw new IllegalStateException(layout, error);
    }
  }

  private static FrameLayout inflate(Context context, Reader layout) throws Exception {
    FrameLayout room = new FrameLayout(context);
    KXmlParser parser = new KXmlParser();
    parser.setFeature(XmlPullParser.FEATURE_PROCESS_NAMESPACES, true);
    parser.setInput(layout);
    LayoutInflater.from(context).inflate(new BridgeXmlBlockParser(parser, (BridgeContext) context, RES_AUTO), room, true);
    return room;
  }
}
