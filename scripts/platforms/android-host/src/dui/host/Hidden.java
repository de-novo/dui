package dui.host;

import java.lang.reflect.Field;

/** Reads a field that a class keeps to itself, where it answers nothing in public. */
final class Hidden {
  private Hidden() {}

  /** The field `name` of the object or of what it extends, or null when there is none. */
  static Object read(Object from, String name) {
    for (Class<?> type = from.getClass(); type != null; type = type.getSuperclass()) {
      try {
        Field field = type.getDeclaredField(name);
        field.setAccessible(true);
        return field.get(from);
      } catch (NoSuchFieldException absent) {
        continue;
      } catch (IllegalAccessException closed) {
        throw new IllegalStateException(closed);
      }
    }
    return null;
  }
}
