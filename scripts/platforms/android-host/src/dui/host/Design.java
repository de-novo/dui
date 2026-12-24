package dui.host;

/** Whose theme the host draws in: the device's own, or one of the two designs of Material Components. */
enum Design {
  DEVICE("Theme.DeviceDefault.Light.NoActionBar", "Theme.DeviceDefault.NoActionBar", null),
  MATERIAL("Theme.Material3.Light.NoActionBar", "Theme.Material3.Dark.NoActionBar", "Widget.Material3."),
  /** The design before Material 3, whose styles the library still has. */
  OLDER("Theme.MaterialComponents.Light.NoActionBar", "Theme.MaterialComponents.NoActionBar", "Widget.MaterialComponents.");

  /** The design of this run: {@code dui.design} names one of the library's, once {@code dui.library} is there. */
  static final Design DRAWN = System.getProperty("dui.library") == null ? DEVICE : valueOf(System.getProperty("dui.design", "MATERIAL"));

  final String light;
  final String dark;
  /** What the names of the design's styles start with. */
  final String styles;

  Design(String light, String dark, String styles) {
    this.light = light;
    this.dark = dark;
    this.styles = styles;
  }
}
