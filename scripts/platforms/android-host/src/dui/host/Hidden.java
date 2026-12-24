package dui.host;

import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.concurrent.atomic.AtomicReference;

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

  /** Whether the libraries of this run have a class. */
  static boolean has(String type) {
    try {
      Class.forName(type, false, Hidden.class.getClassLoader());
      return true;
    } catch (ClassNotFoundException absent) {
      return false;
    }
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

  /** Sets the clock that a package of the library reads the day from. */
  static void fixClock(String place, long instant) {
    try {
      Class<?> clock = Class.forName(place + ".TimeSource");
      Method fixed = clock.getDeclaredMethod("fixed", long.class);
      fixed.setAccessible(true);
      Field current = Class.forName(place + ".UtcDates").getDeclaredField("timeSourceRef");
      current.setAccessible(true);
      setIn((AtomicReference<?>) current.get(null), fixed.invoke(null, instant));
    } catch (ReflectiveOperationException error) {
      throw new IllegalStateException(error);
    }
  }

  @SuppressWarnings("unchecked")
  private static void setIn(AtomicReference<?> reference, Object value) {
    ((AtomicReference<Object>) reference).set(value);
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

  /** What the method `name` that the object's class keeps to itself answers to `given`. */
  static Object answer(Object on, String name, Object... given) {
    for (Class<?> type = on.getClass(); type != null; type = type.getSuperclass()) {
      for (Method method : type.getDeclaredMethods()) {
        if (!method.getName().equals(name) || method.getParameterCount() != given.length) continue;
        try {
          method.setAccessible(true);
          return method.invoke(on, given);
        } catch (ReflectiveOperationException error) {
          throw new IllegalStateException(error);
        }
      }
    }
    throw new IllegalStateException("No method " + name);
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
