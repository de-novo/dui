package dui.host;

import com.android.ide.common.rendering.api.ActionBarCallback;
import com.android.ide.common.rendering.api.AdapterBinding;
import com.android.ide.common.rendering.api.ILayoutPullParser;
import com.android.ide.common.rendering.api.LayoutlibCallback;
import com.android.ide.common.rendering.api.ResourceReference;
import com.android.ide.common.rendering.api.ResourceValue;
import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.util.HashMap;
import java.util.Map;
import org.kxml2.io.KXmlParser;
import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlPullParserException;

/** What layoutlib asks of the application: its classes are the host's, its resources those of a library. */
final class Callback extends LayoutlibCallback {
  /** Beyond the types that a library's own resources have. */
  private static final int FIRST = 0x7f700001;
  private final Map<ResourceReference, Integer> ids = new HashMap<>();
  private final Map<Integer, ResourceReference> references = new HashMap<>();

  Callback(Map<ResourceReference, Integer> numbers) {
    ids.putAll(numbers);
    numbers.forEach((name, number) -> references.put(number, name));
  }

  @Override
  public Object loadView(String name, Class[] signature, Object[] arguments) throws Exception {
    // The bridge fills every list with rows of its own and names the abstract class for them.
    Class<?> type = Class.forName(name.endsWith("RecyclerView$Adapter") ? "dui.host.NoRows" : name);
    return type.getConstructor(signature).newInstance(arguments);
  }

  /** The framework's drawables may be classes of its own. */
  @Override
  public Class<?> findClass(String name) throws ClassNotFoundException {
    return Class.forName(name);
  }

  @Override
  public ResourceReference resolveResourceId(int id) {
    return references.get(id);
  }

  @Override
  public int getOrGenerateResourceId(ResourceReference resource) {
    return ids.computeIfAbsent(resource, one -> {
      int id = FIRST + ids.size();
      references.put(id, one);
      return id;
    });
  }

  @Override
  public ILayoutPullParser getParser(ResourceValue layout) {
    return null;
  }

  @Override
  public AdapterBinding getAdapterBinding(Object view, Map<String, String> attributes) {
    return null;
  }

  @Override
  public ActionBarCallback getActionBarCallback() {
    return new ActionBarCallback();
  }

  @Override
  public XmlPullParser createXmlParserForPsiFile(String file) {
    return createXmlParserForFile(file);
  }

  /** Null for a value that is no file: a library asks for the file of a color to find out whether it is one. */
  @Override
  public XmlPullParser createXmlParserForFile(String file) {
    if (!new File(file).isFile()) return null;
    try {
      XmlPullParser parser = createXmlParser();
      parser.setInput(new FileInputStream(file), "UTF-8");
      return parser;
    } catch (IOException | XmlPullParserException error) {
      throw new IllegalStateException(file, error);
    }
  }

  @Override
  public XmlPullParser createXmlParser() {
    KXmlParser parser = new KXmlParser();
    try {
      parser.setFeature(XmlPullParser.FEATURE_PROCESS_NAMESPACES, true);
    } catch (XmlPullParserException error) {
      throw new IllegalStateException(error);
    }
    return parser;
  }
}
