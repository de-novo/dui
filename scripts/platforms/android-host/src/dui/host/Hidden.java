package dui.host;

import java.lang.reflect.Field;
import java.lang.reflect.Method;

/** The fields that a class keeps to itself, where it answers nothing in public. */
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

  /** Lets a class make its object of the thread anew the next time it is asked for it. */
  static void forget(String type, String name) {
    try {
      Field field = Class.forName(type).getDeclaredField(name);
      field.setAccessible(true);
      ((ThreadLocal<?>) field.get(null)).remove();
    } catch (ReflectiveOperationException error) {
      throw new IllegalStateException(error);
    }
  }

  /** Calls the method `name` that the object's own class keeps to itself. */
  static void call(Object on, String name) {
    try {
      Method method = on.getClass().getDeclaredMethod(name);
      method.setAccessible(true);
      method.invoke(on);
    } catch (ReflectiveOperationException error) {
      throw new IllegalStateException(error);
    }
  }

  /** Changes the field `name` that the object's own class has. */
  static void write(Object to, String name, Object value) {
    try {
      Field field = to.getClass().getDeclaredField(name);
      field.setAccessible(true);
      field.set(to, value);
    } catch (ReflectiveOperationException error) {
      throw new IllegalStateException(error);
    }
  }
}
