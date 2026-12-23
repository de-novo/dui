package dui.host;

import android.content.Context;
import android.content.ContextWrapper;
import android.view.LayoutInflater;
import android.view.View;
import android.widget.FrameLayout;
import com.android.ide.common.rendering.api.ResourceNamespace;
import com.android.layoutlib.bridge.android.BridgeContext;
import com.android.layoutlib.bridge.android.BridgeXmlBlockParser;
import java.io.StringReader;
import org.kxml2.io.KXmlParser;
import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlPullParserException;

/** Makes views from the layout markup that an application writes. */
final class Markup {
  private static final String NAMES = " xmlns:android=\"http://schemas.android.com/apk/res/android\" xmlns:app=\"http://schemas.android.com/apk/res-auto\""
      + " android:layout_width=\"wrap_content\" android:layout_height=\"wrap_content\"";

  private Markup() {}

  private static BridgeContext bridge(Context context) {
    Context at = context;
    while (!(at instanceof BridgeContext)) at = ((ContextWrapper) at).getBaseContext();
    return (BridgeContext) at;
  }

  /** One view: its class, then its attributes as in a layout file, wrapping its content unless they say otherwise. */
  static View view(Context context, String type, String attributes) {
    try {
      KXmlParser parser = new KXmlParser();
      parser.setFeature(XmlPullParser.FEATURE_PROCESS_NAMESPACES, true);
      String size = attributes.contains("layout_width") ? NAMES.replace(" android:layout_width=\"wrap_content\"", "") : NAMES;
      parser.setInput(new StringReader("<" + type + size + " " + attributes + "/>"));
      return LayoutInflater.from(context).inflate(new BridgeXmlBlockParser(parser, bridge(context), ResourceNamespace.RES_AUTO), new FrameLayout(context), false);
    } catch (XmlPullParserException error) {
      throw new IllegalArgumentException(attributes, error);
    }
  }

  /** The case of a view made from markup, which names its class and style. */
  static Spec spec(String kind, String type, String attributes) {
    return new Spec(kind, type + (attributes.isEmpty() ? "" : " " + attributes.strip().replace('"', '\'')), (context, states) -> view(context, type, attributes));
  }

  static String style(String name) {
    return "style=\"@style/" + Design.DRAWN.styles + name + "\"";
  }

  static String text(String text) {
    return " android:text=\"" + text + "\"";
  }
}
