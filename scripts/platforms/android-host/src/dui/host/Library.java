package dui.host;

import static com.android.ide.common.rendering.api.ResourceNamespace.RES_AUTO;

import com.android.ide.common.rendering.api.ResourceReference;
import com.android.ide.common.rendering.api.ResourceValue;
import com.android.resources.ResourceType;
import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;

/**
 * The resources of an application's libraries, unpacked and numbered by material.mjs. A class
 * `R` writes a name with underscores; the resource keeps the dots.
 */
final class Library {
  private final List<File> folders;
  private final Map<String, Integer> written = new HashMap<>();
  private final Map<Screen, Resources> resources = new HashMap<>();
  private final Map<ResourceReference, Integer> numbers = new HashMap<>();

  Library(File root) throws IOException {
    folders = Arrays.stream(Objects.requireNonNull(new File(root, "libraries").listFiles()))
        .sorted()
        .map(library -> new File(library, "res"))
        .filter(File::isDirectory)
        .toList();
    for (String line : Files.readAllLines(new File(root, "numbers.txt").toPath())) {
      String[] words = line.split(" ");
      written.put(words[0] + " " + words[1], Integer.parseInt(words[2]));
      ResourceType type = ResourceType.fromClassName(words[0]);
      // An attribute or an id may be used without having been defined.
      if (type == ResourceType.ATTR || type == ResourceType.ID) numbers.put(new ResourceReference(RES_AUTO, type, words[1]), Integer.parseInt(words[2]));
    }
  }

  Resources resources(Screen screen) throws Exception {
    Resources known = resources.get(screen);
    if (known != null) return known;
    Resources read = new Resources(RES_AUTO, folders, screen);
    read.values().forEach((type, values) -> values.values().stream().map(ResourceValue::getName).forEach(name -> {
      Integer number = written.get(type.getName() + " " + name.replaceAll("[.-]", "_"));
      if (number != null) numbers.put(new ResourceReference(RES_AUTO, type, name), number);
    }));
    resources.put(screen, read);
    return read;
  }

  Map<ResourceReference, Integer> numbers() {
    return numbers;
  }
}
