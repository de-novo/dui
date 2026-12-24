package dui.host;

import com.android.ide.common.rendering.api.ILayoutLog;
import java.util.LinkedHashSet;
import java.util.Set;

/** Collects what layoutlib complains about, each message once. */
final class Log implements ILayoutLog {
  final Set<String> errors = new LinkedHashSet<>();
  final Set<String> warnings = new LinkedHashSet<>();

  @Override
  public void warning(String tag, String message, Object cookie, Object data) {
    warnings.add(tag + ": " + message);
  }

  @Override
  public void fidelityWarning(String tag, String message, Throwable error, Object cookie, Object data) {
    warnings.add(tag + ": " + message);
  }

  @Override
  public void error(String tag, String message, Object cookie, Object data) {
    errors.add(tag + ": " + message);
  }

  @Override
  public void error(String tag, String message, Throwable error, Object cookie, Object data) {
    if (errors.add(tag + ": " + message + " " + error) && error != null) error.printStackTrace();
  }
}
