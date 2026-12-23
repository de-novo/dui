package dui.host;

import java.util.List;
import java.util.stream.Stream;

/** The views of Material Components for Android, in the library's own themes. */
final class MaterialCases {
  private MaterialCases() {}

  static List<Spec> all() {
    if (Design.DRAWN == Design.OLDER) return OlderCases.all().toList();
    return Stream.of(MaterialButtons.all(), MaterialInputs.all(), MaterialPanes.all(), MaterialBars.all(), MaterialWindows.all(), MaterialPickers.all(), MaterialPages.all()).flatMap(one -> one).toList();
  }
}
