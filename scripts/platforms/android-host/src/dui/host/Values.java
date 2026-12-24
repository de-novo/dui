package dui.host;

import com.android.ide.common.rendering.api.ArrayResourceValueImpl;
import com.android.ide.common.rendering.api.AttrResourceValueImpl;
import com.android.ide.common.rendering.api.AttributeFormat;
import com.android.ide.common.rendering.api.PluralsResourceValueImpl;
import com.android.ide.common.rendering.api.ResourceNamespace;
import com.android.ide.common.rendering.api.ResourceValue;
import com.android.ide.common.rendering.api.ResourceValueImpl;
import com.android.ide.common.rendering.api.StyleItemResourceValueImpl;
import com.android.ide.common.rendering.api.StyleResourceValueImpl;
import com.android.ide.common.rendering.api.TextResourceValueImpl;
import com.android.resources.ResourceType;
import java.io.File;
import java.util.ArrayList;
import java.util.List;
import java.util.function.Consumer;
import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.Element;
import org.w3c.dom.Node;

/** Reads the resources that one file of a {@code values} folder defines. */
final class Values {
  private static final String SCHEMA = "http://schemas.android.com/apk/res/android";
  private final ResourceNamespace space;
  private final Consumer<ResourceValue> found;

  Values(ResourceNamespace space, Consumer<ResourceValue> found) {
    this.space = space;
    this.found = found;
  }

  void read(File file) throws Exception {
    DocumentBuilderFactory factory = DocumentBuilderFactory.newInstance();
    factory.setNamespaceAware(true);
    factory.setCoalescing(true);
    for (Element one : elements(factory.newDocumentBuilder().parse(file).getDocumentElement())) define(one);
  }

  /** The child elements, without those behind a feature flag the release does not set. */
  private static List<Element> elements(Element parent) {
    List<Element> found = new ArrayList<>();
    for (Node child = parent.getFirstChild(); child != null; child = child.getNextSibling()) {
      if (!(child instanceof Element one)) continue;
      String flag = one.getAttributeNS(SCHEMA, "featureFlag");
      if (flag.isEmpty() || flag.startsWith("!")) found.add(one);
    }
    return found;
  }

  private void define(Element one) {
    String name = one.getAttribute("name");
    switch (one.getTagName()) {
      case "style" -> style(one, name);
      case "attr" -> attribute(one, name);
      case "declare-styleable" -> elements(one).stream().filter(child -> child.getTagName().equals("attr")).forEach(child -> attribute(child, child.getAttribute("name")));
      case "array", "string-array", "integer-array" -> array(one, name);
      case "plurals" -> plurals(one, name);
      case "string" -> found.accept(new TextResourceValueImpl(space, name, text(one), text(one), null));
      case "item" -> simple(one.getAttribute("type"), name, one);
      default -> simple(one.getTagName(), name, one);
    }
  }

  private void simple(String type, String name, Element one) {
    ResourceType known = ResourceType.fromXmlTagName(type);
    if (known == null) known = ResourceType.fromClassName(type);
    if (known == null || name.isEmpty() || known == ResourceType.PUBLIC) return;
    found.accept(new ResourceValueImpl(space, known, name, one.getTextContent().trim()));
  }

  /** A style's parent is the one it names, or the part of its own name before the last dot. */
  private void style(Element one, String name) {
    int dot = name.lastIndexOf('.');
    String parent = one.hasAttribute("parent") ? one.getAttribute("parent") : dot < 0 ? null : name.substring(0, dot);
    StyleResourceValueImpl style = new StyleResourceValueImpl(space, name, parent, null);
    for (Element item : elements(one)) style.addItem(new StyleItemResourceValueImpl(space, item.getAttribute("name"), text(item), null));
    found.accept(style);
  }

  private void attribute(Element one, String name) {
    List<Element> values = elements(one);
    if (name.startsWith("android:") || !one.hasAttribute("format") && values.isEmpty()) return;
    AttrResourceValueImpl attribute = new AttrResourceValueImpl(space, name, null);
    List<AttributeFormat> formats = new ArrayList<>(AttributeFormat.parse(one.getAttribute("format")));
    for (Element value : values) {
      attribute.addValue(value.getAttribute("name"), Long.decode(value.getAttribute("value")).intValue(), null);
      formats.add(value.getTagName().equals("flag") ? AttributeFormat.FLAGS : AttributeFormat.ENUM);
    }
    attribute.setFormats(formats);
    found.accept(attribute);
  }

  private void array(Element one, String name) {
    ArrayResourceValueImpl array = new ArrayResourceValueImpl(space, name, null);
    elements(one).forEach(item -> array.addElement(text(item)));
    found.accept(array);
  }

  private void plurals(Element one, String name) {
    PluralsResourceValueImpl plurals = new PluralsResourceValueImpl(space, name, null, null);
    elements(one).forEach(item -> plurals.addPlural(item.getAttribute("quantity"), text(item)));
    found.accept(plurals);
  }

  /** The text of a value as aapt stores it: trimmed, unquoted, with its escapes resolved. */
  private static String text(Element one) {
    String raw = one.getTextContent().trim().replaceAll("\\s+", " ");
    StringBuilder text = new StringBuilder();
    for (int at = 0; at < raw.length(); at++) {
      char next = raw.charAt(at);
      if (next == '"') continue;
      if (next != '\\' || at + 1 == raw.length()) {
        text.append(next);
        continue;
      }
      char escaped = raw.charAt(++at);
      if (escaped == 'u') {
        text.append((char) Integer.parseInt(raw.substring(at + 1, at + 5), 16));
        at += 4;
      } else text.append(escaped == 'n' ? '\n' : escaped == 't' ? '\t' : escaped);
    }
    return text.toString();
  }
}
