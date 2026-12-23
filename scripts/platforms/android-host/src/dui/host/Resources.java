package dui.host;

import static com.android.ide.common.rendering.api.ResourceNamespace.ANDROID;

import com.android.ide.common.rendering.api.AttrResourceValue;
import com.android.ide.common.rendering.api.DensityBasedResourceValueImpl;
import com.android.ide.common.rendering.api.ResourceReference;
import com.android.ide.common.rendering.api.ResourceValue;
import com.android.ide.common.rendering.api.ResourceValueImpl;
import com.android.ide.common.resources.ResourceResolver;
import com.android.ide.common.resources.ResourceValueMap;
import com.android.resources.Density;
import com.android.resources.ResourceType;
import java.io.File;
import java.util.Arrays;
import java.util.Comparator;
import java.util.EnumMap;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;

/** The framework's resources for one screen, read from the folders of layoutlib-resources. */
final class Resources {
  private final Map<ResourceType, ResourceValueMap> values = new EnumMap<>(ResourceType.class);

  /** A folder that fits the screen, with its rank among those of its type. */
  private record Fitting(File file, Folder folder, int[] rank) {}

  Resources(File root, Screen screen) throws Exception {
    // The best folder is read last, so that its values replace those of the others.
    List<Fitting> folders = Arrays.stream(Objects.requireNonNull(root.listFiles(File::isDirectory)))
        .map(file -> new Fitting(file, Folder.of(file.getName()), Folder.of(file.getName()).rank(screen)))
        .filter(one -> one.rank() != null)
        .sorted(Comparator.comparing(Fitting::rank, Arrays::compare).thenComparing(Fitting::file))
        .toList();
    Values reader = new Values(this::add);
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

  private void addFile(Folder folder, File file) {
    ResourceType type = ResourceType.fromFolderName(folder.type());
    if (type == null) return;
    String name = file.getName().substring(0, file.getName().indexOf('.'));
    Density density = folder.density();
    add(density == null
        ? new ResourceValueImpl(ANDROID, type, name, file.getPath())
        : new DensityBasedResourceValueImpl(ANDROID, type, name, file.getPath(), density, null));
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

  /** The resources seen through a theme. */
  ResourceResolver under(String theme) {
    return ResourceResolver.create(Map.of(ANDROID, values), ResourceReference.style(ANDROID, theme));
  }
}
