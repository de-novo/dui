package dui.host;

import com.android.ide.common.rendering.api.AttrResourceValue;
import com.android.ide.common.rendering.api.DensityBasedResourceValueImpl;
import com.android.ide.common.rendering.api.ResourceNamespace;
import com.android.ide.common.rendering.api.ResourceReference;
import com.android.ide.common.rendering.api.ResourceValue;
import com.android.ide.common.rendering.api.ResourceValueImpl;
import com.android.ide.common.rendering.api.StyleItemResourceValue;
import com.android.ide.common.rendering.api.StyleResourceValue;
import com.android.ide.common.resources.ResourceResolver;
import com.android.ide.common.resources.ResourceValueMap;
import com.android.resources.Density;
import com.android.resources.ResourceType;
import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.util.Arrays;
import java.util.Collection;
import java.util.Comparator;
import java.util.EnumMap;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** The resources of the framework, or of an application's libraries, for one screen. */
final class Resources {
  private static final Pattern NAMED = Pattern.compile("\"@\\+id/(\\w+)\"");

  private final ResourceNamespace space;
  private final Map<ResourceType, ResourceValueMap> values = new EnumMap<>(ResourceType.class);

  /** A folder that fits the screen, with its rank among those of its type. */
  private record Fitting(File file, Folder folder, int[] rank) {}

  Resources(ResourceNamespace space, List<File> roots, Screen screen) throws Exception {
    this.space = space;
    // The best folder is read last, so that its values replace those of the others.
    List<Fitting> folders = roots.stream()
        .flatMap(root -> Arrays.stream(Objects.requireNonNull(root.listFiles(File::isDirectory))))
        .map(file -> new Fitting(file, Folder.of(file.getName()), Folder.of(file.getName()).rank(screen)))
        .filter(one -> one.rank() != null)
        .sorted(Comparator.comparing(Fitting::rank, Arrays::compare).thenComparing(Fitting::file))
        .toList();
    Values reader = new Values(space, this::add);
    for (Fitting one : folders) {
      File[] files = one.file().listFiles((dir, name) -> !name.startsWith("."));
      Arrays.sort(Objects.requireNonNull(files));
      if (one.folder().type().equals("values")) for (File file : files) reader.read(file);
      else for (File file : files) addFile(one.folder(), file);
    }
  }

  private void add(ResourceValue value) {
    values.computeIfAbsent(value.getResourceType(), type -> ResourceValueMap.create()).put(value);
  }

  /** The build tools make a resource of each name that a layout gives a view. */
  private void addNames(File layout) throws IOException {
    Matcher names = NAMED.matcher(Files.readString(layout.toPath()));
    while (names.find()) add(new ResourceValueImpl(space, ResourceType.ID, names.group(1), null));
  }

  private void addFile(Folder folder, File file) throws IOException {
    ResourceType type = ResourceType.fromFolderName(folder.type());
    if (type == null) return;
    if (type == ResourceType.LAYOUT) addNames(file);
    String name = file.getName().substring(0, file.getName().indexOf('.'));
    Density density = folder.density();
    add(type == ResourceType.XML ? new Markings(space, name, file.getPath()) : density == null
        ? new ResourceValueImpl(space, type, name, file.getPath())
        : new DensityBasedResourceValueImpl(space, type, name, file.getPath(), density, null));
  }

  /**
   * A file of markup. An attribute that takes a style takes one of these too, such as the shapes
   * of each state; a device then finds no attributes in it, and the bridge asks for a style.
   */
  private static final class Markings extends ResourceValueImpl implements StyleResourceValue {
    Markings(ResourceNamespace space, String name, String path) {
      super(space, ResourceType.XML, name, path);
    }

    @Override
    public String getParentStyleName() {
      return null;
    }

    @Override
    public StyleItemResourceValue getItem(ResourceNamespace space, String name) {
      return null;
    }

    @Override
    public StyleItemResourceValue getItem(ResourceReference attribute) {
      return null;
    }

    @Override
    public Collection<StyleItemResourceValue> getDefinedItems() {
      return List.of();
    }
  }

  /** The numbers behind the words of each attribute, as the bridge asks for them at its start. */
  Map<String, Map<String, Integer>> attributeWords() {
    Map<String, Map<String, Integer>> words = new HashMap<>();
    for (ResourceValue one : values.get(ResourceType.ATTR).values()) {
      Map<String, Integer> named = ((AttrResourceValue) one).getAttributeValues();
      if (named != null && !named.isEmpty()) words.put(one.getName(), named);
    }
    return words;
  }

  /** Every resource by its type and its name. */
  Map<ResourceType, ResourceValueMap> values() {
    return values;
  }

  private boolean has(String theme) {
    ResourceValueMap styles = values.get(ResourceType.STYLE);
    return styles != null && styles.containsKey(theme);
  }

  /** The resources of these places seen through a theme, which one of them defines. */
  static ResourceResolver under(String theme, Resources... places) {
    Map<ResourceNamespace, Map<ResourceType, ResourceValueMap>> all = new HashMap<>();
    for (Resources one : places) all.put(one.space, one.values);
    Resources owner = Arrays.stream(places).filter(one -> one.has(theme)).findFirst().orElseThrow();
    return ResourceResolver.create(all, ResourceReference.style(owner.space, theme));
  }
}
