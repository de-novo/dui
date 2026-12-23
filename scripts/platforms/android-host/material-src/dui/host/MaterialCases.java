package dui.host;

import java.util.List;
import java.util.stream.Stream;

/** The views of Material Components for Android, in the library's own theme. */
final class MaterialCases {
  private MaterialCases() {}

  static List<Spec> all() {
    return Stream.of(MaterialButtons.all(), MaterialInputs.all(), MaterialPanes.all(), MaterialBars.all(), MaterialWindows.all(), MaterialPickers.all(), MaterialPages.all()).flatMap(one -> one).toList();
  }
}
