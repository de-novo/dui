package dui.host;

import com.android.ide.common.rendering.api.ILayoutPullParser;
import com.android.ide.common.rendering.api.ResourceNamespace;
import java.io.StringReader;
import org.kxml2.io.KXmlParser;
import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlPullParserException;

/** The empty page the cases stand on, as the layout file of an application. */
final class Layout extends KXmlParser implements ILayoutPullParser {
  private static final String PAGE = "<FrameLayout xmlns:android=\"http://schemas.android.com/apk/res/android\" "
      + "android:layout_width=\"match_parent\" android:layout_height=\"match_parent\" android:clipChildren=\"false\" android:clipToPadding=\"false\"/>";

  Layout() throws XmlPullParserException {
    setFeature(XmlPullParser.FEATURE_PROCESS_NAMESPACES, true);
    setInput(new StringReader(PAGE));
  }

  @Override
  public Object getViewCookie() {
    return null;
  }

  @Override
  public ResourceNamespace getLayoutNamespace() {
    return ResourceNamespace.RES_AUTO;
  }
}
